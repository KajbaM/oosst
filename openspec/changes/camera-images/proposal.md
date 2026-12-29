# Camera images for a problem report

## Why

The station must find the target on many computers, with many cameras and in many rooms. When it fails for a user, the developer needs the images of that camera. Today only the program `record-raw` records them. It needs a terminal and a stopped station, and a user at the target cannot use it.

## What Changes

- The Diagnostics view gets the section "Camera images". The owner records 10 s of the camera images while the station runs, downloads one file, and deletes it.
- The file is a dataset that `replay` can play, together with the diagnostics bundle. It has no sound.
- The station sends the file nowhere, keeps one file, and deletes it at its next start.

No setting and no default changes. The dataset format stays `oosst.dataset.v1`.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `data-storage`: new requirement FR-DATA-011.

## Impact

`crates/oosst-station/src/recording/images.rs` and `images_api.rs` (new), `recording.rs`, `recording/writer.rs`, `about_api.rs`, the route tables, `web/src/CameraImages.tsx`, docs/17, docs/19 §3.2 and the user documentation.
