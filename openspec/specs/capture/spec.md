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

### Requirement: FR-CAP-004 Support GREY, Y16, YUYV/UYVY, NV12/I420 and MJPEG (luma-only decode)
The system SHALL satisfy this requirement: Support GREY, Y16, YUYV/UYVY, NV12/I420 and MJPEG (luma-only decode).

Priority: M (Must) · Milestone: M6 · Ref: 08 §2 · Origin: `oosst-spec/docs/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the behaviour is exercised as the referenced document describes
- **THEN** the result satisfies the requirement text above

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
