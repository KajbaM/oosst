# Detection Specification

## Purpose
Requirements for detection. Migrated from `oosst-spec/docs`. Narrative detail stays in the referenced documents.

## Requirements

### Requirement: FR-DET-001 D1
The system SHALL satisfy this requirement: D1: threshold blob with weighted sub-pixel moments (fixed/Otsu/adaptive threshold, close/open, filters).

Priority: M (Must) · Milestone: M2 · Ref: 08 §4.1 · Origin: `oosst-spec/docs/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the behaviour is exercised as the referenced document describes
- **THEN** the result satisfies the requirement text above

### Requirement: FR-DET-002 D2
The system SHALL satisfy this requirement: D2: radial edge sampling with RANSAC and geometric circle fit, free or fixed radius.

Priority: M (Must) · Milestone: M2 · Ref: 08 §4.2 · Origin: `oosst-spec/docs/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the behaviour is exercised as the referenced document describes
- **THEN** the result satisfies the requirement text above

### Requirement: FR-DET-003 D3
The system SHALL satisfy this requirement: D3: gradient Hough with dark-interior validation, for acquisition and validation.

Priority: M (Must) · Milestone: M2 · Ref: 08 §4.3 · Origin: `oosst-spec/docs/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the behaviour is exercised as the referenced document describes
- **THEN** the result satisfies the requirement text above

### Requirement: FR-DET-005 Fusion modes single, cascade and consensus
The system SHALL satisfy this requirement: Fusion modes `single`, `cascade` and `consensus`. Per-sample method bitmask.

Priority: M (Must) · Milestone: M2 · Ref: 08 §5 · Origin: `oosst-spec/docs/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the behaviour is exercised as the referenced document describes
- **THEN** the result satisfies the requirement text above

### Requirement: FR-DET-006 Candidate scoring when several blobs qualify
The system SHALL satisfy this requirement: Candidate scoring when several blobs qualify.

Priority: M (Must) · Milestone: M2 · Ref: 08 §5 · Origin: `oosst-spec/docs/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the behaviour is exercised as the referenced document describes
- **THEN** the result satisfies the requirement text above

### Requirement: FR-DET-007 Acquire, track and re-acquire search modes with a predicted ROI
The system SHALL satisfy this requirement: Acquire, track and re-acquire search modes with a predicted ROI.

Priority: M (Must) · Milestone: M2 · Ref: 08 §3 · Origin: `oosst-spec/docs/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the behaviour is exercised as the referenced document describes
- **THEN** the result satisfies the requirement text above

### Requirement: FR-DET-008 Validity gates (confidence, radius, jump), with reasons recorded
The system SHALL satisfy this requirement: Validity gates (confidence, radius, jump), with reasons recorded.

Priority: M (Must) · Milestone: M2 · Ref: 08 §6.1 · Origin: `oosst-spec/docs/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the behaviour is exercised as the referenced document describes
- **THEN** the result satisfies the requirement text above

### Requirement: FR-DET-009 Spike suppression with one-frame look-ahead, plus the protocol…
The system SHALL satisfy this requirement: Spike suppression with one-frame look-ahead, plus the protocol retract or display delay.

Priority: M (Must) · Milestone: M2 · Ref: 08 §6.2 · Origin: `oosst-spec/docs/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the behaviour is exercised as the referenced document describes
- **THEN** the result satisfies the requirement text above

#### Scenario: Spike-delay client sees continuous sequence numbers
- **WHEN** a client subscribes to the aim channel with spike_delay true and the tracker reclassifies a one-frame spike
- **THEN** the client receives that sample with x_mm and y_mm set to NaN and the SPIKE and REJECTED flags, and the aim seq has no gap

#### Scenario: Provisional client receives a retraction
- **WHEN** a client subscribes to the aim channel with spike_delay false
- **THEN** the client receives each sample one frame earlier with provisional set to true, and an aim.retract message with seq and t_us for each sample that becomes a spike

### Requirement: FR-DET-010 Gap handling
The system SHALL satisfy this requirement: Gap handling: polyline break, interpolation for metrics only, flags.

Priority: M (Must) · Milestone: M2 · Ref: 08 §6.3 · Origin: `oosst-spec/docs/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the behaviour is exercised as the referenced document describes
- **THEN** the result satisfies the requirement text above

#### Scenario: Short gap is joined dashed
- **WHEN** the tracker releases a valid sample after a gap of at most interp_max_ms
- **THEN** the aim message carries the interpolated_join flag and the live trace draws that join as a dashed line

#### Scenario: Long gap breaks the polyline
- **WHEN** the gap is longer than gap_break
- **THEN** the sample carries segment_start and the live trace draws no line across the gap

### Requirement: FR-DET-011 Optional client-side display smoothing (One-Euro), never applied to…
The system SHALL satisfy this requirement: Optional client-side display smoothing (One-Euro), never applied to stored data.

Priority: S (Should) · Milestone: M5 · Ref: 08 §6.5 · Origin: `oosst-spec/docs/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the behaviour is exercised as the referenced document describes
- **THEN** the result satisfies the requirement text above

### Requirement: FR-DET-012 Debug outputs on demand
The system SHALL satisfy this requirement: Debug outputs on demand: overlay vectors, edge points, mask thumbnails.

Priority: M (Must) · Milestone: M6 · Ref: 08 §8.2 · Origin: `oosst-spec/docs/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the behaviour is exercised as the referenced document describes
- **THEN** the result satisfies the requirement text above

#### Scenario: Debug vectors follow the preview
- **WHEN** a client sends preview.config with debug set to roi, edges or all
- **THEN** the station sends per-frame debug vectors (ROI, prediction, candidates per method, fused circle, method bits) and the UI draws them over the preview

#### Scenario: Mask thumbnail is rate limited
- **WHEN** a client requests debug mask
- **THEN** the station sends a threshold-mask PNG thumbnail at no more than 5 fps, encoded outside the vision thread

#### Scenario: No debug cost without a request
- **WHEN** no client requests debug data
- **THEN** the vision thread does no debug collection and the debug frame counter stays at zero

### Requirement: FR-DET-013 All detection parameters adjustable live, with immediate effect
The system SHALL satisfy this requirement: All detection parameters adjustable live, with immediate effect.

Priority: M (Must) · Milestone: M6 · Ref: 08 §11 · Origin: `oosst-spec/docs/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the behaviour is exercised as the referenced document describes
- **THEN** the result satisfies the requirement text above

### Requirement: FR-DET-014 Per-method live results (centre, radius, confidence, time) and…
The system SHALL satisfy this requirement: Per-method live results (centre, radius, confidence, time) and rejection counters in Settings.

Priority: S (Should) · Milestone: M6 · Ref: 13 §7.3 · Origin: `oosst-spec/docs/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the behaviour is exercised as the referenced document describes
- **THEN** the result satisfies the requirement text above
