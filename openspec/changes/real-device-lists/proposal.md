## Why

A look at each page of a station on a Raspberry Pi with a real USB camera showed entries that are not devices or controls:

- The camera list showed the metadata node of the camera as a second camera that is "not available".
- The control list showed the headings "User Controls" and "Camera Controls" as controls with an unsupported type.
- The microphone list showed the ALSA device `null`, which gives only zero samples. For this reason the station also did not see that no microphone is connected.
- The footer showed "SIMULATED AIM TRACE · 30 FPS" without a session, also on a station with a real camera.

The simulated devices have none of these entries, so no test showed them.

## What Changes

- The camera list has only nodes that can give pictures.
- The control list does not have the control classes of V4L2.
- The microphone list does not have the ALSA device `null`.
- The footer names the input of a session only while a session is open.

## Capabilities

### Modified Capabilities
- `capture`: FR-CAP-001, FR-CAP-005 and FR-CAP-009 have a new scenario each.
- `ui-general`: FR-UI-001 has the scenario "Input of the session".

## Impact

`camera/v4l2.rs`, `camera/controls.rs`, `audio/input.rs` (Linux only) and `StatusFooter.tsx`.
