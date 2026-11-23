# Proposal

## Why

163 requirements still have the migration placeholder scenario ("the result satisfies the requirement text above"), so they cannot be checked (spec-consolidation phase 2, NFR-MAIN-005). This batch replaces the placeholders of the `data-storage`, `extensibility`, `nfr-installability`, `nfr-portability`, `settings` and `ui-general` capabilities with concrete scenarios that the existing tests and code show.

## What Changes

- Concrete requirement text and scenarios for FR-DATA-001, FR-DATA-002, FR-DATA-003, FR-DATA-007, FR-EXT-001, FR-EXT-002, FR-EXT-003, FR-EXT-005, NFR-INST-002, NFR-INST-004, NFR-INST-005, NFR-PORT-003, NFR-PORT-004, FR-SET-001, FR-SET-002, FR-SET-003, FR-SET-004, FR-UI-001, FR-UI-002, FR-UI-003, FR-UI-004 and FR-UI-005. The placeholder scenario keeps its name (an OpenSpec MODIFIED block cannot drop a scenario) with concrete WHEN and THEN lines.
- These requirements keep their placeholder, because the product does not implement them in full yet:
  - FR-DATA-009: the station has no `record-raw` or `replay` command.
  - FR-EXT-006: no Settings page lists the sources of `GET /api/v1/devices/sources` with a shared device-manager pattern.
  - FR-SET-005: the Calibration section has no profile list and no version diff view.
  - NFR-INST-001: there is no Windows download (`windows-support`), and there is no portable variant.
  - NFR-INST-003: the portable mode does not exist, and the settings files are in `$XDG_CONFIG_HOME/oosst/`, not in the data directory.
  - NFR-PORT-001: the station does not run on Windows yet (`windows-support`).
  - NFR-PORT-002: the e2e tests run only in Chromium; no test runs in Edge, Firefox or Safari.
  - NFR-PORT-005: no test opens a `.oosst` file from another operating system, and the browser-only analysis mode does not exist.
- `LIMIT` in `xtask/src/placeholders.rs` goes from 163 to 141.

No behaviour change.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `data-storage`, `extensibility`, `nfr-installability`, `nfr-portability`, `settings`, `ui-general`: the requirements above (MODIFIED).

## Impact

- `openspec/specs/` (after the archive) and `xtask/src/placeholders.rs`. No code change.
