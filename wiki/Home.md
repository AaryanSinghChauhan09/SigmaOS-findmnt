# SigmaOS-findmnt

findmnt(1)-compatible mount table tree lister

**Status:** Implemented · stability `stable` · rust · GPL-3.0-or-later

## Component Contract

- **Provides:** `findmnt`, `sigmaos-findmnt`
- **Depends on:** none declared
- **Test evidence:** `cargo test: mountinfo/mounts parse, tree order, target match; diff-verified byte-identical vs findmnt`
- **Next milestone:** Hardware and runtime integration

## Overview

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

## What's next

- Declared next milestone: Hardware and runtime integration
- Harden edge cases, extend differential tests against the reference behavior, and wire the component into the ISO image / dependent suites.
- Agent entry points: `AGENTS.md` (rules), `STATUS.md` (current state + fleet connections), `COMPONENT.toml` (contract), `wiki/` (full docs).

## See Also

- [SigmaOS](https://github.com/AaryanSinghChauhan09/SigmaOS) — fleet connector & registry
- [SigmaOS-meta](https://github.com/AaryanSinghChauhan09/SigmaOS-meta) — fleet status & agent guide
- [SigmaOS-ISO](https://github.com/AaryanSinghChauhan09/SigmaOS-ISO) — bootable images + installers

## Links

- [Repository](https://github.com/AaryanSinghChauhan09/SigmaOS-findmnt)
- [README](../README.md) · [AGENTS](../AGENTS.md) · [COMPONENT.toml](../COMPONENT.toml)
- [SigmaOS Fleet Registry](https://github.com/AaryanSinghChauhan09/SigmaOS)
- [SigmaOS Documentation](https://github.com/AaryanSinghChauhan09/SigmaOS/wiki)
