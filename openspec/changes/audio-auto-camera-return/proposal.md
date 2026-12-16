## Why
On 2026-12-16 a test with the WN Camera (`1bcf:0b31`) found a defect. The selection `auto` did not go back to the camera microphone after an unplug of the camera:

1. While the camera was disconnected, the capture opened the system default input again (`NoCameraMicrophone`).
2. When the camera came back, the station kept the system default input. The status showed the microphone as connected.

The same defect occurs when the camera is connected or selected after the capture started. Then the station detects shots with the microphone of the computer, which also hears other shooters. FR-CAP-009 requires that `auto` prefers the microphone of the selected camera.

## What Changes
- Core: the rule `auto_reopens` (`crates/oosst-core/src/devices/identity.rs`). A running capture opens its input again when three conditions are true:
  - the selection is `auto`;
  - the running input is the system default, because the station found no camera microphone;
  - the preference rules now find the camera microphone.
- Station: the microphone presence check (each 1 s) applies the rule and opens the camera microphone. The log has the line "Camera microphone connected: opening it in place of the system default".
- FR-CAP-009: a new scenario "Camera microphone returns".
- `docs/design/09` §2: an implementation note.

A selection of the user (`default` or `mic:<name>`) never changes. A lost selected input is still never replaced by another input.

## Impact
Capabilities: capture (FR-CAP-009). Code: `crates/oosst-core/src/devices/identity.rs`, `crates/oosst-station/src/audio.rs`, `crates/oosst-station/src/audio/input.rs`. No change to the protocol, the settings or the UI.
