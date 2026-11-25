# Proposal

## Why

The camera preview encoded its JPEG frames with a fixed quality of 70, so `preview.jpeg_quality` had no effect (A3, A10; a gap key of the settings coverage test).

## What Changes

- The preview encoder reads `preview.jpeg_quality` for each frame (live).
- The Station form shows the key; the coverage test drops its gap exemption.
- `preview.max_fps` and `preview.max_width` (client scope) stay gap keys.

## Capabilities

### Modified Capabilities

- `settings`: FR-SET-001.

## Impact

`crates/oosst-station/src/camera/platform.rs`; web `settingFields.ts`, `i18n.ts`, `settingsCoverage.test.ts`.
