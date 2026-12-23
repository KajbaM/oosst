# Proposal: correction-moves-all

## Why

A last-shot correction or a zero change moves the traces and the counted shots in its scope. It did not move a deleted or an excluded shot, and it did not move the aim of a rejected sound. When the user then restored the shot, included it or promoted the sound, the shot had the place and the score from before the correction, away from its own trace.

## What Changes

- A correction moves each deleted and each excluded shot in its scope, in Live and in History. The status does not change.
- A correction moves the kept aim of the rejected sounds in its scope.

## Capabilities

### Modified Capabilities

- `calibration`: FR-CAL-011.

## Impact

- `crates/oosst-station/src/session_actor/view.rs` and `shots.rs`, `crates/oosst-station/src/history/correction.rs`.
- The counted shots, the scope and the totals do not change.
