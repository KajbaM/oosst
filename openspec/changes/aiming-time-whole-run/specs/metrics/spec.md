## MODIFIED Requirements

### Requirement: FR-MET-001 Classic per-shot metrics
The core SHALL compute the classic per-shot metrics (T, 10.0, 10a0, 10.5, S1, S2, DA, L and the others of docs/11 §2) for each shot from its trace, over the control time before the shot.

Priority: M (Must) · Milestone: M1/M8 · Ref: 11 §2 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** a shot has a trace that is stationary at the target centre for the whole control time
- **THEN** 10.0 and 10.5 are 100 %, S1 and S2 are 0 mm/s, L is 0 mm, and the values show in the shot table and the last-shot card

#### Scenario: Uncovered time is not outside
- **WHEN** samples are missing in the control window
- **THEN** the percent values use the covered time only, and a coverage below the limit flags the shot as low coverage

#### Scenario: Recoil flag
- **WHEN** a session has a `dry` shot and a `cartridge` shot
- **THEN** the metric row of the `cartridge` shot has the flag `recoil` = true and the row of the `dry` shot has `recoil` = false, live, in a History read and in the recompute job

#### Scenario: A window without samples
- **WHEN** a shot has no samples in the metric window (`fr_met_001_a_window_without_samples_gives_no_value`)
- **THEN** the time shares, the speeds and the trace lengths have no value, `coverage_pct` is 0, and `da_mm` has its value from the shot position

#### Scenario: Long aiming time
- **WHEN** in a live session the aim stays in the aiming zone for 12 s before a shot
- **THEN** `aiming_time_s` of the shot is 12.0 ± 0.1 at the decision and after the follow-through, and equals the value of a read of the stored session
