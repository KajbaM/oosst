# Proposal: microphone-follows-profile

## Why

A capture kept the microphone that was selected at its start. After a change to an equipment profile with another microphone, or after the selection of another camera with `auto`, the shot detection used the old microphone until the user stopped and started the capture. When the old microphone was lost, the station tried to open it again without end, although another microphone was selected.

## What Changes

- A change of `audio.device_id` opens the selected input within 2 s, when a capture runs or is lost.
- With `auto`, the selection of another camera opens the microphone of that camera, or the system default when it has none.

## Capabilities

### Modified Capabilities

- `capture`: FR-CAP-009.

## Impact

- `crates/oosst-core/src/devices/identity.rs`: `auto_reopens`.
- `crates/oosst-station/src/audio.rs`: the presence check of the microphone.
- No new input opens when no capture is wanted, or after the user stopped the capture.
