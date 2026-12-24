## Context

`CalibrationSettings` rendered the wizard as its last child. `CameraSettings` owns the preview band and the manual tools.

## Decisions

1. **`CameraSettings` renders the wizard.** It owns the parts that must hide, so no state goes through three components. A counter `revision` tells `CalibrationSettings` to read the versions again after the wizard stored one.
2. **The preview hides, it does not move.** Each camera preview is one more video stream of the station. The wizard has its own preview, so one stream is sufficient.
3. **The banner filter is in the view, not in `stationBanners`.** The condition continues while the wizard runs. Only the Settings view leaves the banner out, because that view shows the missing scale and the wizard.

## Risks

- A user who only wants the manual values scrolls more. The advanced users open this page seldom, and the wizard has a low height before its start.
