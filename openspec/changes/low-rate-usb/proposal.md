## Why

A camera in the mode YUYV 640×480 at 100 fps needs 61 MB/s, and a USB 2.0 link gives 24.6 MB/s. Some drivers start such a stream, and the camera then delivers for example 30 fps. OOSST told the user to change the exposure. This does not help, so the user does not find the cause. The defect was found in the test of the Raspberry Pi station (2026-12-24).

## What Changes

- When a camera opens in a mode that needs more than the USB link gives, the station keeps this fact and the mode that fits.
- With a low frame rate, the readiness line, the banner and the calibration wizard then name the mode and the mode to select.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `capture`: FR-CAP-012, the advice for a mode above the USB budget.

## Impact

- `oosst-station`: `rate.usb_limit` in the camera performance and `usb_limit` in the readiness answer. Older clients ignore them.
- Web UI: three texts.
