# Name of the microphone that the system uses

## Why

Without a camera microphone, OOSST opens the default input of the system. The Sound page then said "System default input" and not which microphone this is. PulseAudio and PipeWire also move the stream when the default changes, for example when the user connects a headset. OOSST did not see the move: the session continued with the wrong microphone, and the shots were not detected or were the shots of another shooter. `openspec/GAPS.md` had this as an open gap.

## What Changes

- The audio status and the Sound page name the microphone that the system uses for its default input.
- The microphone line of the readiness checklist has the name too, so the user sees it before a session starts.
- When the system moves the capture to another microphone, a banner of the running session names both microphones, the name on the pages changes, the log has the former and the new microphone, and the check "Not much quieter than my shots" starts again.

## Capabilities

### Modified Capabilities

- `capture`: new requirement FR-CAP-014.

## Impact

`crates/oosst-station/src/audio/source.rs` (new), `input.rs`, `run.rs`, `capture.rs` and `lifecycle.rs` of the same folder, `web/src/AudioSettings.tsx`, docs/09 §2, docs/17, two pages of the user documentation. The selection of the input (FR-CAP-009) does not change. ALSA without a sound server gives no name, so the text there stays "System default input".
