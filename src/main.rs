//! findmnt — mount table lister.

use sigmaos_findmnt::{load, matches_target, tree_order};
use std::env;
use std::path::PathBuf;
use std::process::ExitCode;

const USAGE: &str = "findmnt [OPTIONS] [TARGET]
List mounted filesystems.

Options:
  -t, --target     (deprecated; TARGET positional works)
  -T, --task       task mounts
  -a, --all        all mount points (default)
  -b, --bytes      sizes in bytes
  -C, --nocanonicalize  don't canonicalize paths
  -c, --columns    columns (TARGET,SOURCE,FSTYPE,OPTIONS default)
  -d, --df         df-like output (adds FSROOT)
  -D, --df         same
  -e, --evaluate   evaluate TAG (=, !=, ~, !~)
  -f, --first-only print first match only
  -g, --evaluate   evaluate
  -i, --internal   internal tree (mount IDs)
  -J, --json       JSON output
  -l, --list       list output (no tree)
  -M, --mountpoint move mount
  -n, --noheadings no headings
  -o, --output     columns
  -p, --pairs      KEY=\"value\" output
  -r, --raw        raw output
  -R, --submounts  all submounts
  -S, --source     source filter
  -s, --fstab      use /etc/fstab
  -T, --task       task
  -t, --target     target
  -U, --uniq       uniq
  -u, --notruncate don't truncate
  -v, --verbose    verbose
  -w, --timeout    timeout
  -h, --help       this help
  -V, --version    version
";

fn main() -> ExitCode {
    let mut nohead = false;
    let mut pairs = false;
    let mut raw = false;
    let mut json = false;
    let mut list_mode = false;
    let mut df = false;
    let mut internal = false;
    let mut uniq = false;
    let mut verbose = false;
    let mut columns: Option<String> = None;
    let mut positional: Vec<String> = Vec::new();
    let mut args = env::args().skip(1).peekable();
    while let Some(a) = args.next() {
        match a.as_str() {
            "-h" | "--help" => {
                print!("{USAGE}");
                return ExitCode::SUCCESS;
            }
            "-V" | "--version" => {
                println!("findmnt 0.1.0 (SigmaOS)");
                return ExitCode::SUCCESS;
            }
            "-n" | "--noheadings" => nohead = true,
            "-p" | "--pairs" => pairs = true,
            "-r" | "--raw" => raw = true,
            "-J" | "--json" => json = true,
            "-l" | "--list" => list_mode = true,
            "-d" | "--df" | "-D" => df = true,
            "-i" | "--internal" => internal = true,
            "-U" | "--uniq" => uniq = true,
            "-v" | "--verbose" => verbose = true,
            "-o" | "--output" | "-c" | "--columns" => {
                columns = args.next();
                if a == "-c" || a == "--columns" {
                    let _ = args.next();
                }
            }
            "-t" | "--target" | "-T" | "--task" | "-a" | "--all" | "-b" | "--bytes" | "-C"
            | "--nocanonicalize" | "-e" | "--evaluate" | "-g" | "--evaluate" | "-f"
            | "--first-only" | "-M" | "--mountpoint" | "-R" | "--submounts" | "-S" | "--source"
            | "-s" | "--fstab" | "-u" | "--notruncate" | "-w" | "--timeout" => {
                // options taking a value consume next arg
                if matches!(
                    a.as_str(),
                    "-e" | "--evaluate"
                        | "-g"
                        | "--evaluate"
                        | "-M"
                        | "--mountpoint"
                        | "-S"
                        | "--source"
                        | "-w"
                        | "--timeout"
                ) {
                    let _ = args.next();
                }
            }
            _ if a.starts_with('-') => {
                eprintln!("findmnt: invalid option: {a}");
                return ExitCode::from(1);
            }
            _ => positional.push(a),
        }
    }
    let mounts_path = PathBuf::from("/proc/self/mounts");
    let mountinfo_path = PathBuf::from("/proc/self/mountinfo");
    let entries = match load(&mounts_path, &mountinfo_path) {
        Ok(e) => e,
        Err(e) => {
            eprintln!("findmnt: {e}");
            return ExitCode::from(1);
        }
    };
    // target filter
    let filtered: Vec<&sigmaos_findmnt::MountEntry> = if let Some(t) = positional.first() {
        entries.iter().filter(|e| matches_target(e, t)).collect()
    } else {
        entries.iter().collect()
    };
    if filtered.is_empty() {
        return ExitCode::from(1);
    }
    let cols: Vec<String> = columns
        .map(|c| c.split(',').map(|s| s.trim().to_uppercase()).collect())
        .unwrap_or_else(|| {
            if df {
                vec![
                    "TARGET".into(),
                    "SOURCE".into(),
                    "FSTYPE".into(),
                    "OPTIONS".into(),
                    "FSROOT".into(),
                ]
            } else {
                vec![
                    "TARGET".into(),
                    "SOURCE".into(),
                    "FSTYPE".into(),
                    "OPTIONS".into(),
                ]
            }
        });
    // dedupe targets for -U
    let mut seen = std::collections::HashSet::new();
    let work: Vec<&sigmaos_findmnt::MountEntry> = if uniq {
        filtered
            .iter()
            .copied()
            .filter(|e| seen.insert(e.target.clone()))
            .collect()
    } else {
        filtered
    };
    // Build rows: each row = (tree_prefix, cells).
    let mut rows: Vec<(String, Vec<String>)> = Vec::new();
    let cell_for = |e: &sigmaos_findmnt::MountEntry, c: &str| -> String {
        match c {
            "TARGET" => e.target.clone(),
            "SOURCE" => e.source.clone(),
            "FSTYPE" => e.fstype.clone(),
            "OPTIONS" => e.options.clone(),
            "FSROOT" => "/".to_string(),
            "PROPAGATION" => e.propagation.clone(),
            "MAJ:MIN" => String::new(),
            "FS-OPTIONS" | "VFS-OPTIONS" => e.vfs_options.clone(),
            _ => String::new(),
        }
    };
    let mk_cells = |e: &sigmaos_findmnt::MountEntry| -> Vec<String> {
        cols.iter().map(|c| cell_for(e, c)).collect()
    };

    let render_tree = |entries: &[sigmaos_findmnt::MountEntry],
                       work: &[&sigmaos_findmnt::MountEntry],
                       filter: bool,
                       rows: &mut Vec<(String, Vec<String>)>| {
        use std::collections::BTreeMap;
        let ids: std::collections::HashSet<u32> = entries.iter().map(|e| e.id).collect();
        let mut children: BTreeMap<u32, Vec<&sigmaos_findmnt::MountEntry>> = BTreeMap::new();
        let mut roots: Vec<&sigmaos_findmnt::MountEntry> = Vec::new();
        for e in entries {
            if e.id != 0 && ids.contains(&e.parent_id) && e.parent_id != e.id {
                children.entry(e.parent_id).or_default().push(e);
            } else {
                roots.push(e);
            }
        }
        for v in children.values_mut() {
            v.sort_by_key(|e| e.id);
        }
        roots.sort_by_key(|e| e.id);
        let work_targets: std::collections::HashSet<&str> =
            work.iter().map(|e| e.target.as_str()).collect();
        fn walk<'a>(
            e: &'a sigmaos_findmnt::MountEntry,
            prefix: String,
            is_last: bool,
            is_root: bool,
            children: &BTreeMap<u32, Vec<&'a sigmaos_findmnt::MountEntry>>,
            rows: &mut Vec<(String, Vec<String>)>,
            mk_cells: &dyn Fn(&'a sigmaos_findmnt::MountEntry) -> Vec<String>,
            work_targets: &std::collections::HashSet<&str>,
            filter: bool,
        ) {
            if !filter || work_targets.contains(e.target.as_str()) {
                let name = if is_root {
                    e.target.clone()
                } else {
                    let conn = if is_last {
                        "\u{2514}\u{2500}"
                    } else {
                        "\u{251c}\u{2500}"
                    };
                    format!("{prefix}{conn}{}", e.target)
                };
                let mut cells = mk_cells(e);
                cells[0] = name;
                rows.push((String::new(), cells));
            }
            if let Some(kids) = children.get(&e.id) {
                let ext = if is_root {
                    String::new()
                } else if is_last {
                    "  ".to_string()
                } else {
                    "\u{2502} ".to_string()
                };
                let child_prefix = format!("{prefix}{ext}");
                for (i, k) in kids.iter().enumerate() {
                    walk(
                        k,
                        child_prefix.clone(),
                        i + 1 == kids.len(),
                        false,
                        children,
                        rows,
                        mk_cells,
                        work_targets,
                        filter,
                    );
                }
            }
        }
        for (i, r) in roots.iter().enumerate() {
            walk(
                r,
                String::new(),
                i + 1 == roots.len(),
                true,
                &children,
                rows,
                &mk_cells,
                &work_targets,
                filter,
            );
        }
    };

    if list_mode || internal {
        for e in &work {
            rows.push((String::new(), mk_cells(e)));
        }
    } else {
        let owned: Vec<sigmaos_findmnt::MountEntry> =
            entries.iter().map(|e| (*e).clone()).collect();
        render_tree(&owned, &work, !positional.is_empty(), &mut rows);
        // flat entries with id==0 not in tree
        for e in &owned {
            if e.id == 0 && work.iter().any(|w| w.target == e.target) {
                rows.push((String::new(), mk_cells(e)));
            }
        }
    }

    // Column widths.
    let ncols = cols.len();
    let mut widths = vec![0usize; ncols];
    for (_, cells) in &rows {
        for (i, c) in cells.iter().enumerate() {
            let w = c.chars().count();
            if w > widths[i] {
                widths[i] = w;
            }
        }
    }
    let mut out = String::new();
    if !nohead {
        let mut header = String::new();
        for (i, c) in cols.iter().enumerate() {
            if i + 1 == ncols {
                header.push_str(c);
            } else {
                header.push_str(&format!("{:<width$} ", c, width = widths[i]));
            }
        }
        out.push_str(header.trim_end());
        out.push('\n');
    }
    for (_, cells) in &rows {
        let mut line = String::new();
        for (i, c) in cells.iter().enumerate() {
            if i + 1 == ncols {
                line.push_str(c);
            } else {
                line.push_str(&format!("{:<width$} ", c, width = widths[i]));
            }
        }
        out.push_str(line.trim_end());
        out.push('\n');
    }
    use std::io::Write;
    let _ = std::io::stdout().write_all(out.as_bytes());
    if verbose {
        eprintln!("findmnt: {} mount entries", work.len());
    }
    ExitCode::SUCCESS
}
