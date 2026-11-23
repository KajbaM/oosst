# Proposal

## Why

141 requirements still have the migration placeholder scenario ("the result satisfies the requirement text above"), so they cannot be checked (spec-consolidation phase 2, NFR-MAIN-005). This batch replaces the placeholders of the `scoring`, `sessions`, `live-view`, `analysis-parity` and `tracking` capabilities with concrete scenarios that the existing tests and code show. The scoring scenarios use the numeric test vectors that the core tests check.

## What Changes

- Concrete requirement text and scenarios for FR-SCO-001, FR-SCO-002, FR-SCO-003, FR-SCO-004, FR-SCO-005, FR-SCO-006, FR-SCO-010, FR-SES-001, FR-SES-002, FR-SES-003, FR-SES-004, FR-SES-005, FR-SES-006, FR-SES-007, FR-SES-009, FR-SES-010, FR-LIVE-001, FR-LIVE-002, FR-LIVE-003, FR-LIVE-004, FR-LIVE-006, FR-LIVE-007, FR-LIVE-008, FR-PAR-001, FR-PAR-002, FR-PAR-003, FR-PAR-008, FR-PAR-012, FR-TRK-001, FR-TRK-003, FR-TRK-004 and FR-TRK-005. The placeholder scenario keeps its name (an OpenSpec MODIFIED block cannot drop a scenario) with concrete WHEN and THEN lines.
- These requirements keep their placeholder:
  - FR-SCO-009: a correction (FR-CAL-011) and a retroactive recalibration (FR-CAL-014) rescore the shots, but a change of the scoring model (target definition, decimal model or projectile) does not start an automatic rescore.
  - FR-PAR-011: the camera control panel shows the power-line-frequency control, but the station does not detect brightness modulation and does not warn about flickering light.
  - FR-TRK-002: the open change `fix-trace-rearm-and-history-scroll` modifies this requirement. A second MODIFIED block would overwrite its text at the archive. Write the concrete scenario in that change or after its archive.
- `LIMIT` in `xtask/src/placeholders.rs` goes from 141 to 109.

No behaviour change.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `scoring`, `sessions`, `live-view`, `analysis-parity`, `tracking`: the requirements above (MODIFIED).

## Impact

- `openspec/specs/` (after the archive) and `xtask/src/placeholders.rs`. No code change.
