## Why

A slow computer cannot process each frame of a fast camera mode. A Raspberry Pi 4 at a reduced clock processed 61 of 100 frames per second (2026-12-30). The user then sees only a number of drops in the footer. The number does not tell the reason or what helps.

A bad cable (FR-CAP-013) and a full USB link (FR-CAP-012) already have a banner with advice.

## What Changes

- The station measures the frames that the frame queue drops, in each 5 s with a calibrated scale. The limits are the limits of the damaged frames: the warning starts at 5 % and ends below 2 %.
- The UI shows a banner and a text on the Camera page with the part of the frames and the advice.
- The advice names a camera mode with the same format and size that the computer can process.
- The log has one line for each change of the warning.

## Capabilities

### Modified Capabilities

- `capture`: new requirement FR-CAP-016.

## Impact

- `crates/oosst-station/src/camera/read_loop.rs`, `counters.rs`.
- `web/src/deviceBanners.ts`, `CameraPerformanceRow.tsx`, `i18n.ts`.
- `docs/user/troubleshooting.md`, `docs/design/13`, `docs/design/17`.
