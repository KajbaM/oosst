# Proposal

## Why

174 requirements still have the migration placeholder scenario ("the result satisfies the requirement text above"), so they cannot be checked (spec-consolidation phase 2, NFR-MAIN-005). This batch replaces the placeholders of the `profiles`, `simulator`, `network`, `nfr-data-compat` and `nfr-i18n` capabilities with concrete scenarios that the existing tests and code show.

## What Changes

- Concrete requirement text and scenarios for FR-PRO-001, FR-PRO-002, FR-SIM-001, FR-SIM-002, FR-SIM-003, FR-NET-002, FR-NET-005, FR-NET-009, NFR-DATA-001, NFR-DATA-003 and NFR-I18N-001. The placeholder scenario keeps its name (an OpenSpec MODIFIED block cannot drop a scenario) with concrete WHEN and THEN lines.
- These requirements keep their placeholder, because the product does not implement them in full yet:
  - FR-PRO-003: the Home page has no readiness checklist.
  - FR-NET-008: the endpoints `sessions/{id}/stats`, `shooters/{id}/history`, `sessions/{id}/aim`, `live/aim`, `sessions/{id}/export` and `import` of `17` §4.5–§4.7 do not exist.
  - NFR-DATA-002: the station refuses a `.oosst` file with a newer schema with the general message "not an OOSST session file", and no test imports an older `.oosst` file (`openspec/GAPS.md`).
  - NFR-I18N-002: dates use the browser locale, but numbers use a fixed decimal point (`toFixed`).
  - NFR-I18N-003: the catalogue is one `en` object in `web/src/i18n.ts`, so a new language needs a code change.
  - NFR-I18N-004: the product ships no voice clips; each voice cue uses speech synthesis.
- `LIMIT` in `xtask/src/placeholders.rs` goes from 174 to 163.

No behaviour change.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `profiles`, `simulator`, `network`, `nfr-data-compat`, `nfr-i18n`: the requirements above (MODIFIED).

## Impact

- `openspec/specs/` (after the archive) and `xtask/src/placeholders.rs`. No code change.
