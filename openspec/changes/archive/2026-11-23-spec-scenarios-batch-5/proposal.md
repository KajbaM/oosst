# Proposal

## Why

109 requirements still have the migration placeholder scenario ("the result satisfies the requirement text above"), so they cannot be checked (spec-consolidation phase 2, NFR-MAIN-005). This batch replaces the placeholders of the `nfr-security`, `nfr-maintainability`, `nfr-usability` and `nfr-reliability` capabilities with concrete scenarios that the existing tests, code and CI show.

## What Changes

- Concrete requirement text and scenarios for NFR-SEC-001, NFR-SEC-002, NFR-SEC-004, NFR-MAIN-001, NFR-MAIN-003, NFR-MAIN-006, NFR-REL-001, NFR-REL-002, NFR-REL-003, NFR-REL-004, NFR-REL-005, NFR-REL-006, NFR-USA-002, NFR-USA-003 and NFR-USA-006. The placeholder scenario keeps its name (an OpenSpec MODIFIED block cannot drop a scenario) with concrete WHEN and THEN lines.
- The hardware parts of NFR-REL-001 (power cut) and NFR-REL-003 (unplug of a real camera and microphone) stay in `openspec/GAPS.md`. The scenarios use the simulator and SIGKILL.
- These requirements keep their placeholder, because the product does not implement them in full yet:
  - NFR-SEC-003: the station sends no Content-Security-Policy header.
  - NFR-SEC-005: `cargo deny check` audits the Rust crates in CI, but no CI step audits the web packages (`19` §1 names `npm audit --omit=dev`).
  - NFR-SEC-006: the product records no physiological data yet.
  - NFR-MAIN-002: `cargo xtask coverage` enforces 85 % line coverage of `oosst-core`, but no CI step reports the requirements that have no test (`19` §5).
  - NFR-MAIN-004: the Windows CI job does not block a pull request (Q-PLAT-2, `windows-support`), and the coverage gate runs on Linux only.
  - NFR-MAIN-005: the open change `spec-consolidation` modifies this requirement. A second MODIFIED block would overwrite its text at the archive.
  - NFR-USA-001: no test or study measures the setup and calibration time of a first-time user.
  - NFR-USA-004: the colour-vision-safe palette applies to the trace colour modes only, not to the charts and the timeline lanes, and the contrast test checks six text token pairs only.
  - NFR-USA-005: no test checks that each error message tells the user what to do next.
- `LIMIT` in `xtask/src/placeholders.rs` goes from 109 to 94.

No behaviour change.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `nfr-security`, `nfr-maintainability`, `nfr-usability`, `nfr-reliability`: the requirements above (MODIFIED).

## Impact

- `openspec/specs/` (after the archive) and `xtask/src/placeholders.rs`. No code change.
