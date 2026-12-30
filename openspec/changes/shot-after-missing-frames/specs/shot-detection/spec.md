## ADDED Requirements

### Requirement: FR-SHOT-017 Missing camera frames do not reject a shot
The gate G4 SHALL NOT start the tracking time before a shot again for a gap in which the camera gave no frame, when the gap is not longer than `trace.trace_gap_ms`. The time of this gap SHALL NOT count as tracking. A gap longer than `trace.gap_break_ms` with frames that show no target SHALL start the tracking time again.

Priority: M (Must) · Milestone: M9 · Ref: 09 §5

#### Scenario: Missing frames before the shot
- **WHEN** the aim is on the target for 600 ms, the camera then gives no frame for 400 ms (longer than `trace.gap_break_ms`), and a sound comes after 200 ms more with the aim on the target (`crates/oosst-station/src/shot_decision.rs`)
- **THEN** the station accepts the shot

#### Scenario: Frames without the target
- **WHEN** the same 400 ms have frames, and the frames show no target
- **THEN** the station rejects the sound with `not_aiming`

#### Scenario: Limits
- **WHEN** a gap without frames is longer than `trace.trace_gap_ms`, or the time with a visible target before and after the gap is less than `shot.min_tracking_before_ms` (`crates/oosst-core/src/audio/context.rs`)
- **THEN** G4 fails
