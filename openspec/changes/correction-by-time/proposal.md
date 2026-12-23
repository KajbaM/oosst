# Proposal: correction-by-time

## Why

A shot correction used the record number as the order of the shots. A promoted shot has the highest record number, but its time is between earlier shots. Thus a correction of a later shot also moved the promoted shot, although its trace stayed. After the session, the user could not correct a shot that is later than a promoted shot: the station answered `Shot 11 not found`.

## What Changes

- The scope of a correction, a zero change and a recalibration follows the shot time.
- The correction of a stored session accepts each shot of a session with promoted shots.
- The correction dialog of History gives the correct number of later shots.

## Capabilities

### Modified Capabilities

- `calibration`: FR-CAL-014.

## Impact

- `oosst-core`: `correction.rs` (`CorrectionShot.t_us`, `CorrectionPlan.first_t_us`).
- `oosst-station`: `history/correction.rs`, `history/recalibration.rs`, `session_actor/view.rs`.
- `oosst-wasm`: the correction preview. `web`: `HistoryView.tsx`.
- `docs/design/10` §6.7. No schema change.
