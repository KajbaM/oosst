# Proposal: shot-at-phase-end

## Why

A shot decision comes 50 ms to 150 ms after the shot. Each bundled preset ends the session by itself at the end of the last phase. The station used the state at the decision time. Thus a shot in the last moment of the last window, or of a phase before a break, was refused with `no_session` or `phase_closed`. The accepted rule Q-SES-3 classifies a shot at its shot time. A promoted sound had two related defects: the station refused it after the end of the session, and after a target change it scored the shot on the next target.

## What Changes

- The engine accepts a shot with a time before the end of an ended session.
- Gate G1 uses the phase at the shot time. The aim uses the calibration of the target of that phase.
- The camera and the microphone stay on for 300 ms after the end of a camera session, and until each waiting sound has its decision.
- A late or promoted shot scores on the target of the phase at its time, and its metrics use that target.
- A shot after the end of the tracking belongs to the aiming run at its time. One run gives one shot.

## Capabilities

### Modified Capabilities

- `modes`: FR-MOD-001.
- `shot-detection`: FR-SHOT-011.

## Impact

- `oosst-core`: `session/shots.rs` (`target_at`, `last_closed_phase`).
- `oosst-station`: `session_actor/shots.rs`, `session_actor/view.rs`, `shot_decision.rs`, `main.rs`.
- `docs/design/12` §8, `docs/design/09` §5.2.
- A shot after a pause command stays refused with `paused` (Q-SES-3).
