# Tasks

## 1. Remove the archives

- [x] 1.1 Remove `openspec/changes/archive/` and `docs/archive/`. Verify: no file outside git history links to them (`cargo xtask links`).
- [x] 1.2 Remove `xtask/src/archive_ids.rs` and its call in `cargo xtask ci`. Verify: `cargo xtask ci` passes.
- [x] 1.3 Update `AGENTS.md`, `docs/design/README.md`, `docs/design/19`, `openspec/GAPS.md` and `remove-could-requirements`. Verify: `openspec validate --all --strict` passes.

## 2. Close

- [x] 2.1 Archive this change, then delete its archive folder (the new rule of `AGENTS.md`).
