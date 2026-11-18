# Capture Specification

## Purpose
Requirements for capture. Migrated from `oosst-spec/docs`. Narrative detail stays in the referenced documents.

## Requirements

### Requirement: FR-CAP-001 Enumerate UVC cameras (name, vendor:product, serial/bus) and select…
The system SHALL satisfy this requirement: Enumerate UVC cameras (name, vendor:product, serial/bus) and select one by a stable id.

Priority: M (Must) · Milestone: M6 · Ref: 14 §8 · Origin: `oosst-spec/docs/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the behaviour is exercised as the referenced document describes
- **THEN** the result satisfies the requirement text above

### Requirement: FR-CAP-002 Enumerate formats, resolutions and frame rates
The system SHALL satisfy this requirement: Enumerate formats, resolutions and frame rates. Select a mode. Show the bandwidth estimate and USB 2.0 warnings.

Priority: M (Must) · Milestone: M6 · Ref: 13 §7.1 · Origin: `oosst-spec/docs/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the behaviour is exercised as the referenced document describes
- **THEN** the result satisfies the requirement text above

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

### Requirement: FR-CAP-005 Enumerate all camera controls (type, min, max, step, default,…
The system SHALL satisfy this requirement: Enumerate **all** camera controls (type, min, max, step, default, current, menus, flags) on Linux V4L2 and Windows KS.

Priority: M (Must) · Milestone: M6 · Ref: 14 §8 · Origin: `oosst-spec/docs/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the behaviour is exercised as the referenced document describes
- **THEN** the result satisfies the requirement text above

### Requirement: FR-CAP-006 Set controls live with read-back verification and per-control debounce
The system SHALL satisfy this requirement: Set controls live with read-back verification and per-control debounce. Show mismatches.

Priority: M (Must) · Milestone: M6 · Ref: 13 §7.1 · Origin: `oosst-spec/docs/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the behaviour is exercised as the referenced document describes
- **THEN** the result satisfies the requirement text above

### Requirement: FR-CAP-007 Persist control values in the equipment profile
The system SHALL satisfy this requirement: Persist control values in the equipment profile. Re-apply them in a defined order on every device (re)open.

Priority: M (Must) · Milestone: M6 · Ref: 16 §4.7 · Origin: `oosst-spec/docs/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the behaviour is exercised as the referenced document describes
- **THEN** the result satisfies the requirement text above

#### Scenario: Control values are scoped to equipment
- **WHEN** two equipment profiles use the same camera with different exposure values
- **THEN** opening a session with each profile applies that profile exposure value in the defined order

### Requirement: FR-CAP-008 Detect camera and microphone disconnects within 1 s
The system SHALL satisfy this requirement: Detect camera and microphone disconnects within 1 s. Reconnect automatically and restore settings.

Priority: M (Must) · Milestone: M6 · Ref: 14 §10 · Origin: `oosst-spec/docs/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the behaviour is exercised as the referenced document describes
- **THEN** the result satisfies the requirement text above

### Requirement: FR-CAP-009 Enumerate and select audio inputs
The system SHALL satisfy this requirement: Enumerate and select audio inputs. Prefer the camera's microphone by default.

Priority: M (Must) · Milestone: M6 · Ref: 09 §2 · Origin: `oosst-spec/docs/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the behaviour is exercised as the referenced document describes
- **THEN** the result satisfies the requirement text above

### Requirement: FR-CAP-010 Capture audio with per-period host timestamps
The system SHALL satisfy this requirement: Capture audio with per-period host timestamps. Maintain the audio clock model (residual exposed).

Priority: M (Must) · Milestone: M6 · Ref: 09 §2.1 · Origin: `oosst-spec/docs/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the behaviour is exercised as the referenced document describes
- **THEN** the result satisfies the requirement text above

### Requirement: FR-CAP-011 Simulator camera and microphone devices driven by scenario files
The system SHALL satisfy this requirement: Simulator camera and microphone devices driven by scenario files.

Priority: M (Must) · Milestone: M4 · Ref: 19 §4 · Origin: `oosst-spec/docs/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the behaviour is exercised as the referenced document describes
- **THEN** the result satisfies the requirement text above

### Requirement: FR-CAP-012 Warn when the delivered fps < 95 % of the requested fps (for example…
The system SHALL satisfy this requirement: Warn when the delivered fps < 95 % of the requested fps (for example because of auto-exposure priority).

Priority: M (Must) · Milestone: M6 · Ref: 10 §6.2 · Origin: `oosst-spec/docs/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the behaviour is exercised as the referenced document describes
- **THEN** the result satisfies the requirement text above
