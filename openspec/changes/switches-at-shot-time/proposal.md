## Why

The session engine classifies a shot at its shot time (Q-SES-3): the phase, the timing window and the target are those of the shot time. A review on 2026-12-25 found that two switches of the session were read at the time of the decision:

1. **Preview.** A sound during the preview became a shot when the user switched the preview off before the decision, or promoted the sound later. A shot shortly before the preview was refused.
2. **Sighters.** A rejected shot that the user promoted after a change of the sighter switch got the wrong kind, and the total changed.

## What Changes

- The engine keeps the times of the changes of both switches and uses the value at the shot time.
- The sound gate G1 of the station refuses a sound with `preview` only when the sound came after the start of the preview.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `analysis-parity`: FR-PAR-008, one scenario.
- `sessions`: FR-SES-005, one scenario.

## Impact

- `crates/oosst-core/src/session/` (`engine.rs`, `commands.rs`, `shots.rs`), `crates/oosst-station/src/session_actor/view.rs` and `shot_decision.rs`. No change of the API, the database or the settings.
