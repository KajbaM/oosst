## Why

The USB camera `32e6:9221` with its microphone was tested in the Windows 10 and Windows 11 VMs on 2026-12-09 (`windows-support` tasks 2.2 and 2.3). Two faults showed:

- After the unplug of the microphone, the device link showed the loss 2.0 s to 2.3 s after the last audio. FR-CAP-008 asks for 1 s. The worker reported the loss only after the input closed, and the close of a removed WASAPI input blocked for about 2 s.
- In the Windows 11 VM the camera microphone was the only input. After the unplug, `auto` opened the system default, which did not exist. Each retry reported the miniaudio text "generic", and the presence check showed the input as connected.

## What Changes

- The audio capture reports a loss to the device link first, and closes the input after that (FR-CAP-008). The 1 s limit does not change.
- With no audio input at all, every selection is `Missing` (FR-CAP-009). The loss reason is "Microphone lost: no audio input is connected", and the presence check shows the input as not connected.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `capture`: FR-CAP-009 gets the rule for no input at all.

## Impact

- `crates/oosst-core/src/devices/identity.rs`: `choose_microphone`.
- `crates/oosst-station/src/audio.rs`: `end_capture` and `watch` (the capture loop).
- `crates/oosst-station/src/audio/input.rs`: the loss reason of a missing input.
- `docs/design/21-open-questions-and-assumptions.md`: Q-AUD-1.
- Linux: the same code runs. A Linux system with no capture input now reports the clear reason too.
