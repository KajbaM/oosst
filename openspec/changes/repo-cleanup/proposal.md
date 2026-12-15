## Why
The repository keeps history that git already keeps. The 134 archived OpenSpec changes are 5.0 MB of the 5.6 MB of `openspec/`. The frozen requirement tables in `docs/archive/` were for the migration to OpenSpec, which is complete: the placeholder count is 0 and every frozen id has a requirement. The project owner asked on 2026-12-15 to remove these files, so that the repository does not grow without need.

## What Changes
- Remove `openspec/changes/archive/` and `docs/archive/`. Git history keeps them at commit `a411423`.
- Remove the archive id check (`xtask/src/archive_ids.rs`) from `cargo xtask ci`. It read `docs/archive/`.
- Modify NFR-MAIN-005: remove the archive id clause and the scenario "Archived ids have a requirement". OpenSpec 2.1 refuses a MODIFIED block that drops a scenario, so this change edits the main spec directly and has no delta spec (`skip_specs: true`).
- `AGENTS.md`: delete the folder that `/opsx:archive` makes in the same pull request, and tell how to read the removed files from git history.
- Update the references in `docs/design/README.md`, `docs/design/19` §7, `openspec/GAPS.md` and `remove-could-requirements` (task 1.1 is not needed).
- The `Origin:` lines of the requirements stay. They name the frozen table of each requirement, which is in git history.

## Impact
Capabilities: nfr-maintainability (NFR-MAIN-005). Code: `xtask` only. No product behaviour changes.
