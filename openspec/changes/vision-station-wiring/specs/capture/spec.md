## MODIFIED Requirements

### Requirement: FR-CAP-003 Capture frames with driver timestamps corrected to mid-exposure, with…
The system SHALL satisfy this requirement: Capture frames with driver timestamps corrected to mid-exposure, with sequence numbers and drop detection. Never block the driver queue.

Priority: M (Must) · Milestone: M6 · Ref: 08 §1 · Origin: `oosst-spec/docs/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the behaviour is exercised as the referenced document describes
- **THEN** the result satisfies the requirement text above

#### Scenario: Frame time is the mid-exposure driver time
- **WHEN** a camera buffer carries a driver timestamp with an end-of-exposure source flag and the exposure time is 2 ms
- **THEN** the frame time on the session clock is the driver timestamp minus 1 ms

#### Scenario: Missing driver timestamp is visible
- **WHEN** a camera buffer has no usable driver timestamp
- **THEN** the station uses the arrival time, sets a timestamp-fallback flag on the frame and counts the fallback in diagnostics

### Requirement: FR-CAP-004 Support GREY, Y16, YUYV/UYVY, NV12/I420 and MJPEG (luma-only decode)
The system SHALL satisfy this requirement: Support GREY, Y16, YUYV/UYVY, NV12/I420 and MJPEG (luma-only decode).

Priority: M (Must) · Milestone: M6 · Ref: 08 §2 · Origin: `oosst-spec/docs/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the behaviour is exercised as the referenced document describes
- **THEN** the result satisfies the requirement text above

#### Scenario: Station luma equals core luma
- **WHEN** the station receives a GREY, Y16, YUYV, UYVY, NV12, I420 or MJPEG frame
- **THEN** the luma plane is identical to the plane that the core luma extractor gives for the same bytes

#### Scenario: Y16 bit depth is a setting
- **WHEN** a Y16 camera delivers sample value 4095 and the Y16 bit-depth setting is 12
- **THEN** the luma value is 255
