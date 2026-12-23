## MODIFIED Requirements

### Requirement: FR-DET-009 Spike suppression with one-frame look-ahead
With `gate.spike_filter` on, the tracker SHALL hold each valid sample one frame. It SHALL mark the sample a spike when it lies more than J from the midpoint of its neighbours and the neighbours are closer than J, with J = max(3 px, 4 × median step). The station SHALL give each client the delayed sample or a provisional sample plus `aim.retract`.

Priority: M (Must) · Milestone: M2 · Ref: 08 §6.2 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the aim moves 0.5 px per frame and one frame is 30 px off the path, inside the 40 px jump allowance (`crates/oosst-core/src/vision/tracker_tests.rs`)
- **THEN** that sample has `SPIKE` and `REJECTED` and no x, no valid sample is at the spike position, the prediction stays within 1 px of the path, and the counters show 1 spike, 22 valid and 0 rejected

#### Scenario: Spike-delay client sees continuous sequence numbers
- **WHEN** a client subscribes to the aim channel with spike_delay true and the tracker reclassifies a one-frame spike
- **THEN** the client receives that sample with x_mm and y_mm set to NaN and the SPIKE and REJECTED flags, and the aim seq has no gap

#### Scenario: Provisional client receives a retraction
- **WHEN** a client subscribes to the aim channel with spike_delay false
- **THEN** the client receives each sample one frame earlier with provisional set to true, and an aim.retract message with seq and t_us for each sample that becomes a spike

#### Scenario: Look-ahead holds one frame only
- **WHEN** the tracker runs with and without the spike filter (`crates/oosst-core/src/vision/tracker_tests.rs`)
- **THEN** each new valid sample is held as provisional for one frame, the released spike carries its seq to retract, a rejected sample is not held, without the filter nothing is held and a one-frame jump stays valid, a step that stays is not a spike, and a 25 px spike in a 3 px per frame sway is caught

#### Scenario: Impostor disk never appears in the output
- **WHEN** the tracker with the default cascade sees a disc that moves 1 px per frame and on frame 10 only an impostor disc 30 px away (`crates/oosst-core/src/vision/accuracy_tests.rs`)
- **THEN** frame 10 is not valid and has `SPIKE` or `REJECTED`, the 19 valid samples are within 0.1 px of the true position, and the 20 frames give 20 samples

#### Scenario: The last sample before a loss waits one frame
- **WHEN** the tracker confirms the held sample with a frame that has no target, so no new `aim` message follows (`crates/oosst-station/src/hub_tests.rs`, `session_actor/tests_runtime.rs`)
- **THEN** a client with `spike_delay` true receives the held sample at that frame, no client receives a message about the confirmation, and the aim seq has no gap

#### Scenario: End of the capture
- **WHEN** a capture ends after its 12th frame with a valid disc (`crates/oosst-station/src/camera/capture_tests.rs`)
- **THEN** the station classifies the sample of the 12th frame without the look-ahead and holds no sample
