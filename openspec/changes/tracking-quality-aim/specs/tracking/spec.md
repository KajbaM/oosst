## MODIFIED Requirements

### Requirement: FR-TRK-005 Compute the tracking-quality ratio and show it in the footer
The core SHALL compute the tracking quality as valid samples over expected samples in percent (camera: the valid samples plus the lost ones between two valid samples at most `trace.trace_gap_ms` apart; simulator and replay: the covered time over the median sample interval). The footer SHALL show the value on every view, with the level `warn` below `ui.footer.tracking_warn_pct` (default 98 %).

Priority: M (Must) · Milestone: M5 · Ref: 08 §6.3 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the tracker diagnostics report 100 lost samples in the aim for each 900 valid samples
- **THEN** the footer item `track` shows "90.0%" with the level `warn`, also on the Diagnostics view

#### Scenario: Quality from the live trace
- **WHEN** the simulator trace has no missing sample
- **THEN** the footer item `track` shows "100.0%" with the level `ok`

#### Scenario: Missing samples lower the quality
- **WHEN** a trace of 10 ms samples over 1 s has a gap of 190 ms
- **THEN** the core gives 82 valid of 101 expected samples, and with no expected sample it gives no value

#### Scenario: Gun down between two shots
- **WHEN** the target is not in the image for longer than `trace.trace_gap_ms`, and no sample is lost while the gun is on the target
- **THEN** the counter `lost_in_aim` stays the same, the footer item `track` shows "100.0%", and it shows "--" after 10 s without a target
