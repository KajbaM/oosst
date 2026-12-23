## ADDED Requirements

### Requirement: FR-SHOT-014 Live-fire A/V drift monitor with a re-calibration suggestion
For each live audio shot, the station SHALL measure the time from the shot sound on the camera clock (t_onset + av_offset_us) to the start of the recoil. When the median of the last 10 shots with one A/V offset is outside −5 ms to 15 ms, the session SHALL get one warning `av_drift` that asks for a new tap test. The monitor SHALL NOT change the offset or a score.

Priority: C (Could) · Milestone: M10 · Ref: 09 §6.4 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Wrong offset
- **WHEN** the recoil of live shots starts 22 ms after the shot sound
- **THEN** the session has no warning after 9 shots, and one warning `av_drift` with a median of 22 ms ± 1.5 ms after 13 shots

#### Scenario: Correct offset
- **WHEN** the recoil of 12 live shots starts 5 ms after the shot sound
- **THEN** the session has no warning

#### Scenario: Simulated recoil
- **WHEN** the offset is wrong by 0, 20 or −15 ms and the simulator gives shots with recoil at 100 fps
- **THEN** the median is the error, at most 5 ms later, and only the errors 20 and −15 ms give a suggestion

#### Scenario: Shots without recoil do not count
- **WHEN** a shot is dry, or a shot with the label `live` has only the motion of a dry shot, or the frame period is more than 20 ms
- **THEN** the shot does not count

#### Scenario: New offset
- **WHEN** a tap test gives a new A/V offset after a suggestion
- **THEN** the monitor needs 10 new shots, and it can suggest again
