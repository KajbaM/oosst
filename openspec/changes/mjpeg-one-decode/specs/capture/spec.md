## MODIFIED Requirements

### Requirement: FR-CAP-004 Support GREY, Y16, YUYV/UYVY, NV12/I420 and MJPEG (luma-only decode)
The station SHALL extract an 8-bit luma plane from GREY, Y16, YUYV, UYVY, NV12, I420 and MJPEG frames with the core luma rules and the row stride. Y16 SHALL shift by `camera.y16_bits` (default 10, 8 to 16) and saturate at 255. MJPEG SHALL decode to luma only. A damaged frame, an MJPEG frame with lost data, and a frame with bad geometry or another format SHALL be refused and counted.

Priority: M (Must) · Milestone: M6 · Ref: 08 §2 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the core extracts the luma of small frames with padded rows (`crates/oosst-core/src/vision/luma.rs`)
- **THEN** GREY 3×2 with stride 5 gives 1 to 6, Y16 at 10 bits maps 1023, 512 and 4 to 255, 128 and 1, at 12 bits to 63, 32 and 0, 7 bits is refused with `InvalidBitDepth`, YUYV and UYVY take every Y byte, NV12 and I420 use the Y plane, and a zero size, a stride below the width and a short buffer are refused

#### Scenario: Station luma equals core luma
- **WHEN** the station receives a GREY, Y16, YUYV, UYVY, NV12, I420 or MJPEG frame
- **THEN** the luma plane is identical to the plane that the core luma extractor gives for the same bytes

#### Scenario: Y16 bit depth is a setting
- **WHEN** a Y16 camera delivers sample value 4095 and the Y16 bit-depth setting is 12
- **THEN** the luma value is 255

#### Scenario: MJPEG luma decode and bad frames
- **WHEN** the station decodes an 8×8 MJPEG frame of value 64 and bad frames (`crates/oosst-station/src/camera/platform.rs`, `crates/oosst-station/src/camera/luma.rs`)
- **THEN** the 64 luma values are within 2 of 64, a wrong frame size, a cut JPEG, an RGB3 frame and a Y16 bit depth of 7 are refused, and the station reuses its luma buffer without a new allocation

#### Scenario: Colour MJPEG gives the Y plane
- **WHEN** the station decodes a YCbCr 4:2:2 MJPEG frame of a nearly grey image (`crates/oosst-station/src/camera/luma.rs`)
- **THEN** it writes only the Y plane into the reused buffer, each value is within 3 of the source luma, and a frame of another size than the selected mode is refused

#### Scenario: MJPEG decode budget
- **WHEN** a release build decodes a noisy 640×480 YCbCr 4:2:2 MJPEG frame 600 times (`crates/oosst-station/src/camera/luma.rs`, in the Nightly job)
- **THEN** the p50 of the luma decode is at most 1.5 ms

#### Scenario: One decode for each frame
- **WHEN** a complete MJPEG frame with 4:4:4, 4:2:2 or 4:2:0 sampling and an end marker arrives, with or without restart markers (`crates/oosst-station/src/camera/jpeg_scan_tests.rs`)
- **THEN** the first decode accepts the frame, so the station does not decode it a second time

#### Scenario: Damaged frames
- **WHEN** the driver marks 2 of 10 frames as damaged, and a 640×480 MJPEG frame is cut at 30, 60, 90 and 97 % of its data, with and without zeros after the cut (`crates/oosst-station/src/camera/capture_tests.rs`, `crates/oosst-station/src/camera/luma.rs`)
- **THEN** the station processes 8 frames and counts 2 decode errors, refuses each cut frame, also for the single frame of the setup view, and accepts a complete frame without an end marker, with padding after it, or with zeros before a header

#### Scenario: Lost USB packet
- **WHEN** a 640×480 MJPEG frame with an end marker loses 512, 1024 or 3060 bytes of its image data at each of 40 positions, so that it has less image data than its size needs, with and without zeros after the frame (`crates/oosst-station/src/camera/luma.rs`)
- **THEN** the station refuses each of these frames

#### Scenario: Frame with restart markers
- **WHEN** an MJPEG frame with a restart marker after each 1, 7, 21 or 200 MCUs loses 512, 1024 or 3060 bytes at each of 60 positions, or loses 1 or 8 complete restart intervals (`crates/oosst-station/src/camera/jpeg_scan_tests.rs`)
- **THEN** the station refuses each of these frames, and it accepts each complete frame with 4:4:4, 4:2:2, 4:2:0 and 4:4:0 sampling, with and without restart markers, also with bytes of an older frame after the end marker, without Huffman tables, and as a progressive JPEG
