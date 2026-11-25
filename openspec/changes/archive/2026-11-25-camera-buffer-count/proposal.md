# Proposal

## Why

The V4L2 capture stream opened with a fixed 3 buffers, so `camera.buffer_count` (default 4) had no effect (A3, A10).

## What Changes

- The capture stream opens with `camera.buffer_count` driver buffers (applied at the next open). The one-frame snapshot of the camera page keeps 2 buffers.
- The tracking form shows the key; the coverage test drops its gap exemption.
- Not tested on a real camera (hardware check).

## Capabilities

### Modified Capabilities

- `settings`: FR-SET-001.

## Impact

`crates/oosst-station/src/camera/platform.rs`; web `settingFields.ts`, `i18n.ts`, `settingsCoverage.test.ts`.
