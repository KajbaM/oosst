## MODIFIED Requirements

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
