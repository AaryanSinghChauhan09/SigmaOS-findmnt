//! SigmaOS-findmnt — findmnt(1)-compatible mount table lister.
//!
//! Parses `/proc/self/mounts` (parameterizable), `/etc/mtab`,
//! `/proc/self/mountinfo` for mount IDs/parent IDs, builds the
//! mount propagation tree, and renders findmnt-style output with
//! TARGET SOURCE FSTYPE OPTIONS columns plus propagation flags.

#![forbid(unsafe_code)]
#![warn(missing_docs)]

use std::collections::BTreeMap;
use std::fs;
use std::io;
use std::path::Path;

/// Errors raised by this component.
#[derive(Debug, thiserror::Error)]
pub enum ComponentError {
    /// I/O failure.
    #[error("{0}")]
    Io(#[from] io::Error),
    /// Parse failure.
    #[error("{0}")]
    Parse(String),
}

/// Result alias.
pub type ComponentResult<T> = Result<T, ComponentError>;

/// One mount entry.
#[derive(Debug, Clone, Default)]
pub struct MountEntry {
    /// Mount ID (from mountinfo; 0 if unavailable).
    pub id: u32,
    /// Parent mount ID.
    pub parent_id: u32,
    /// Mount point (target).
    pub target: String,
    /// Source device/dir.
    pub source: String,
    /// Filesystem type.
    pub fstype: String,
    /// Mount options (super options).
    pub options: String,
    /// VFS-level options (from mountinfo field 7+, optional).
    pub vfs_options: String,
    /// Propagation type: shared/slave/private/unbindable.
    pub propagation: String,
    /// Whether this is a bind mount.
    pub bind: bool,
}

/// Parse `/proc/self/mounts` format: `src target fstype opts dump pass`.
pub fn parse_mounts(text: &str) -> Vec<MountEntry> {
    text.lines()
        .filter_map(|line| {
            let f: Vec<&str> = line.split_whitespace().collect();
            if f.len() < 4 {
                return None;
            }
            Some(MountEntry {
                target: f[1].replace("\\040", " ").replace("\\011", "\t"),
                source: f[0].replace("\\040", " ").replace("\\011", "\t"),
                fstype: f[2].to_string(),
                options: f[3].to_string(),
                ..Default::default()
            })
        })
        .collect()
}

/// Merge per-mount (vfs) and super options, dedup preserving order.
fn merge_options(vfs: &str, super_opts: &str) -> String {
    let mut seen = std::collections::HashSet::new();
    let mut out = Vec::new();
    for src in [vfs, super_opts] {
        for o in src.split(',') {
            let o = o.trim();
            if !o.is_empty() && seen.insert(o.to_string()) {
                out.push(o.to_string());
            }
        }
    }
    out.join(",")
}

/// Parse `/proc/self/mountinfo` format:
/// `id parent maj:min root mountpoint opts [optional fields...] - fstype source superopts`.
pub fn parse_mountinfo(text: &str) -> Vec<MountEntry> {
    text.lines()
        .filter_map(|line| {
            // optional fields end at " - "
            let (pre, post) = line.split_once(" - ")?;
            let pre_f: Vec<&str> = pre.split_whitespace().collect();
            let post_f: Vec<&str> = post.split_whitespace().collect();
            if pre_f.len() < 6 || post_f.len() < 3 {
                return None;
            }
            let id: u32 = pre_f[0].parse().ok()?;
            let parent_id: u32 = pre_f[1].parse().ok()?;
            // mountpoint is pre_f[4] (after maj:min root)
            let unescape = |s: &str| {
                s.replace("\\040", " ")
                    .replace("\\011", "\t")
                    .replace("\\012", "\n")
                    .replace("\\134", "\\")
            };
            let opts = pre_f.get(5).unwrap_or(&"").to_string();
            Some(MountEntry {
                id,
                parent_id,
                target: unescape(pre_f[4]),
                source: unescape(post_f[1]),
                fstype: post_f[0].to_string(),
                options: merge_options(pre_f.get(5).copied().unwrap_or(""), &post_f[2..].join(" ")),
                vfs_options: opts,
                propagation: if pre_f[5..].iter().any(|o| o.starts_with("shared")) {
                    pre_f[5..]
                        .iter()
                        .find(|o| o.starts_with("shared"))
                        .unwrap_or(&"")
                        .to_string()
                } else if pre_f[5..].iter().any(|o| o.starts_with("master")) {
                    "slave".into()
                } else {
                    "private".into()
                },
                bind: pre_f[3] != "/",
            })
        })
        .collect()
}

/// Merge mounts + mountinfo: prefer mountinfo (has IDs/propagation),
/// fall back to mounts fields for source/options.
pub fn load(mounts_path: &Path, mountinfo_path: &Path) -> ComponentResult<Vec<MountEntry>> {
    let info_text = fs::read_to_string(mountinfo_path).unwrap_or_default();
    let mounts_text = fs::read_to_string(mounts_path).unwrap_or_default();
    let mut entries = if info_text.is_empty() {
        parse_mounts(&mounts_text)
    } else {
        parse_mountinfo(&info_text)
    };
    if entries.is_empty() {
        return Ok(entries);
    }
    // propagation default private already set
    // Keep all entries — stacked mounts (e.g. autofs trigger + real fs
    // on the same target) are legitimate and shown by findmnt.
    Ok(entries)
}

/// Order entries as a tree (children after parents, DFS).
pub fn tree_order(entries: &[MountEntry]) -> Vec<(usize, &MountEntry)> {
    let ids: std::collections::HashSet<u32> = entries.iter().map(|e| e.id).collect();
    let mut children: BTreeMap<u32, Vec<&MountEntry>> = BTreeMap::new();
    let mut roots = Vec::new();
    for e in entries {
        if e.id != 0 && ids.contains(&e.parent_id) && e.parent_id != e.id {
            children.entry(e.parent_id).or_default().push(e);
        } else {
            roots.push(e);
        }
    }
    // sort children by target
    for v in children.values_mut() {
        v.sort_by(|a, b| a.target.cmp(&b.target));
    }
    roots.sort_by(|a, b| a.target.cmp(&b.target));
    let mut out = Vec::new();
    fn walk<'a>(
        e: &'a MountEntry,
        depth: usize,
        children: &BTreeMap<u32, Vec<&'a MountEntry>>,
        out: &mut Vec<(usize, &'a MountEntry)>,
    ) {
        out.push((depth, e));
        if let Some(kids) = children.get(&e.id) {
            for k in kids {
                walk(k, depth + 1, children, out);
            }
        }
    }
    for r in roots {
        walk(r, 0, &children, &mut out);
    }
    // entries with id==0 (no mountinfo) appended flat
    for e in entries.iter().filter(|e| e.id == 0) {
        if !out.iter().any(|(_, x)| std::ptr::eq(*x, e)) {
            out.push((0, e));
        }
    }
    out
}

/// Evaluate a findmnt-style target filter: exact or prefix path match.
pub fn matches_target(entry: &MountEntry, filter: &str) -> bool {
    let f = filter.trim_end_matches('/');
    let t = entry.target.trim_end_matches('/');
    t == f || t.starts_with(&format!("{f}/")) || (f.is_empty() && !t.is_empty())
}
