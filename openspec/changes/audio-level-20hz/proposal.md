# Proposal: audio-level-20hz

## Why

docs/09 §9 asks for a level meter with 20 updates each second. The Sound page read the level every 150 ms plus the time of the read, so the meter had about 6 updates each second. No test checked AT-SHOT-11 (the decision waits for the frame after the shot time) or the `audio_snippet` row.

## What Changes

- The Sound page reads the level every 50 ms while the input runs. The time of the read is in the period.
- A test of AT-SHOT-11: an A/V offset of +14 ms at 100 fps.
- The storage test checks the `audio_snippet` row of a decision.

## Capabilities

### Modified Capabilities

- `shot-detection`: FR-SHOT-006, FR-SHOT-009, FR-SHOT-013.

## Impact

- Code: `web/src/AudioSettings.tsx`, `web/src/audioMeter.ts`. The station does not change.
- Documents: docs/09 §9, `openspec/GAPS.md`. The recorded sound corpus stays a gap that needs a microphone.
