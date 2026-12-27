## Why
The Nightly run of 2026-12-27 failed: the MJPEG decode of a 640×480 frame took 2.8 ms, and the limit is 1.5 ms. The update to zune-jpeg 0.5.19 changed the strict mode of the decoder. It now refuses each frame without an end marker, and the station removed this marker to find lost data. So the station decoded each frame without restart markers two times.

The failure also stopped the Nightly job before its 2 h soak.

## What Changes
- The decoder gets the frame with its end marker. Its strict mode finds a loss before the marker, so one decode is sufficient.
- A frame without an end marker gets the scan of its Huffman codes, as a frame with restart markers does.
- A test makes sure that the first decode accepts a complete frame.
- The Nightly job runs all ignored tests, also after a failed one (`--no-fail-fast`).

## Impact
Capability: capture (FR-CAP-004). Code: `crates/oosst-station/src/camera/jpeg_scan.rs`, `.github/workflows/nightly.yml`. The luma of the frames does not change.
