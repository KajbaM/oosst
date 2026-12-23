## MODIFIED Requirements

### Requirement: FR-CAL-006 A/V tap-test wizard (median/MAD, acceptance criteria)
The tap-test step SHALL find the video onset of each tap as the start of the first motion whose displacement from the mean of the 200 ms before the tap exceeds max(6σ, 0.3 px). Lost frames at the shake SHALL give no onset. A sound without an onset SHALL NOT be a tap. The step SHALL store av_offset_us = median(t_video − t_audio), report the MAD, and accept only N ≥ 5 and MAD ≤ 3 ms.

Priority: M (Must) · Milestone: M6 · Ref: 09 §6.2 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the core gets the deltas 11.2, 12.0, 12.4, 11.8, 12.1 and 30.0 ms (`crates/oosst-core/src/geometry/mod.rs`, C3)
- **THEN** `av_offset_us` is 12 050, the MAD is 300 µs and the result is accepted, 4 deltas are not accepted, and the deltas 0, 0, 5, 10 and 10 ms are not accepted

#### Scenario: Tap test accepts a consistent offset
- **WHEN** the simulator generates 6 taps with a 12 ms video delay and 1 ms jitter
- **THEN** the wizard measures the video onset per tap, stores av_offset_us within 1 ms of 12 ms and reports the MAD

#### Scenario: Tap test rejects inconsistent taps
- **WHEN** fewer than 5 taps are found or the MAD is above 3 ms
- **THEN** the wizard does not store the offset and asks the user to repeat

#### Scenario: Video onset between frames
- **WHEN** frames at 100 fps show a still aim, and a move at 0.025 px/ms starts at 1.195 s (`crates/oosst-core/src/wizard/tests_tap.rs`)
- **THEN** the video onset is 1.195 s ± 1 µs, also with a baseline σ of 0.1 px, and without a move or a baseline there is no onset

#### Scenario: Taps are 1 s apart
- **WHEN** a second sound comes 300 ms after a tap
- **THEN** the step does not count it as a tap

#### Scenario: Station takes sounds as taps
- **WHEN** a sound arrives while the tap-test step runs in a camera session (`crates/oosst-station/src/session_actor/tests_storage.rs`)
- **THEN** the session actor gives the sound to the step as a tap, not as a shot candidate

#### Scenario: The frame rate gives no systematic error
- **WHEN** the simulator gives taps with a 12 ms video delay at 60, 100, 125 and 250 fps, at 40 phases between the taps and the frames (`crates/oosst-core/src/wizard/tests_tap.rs`)
- **THEN** the mean offset at each frame rate is 12.0 ± 1 ms

#### Scenario: Lost frames at the shake
- **WHEN** two or more frames are missing at the threshold crossing, or in the 200 ms after the sound of a still aim, at 100 fps
- **THEN** the sound has no onset, with the problem `frames_lost`, and one missing frame still gives an onset

#### Scenario: Other sounds between the taps
- **WHEN** a sound comes from before the first detection of the step, a neighbour shoots 0.4 s before each of 6 taps, or 16 sounds without a shake come before the 6 taps
- **THEN** the step finds the 6 taps, it ignores and counts the early sound, and the list keeps the last 10 sounds without a shake with the problem `no_shake`

#### Scenario: AT-SHOT-06 offset of 8 taps
- **WHEN** the simulator gives 8 taps at 250 fps with a 12.0 ms video delay and up to 1 ms jitter, at 4 phases between the taps and the frames
- **THEN** `av_offset_us` is 12.0 ± 0.5 ms and the result is accepted
