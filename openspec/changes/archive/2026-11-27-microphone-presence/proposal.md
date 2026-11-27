# Proposal

## Why

The audio source reported `connected` only while capture delivered data, so a missing microphone did not show when no capture ran. The camera has a presence watcher; the microphone did not (`openspec/GAPS.md`, FR-EXT-002).

## What Changes

- `AudioService::check_presence` checks every 1 s, without opening the input, that the selected microphone (`audio.device_id`, `auto` by default) is connected: the preference rules find an input or the system default for it. The simulated microphone follows its disconnect windows.
- The result sets the presence of the audio device link, so the source status and the diagnostics show a missing microphone. A failed device listing is logged once per change and keeps the last presence.

## Capabilities

### Modified Capabilities

- `extensibility`: FR-EXT-002.

## Impact

Station `audio.rs`, `audio/input.rs`, `device_watch.rs`, `audio_tests.rs`; `openspec/GAPS.md`.
