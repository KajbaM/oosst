# Tasks

- [x] 1.1 Decode MJPEG luma only in the station. Verify: `cargo test -p oosst-station luma`.
- [x] 1.2 Reuse the D2 buffers and directions. Verify: `cargo test -p oosst-core`, `cargo bench -p oosst-core --bench vision -- d2_track_roi_free`.
- [x] 1.3 Write the MODIFIED block and the notes. Verify: `openspec validate --all --strict`.
