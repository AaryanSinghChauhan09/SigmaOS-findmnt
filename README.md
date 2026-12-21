# SigmaOS-findmnt

findmnt(1)-compatible mount table lister.

Parses `/proc/self/mountinfo` (mount IDs, parent IDs, per-mount and
super options, propagation flags) with `/proc/self/mounts` fallback.
Builds the mount propagation tree sorted by mount ID and renders
findmnt-style aligned columns with `├─`/`└─`/`│` tree connectors.

## Usage

```sh
findmnt [TARGET] [-l] [-i] [-J] [-p] [-r] [-o COLS] [-n] [-U] [-v]
```

Columns: TARGET SOURCE FSTYPE OPTIONS FSROOT PROPAGATION MAJ:MIN
FS-OPTIONS VFS-OPTIONS. Stacked mounts (autofs trigger + real fs)
are shown as parent/child pairs, matching findmnt.

## Verification

`diff` against util-linux `findmnt` on a live system: **byte-identical
output** (all 27 mount entries, tree structure, options merge, and
column alignment).

## License

GPL-3.0-or-later — see LICENSE.

## See Also

- [SigmaOS](https://github.com/AaryanSinghChauhan09/SigmaOS) — fleet connector & registry
- [SigmaOS-meta](https://github.com/AaryanSinghChauhan09/SigmaOS-meta) — fleet status & agent guide
- [SigmaOS-ISO](https://github.com/AaryanSinghChauhan09/SigmaOS-ISO) — bootable images + installers
