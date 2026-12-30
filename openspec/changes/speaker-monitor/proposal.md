# The sound of the speakers is not a microphone

## Why

PulseAudio and PipeWire have a monitor source for each output: it records the sound of the speakers. When the computer has no microphone, or when the user unplugs the default microphone, the monitor becomes the default input. OOSST then ran with it and showed the microphone as ready. It heard its own beeps and calls, and no shots. Found on 2026-12-30 in a sandbox with PipeWire 1.6.8, during the work on `microphone-name`: PipeWire selected the monitor also when a second microphone was connected.

## What Changes

- `auto` and `default` are missing when each input is a monitor.
- When the system uses a monitor as its default input, the microphone is lost, with a reason that tells what to do. The station tries again each second.
- The user can still select a monitor by its name.

## Capabilities

### Modified Capabilities

- `capture`: new requirement FR-CAP-015.

## Impact

`crates/oosst-core/src/devices/identity.rs`, `crates/oosst-station/src/audio/run.rs`, `capture.rs` and `lifecycle.rs` of the same folder, docs/09 §2, docs/21 Q-AUD-1, the troubleshooting page. Windows and ALSA without a sound server have no monitor sources, so nothing changes there.
