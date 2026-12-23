# Proposal: av-drift-monitor

## Why

The A/V offset moves the time of a shot sound to the clock of the camera. The tap test measures the offset once. After a change of the camera, the microphone or a driver, the offset can be wrong. The user then gets wrong shot positions and no message. A live shot shows the error: the recoil must start immediately after the shot sound.

FR-SHOT-014 was in `m10-hole-detection` without scenarios. This change moves it out and implements it. It does not need the hole detector.

## What Changes

- The core finds the start of the recoil of a live shot in the aim samples. It uses the motion criteria of gate G7, so the hold and the follow-through of a dry shot do not count.
- The session keeps the times from the shot sound to the recoil of the last 10 live shots with one A/V offset.
- When the median is outside −5 to 15 ms, the session gets one warning `av_drift`. The session summary shows the measured time and asks for a new tap test.

## Capabilities

### New Requirements

- `shot-detection`: FR-SHOT-014.

## Impact

- Code: `oosst-core` `audio/drift.rs`; station `session_actor/drift.rs`; the session warning has the optional field `delay_us`; web `SessionRuntime.tsx`, `i18n.ts`, `types.ts`.
- The monitor changes no offset and no score.
- The limits come from the documentation and the simulator. A test with a real gun is open (`docs/design/21` Q-SHOT-13).
