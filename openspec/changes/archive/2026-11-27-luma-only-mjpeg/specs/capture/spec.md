## MODIFIED Requirements

### Requirement: FR-CAP-004 Support GREY, Y16, YUYV/UYVY, NV12/I420 and MJPEG (luma-only decode)
The station SHALL extract an 8-bit luma plane from GREY, Y16, YUYV, UYVY, NV12, I420 and MJPEG frames with the core luma rules and the row stride. Y16 SHALL shift by `camera.y16_bits` (default 10, 8 to 16) and saturate at 255. MJPEG SHALL decode to luma only. A frame with bad geometry or another format SHALL be refused.

Priority: M (Must) · Milestone: M6 · Ref: 08 §2 · Origin: `oosst-spec/docs/04-functional-requirements.md`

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
