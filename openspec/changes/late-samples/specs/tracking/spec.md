## ADDED Requirements

### Requirement: FR-TRK-007 Camera stall and late samples
The station SHALL report a target loss for a camera stall when, for longer than `trace.gap_break_ms`, the camera gives no frame and the tracker releases no sample. It SHALL also report the loss when no sample comes for 1 s while the camera gives frames. A delay between a frame and its sample SHALL NOT give a loss or a break of the trace. In a replay, the check SHALL use the frame times on the data clock.

Priority: M (Must) · Milestone: - · Ref: 08 §7

#### Scenario: Late samples
- **WHEN** a sample comes 192 ms after its frame, and the next group of samples comes 150 ms later while the camera gives frames (`crates/oosst-station/src/camera/platform/tests.rs`)
- **THEN** the station reports no loss

#### Scenario: Silent camera
- **WHEN** the camera gives no frame for longer than the gap break
- **THEN** the station reports the loss

#### Scenario: Pipeline without samples
- **WHEN** the camera gives frames, but the tracker releases no sample for more than 1 s
- **THEN** the station reports the loss
