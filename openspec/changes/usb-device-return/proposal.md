## Why

On a computer without a sound server (Raspberry Pi OS Lite), a USB microphone that goes away and comes back is not opened again. The station detects no shot until a restart. The test on a Raspberry Pi 4 with a USB camera found it on 2026-12-24. The read loop of the audio library tries each error again without an end, and the close of the input waits for this loop.

The same test showed two smaller faults. After the return of the camera, the station tells the user to join the group `video`, but the system only sets the access rights a moment later. While a camera is away, the log gets the same warnings each second.

## What Changes

- A lost ALSA input ends the read loop, so the station opens the microphone again.
- A new camera node without access rights gives a text without the advice about the group.
- The log has one line for each new reason and not one for each try.

## Capabilities

### Modified Capabilities
- `capture`: FR-CAP-008 has the scenarios "Lost ALSA microphone" and "New camera node without access rights".

## Impact

`audio/alsa_read.rs` (Linux only), `camera/v4l2.rs`, `device_link.rs` and `thread_priority.rs`. No new dependency.
