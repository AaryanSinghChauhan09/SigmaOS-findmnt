use sigmaos_findmnt::{load, matches_target, parse_mountinfo, parse_mounts, tree_order};
use std::fs;
use std::path::PathBuf;

const MOUNTINFO: &str = r#"24 30 0:22 / /proc rw,nosuid,nodev,noexec,relatime shared:5 - proc proc rw
25 24 0:23 / /proc/sys/fs/binfmt_misc rw,relatime shared:14 - autofs systemd-1 rw,fd=32
26 25 0:24 / /proc/sys/fs/binfmt_misc rw,nosuid,nodev,noexec,relatime shared:48 - binfmt_misc binfmt_misc rw
30 1 0:25 / / rw,relatime shared:1 - ext4 /dev/sda2 rw,errors=remount-ro
31 30 0:26 / /boot/efi rw,relatime shared:2 - vfat /dev/sda1 rw
32 30 0:27 / /home rw,relatime shared:3 - ext4 /dev/sda3 rw
"#;

#[test]
fn parses_mountinfo_fields() {
    let e = parse_mountinfo(MOUNTINFO);
    assert_eq!(e.len(), 6);
    let root = e.iter().find(|x| x.target == "/").unwrap();
    assert_eq!(root.source, "/dev/sda2");
    assert_eq!(root.fstype, "ext4");
    assert!(root.options.contains("relatime"));
    assert!(root.options.contains("errors=remount-ro"));
    assert_eq!(root.parent_id, 1);
    // stacked mount: binfmt_misc child of autofs at same target
    let binfmt = e
        .iter()
        .filter(|x| x.target == "/proc/sys/fs/binfmt_misc")
        .count();
    assert_eq!(binfmt, 2);
}

#[test]
fn parses_mounts_fallback() {
    let e = parse_mounts("/dev/sda2 / ext4 rw,relatime 0 0\ntmpfs /run tmpfs rw 0 0\n");
    assert_eq!(e.len(), 2);
    assert_eq!(e[0].source, "/dev/sda2");
    assert_eq!(e[1].target, "/run");
}

#[test]
fn tree_order_nests_by_parent_id() {
    let e = parse_mountinfo(MOUNTINFO);
    let order = tree_order(&e);
    // binfmt_misc (id 26, parent 25) must come after autofs (id 25)
    let pos = |id_target: &str| {
        order
            .iter()
            .position(|(_, x)| x.target == id_target)
            .unwrap()
    };
    assert!(pos("/proc/sys/fs/binfmt_misc") > pos("/proc"));
    // depth of efi mount is 1 (child of /)
    let efi = order.iter().find(|(_, x)| x.target == "/boot/efi").unwrap();
    assert_eq!(efi.0, 1);
}

#[test]
fn target_matching() {
    let e = parse_mounts("/dev/sda2 / ext4 rw 0 0\n/dev/sda1 /boot/efi vfat rw 0 0\n");
    assert!(matches_target(&e[0], "/"));
    assert!(matches_target(&e[1], "/boot"));
    assert!(!matches_target(&e[1], "/var"));
}

#[test]
fn load_from_files() {
    let base = std::env::temp_dir().join(format!("findmnt-{}", std::process::id()));
    fs::create_dir_all(&base).unwrap();
    let mi = base.join("mountinfo");
    let m = base.join("mounts");
    fs::write(&mi, MOUNTINFO).unwrap();
    fs::write(&m, "/dev/sda2 / ext4 rw 0 0\n").unwrap();
    let e = load(&m, &mi).unwrap();
    assert_eq!(e.len(), 6);
    let _ = PathBuf::from(&base);
    fs::remove_dir_all(&base).unwrap();
}
