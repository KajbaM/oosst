## ADDED Requirements

### Requirement: FR-SEN-024 Trigger force source
The station SHALL take the trigger force from a sensor at 500 to 2000 Hz, as counts of an ADC or in newtons. It SHALL store the force in N with the zero and the scale, so that the counts can be calculated again. A rate below 500 Hz SHALL show a warning, and the station SHALL still store the data.

Priority: S (Should) · Milestone: M13 · Ref: 18 §4 · Origin: project owner request, 2026-12-24

#### Scenario: Counts to newtons
- **WHEN** the zero is 10 000 counts, the scale is 50 000 counts/N and the device sends 255 165
- **THEN** the stored force is 4.9033 N, and the calculation back gives 255 165 ± 1 counts

#### Scenario: Slow converter
- **WHEN** the `hello` of the device gives a rate of 80 Hz
- **THEN** the device card shows "80 Hz is too slow for pull details", and the stream is in the session

### Requirement: FR-SEN-025 Calibration of the trigger force
The user SHALL be able to set the zero and the scale with a known mass. The station SHALL keep them for each equipment profile. A session without a calibration SHALL store the force and SHALL mark it as not calibrated. A new calibration SHALL NOT change stored samples.

Priority: S (Should) · Milestone: M13 · Ref: 18 §4 · Origin: project owner request, 2026-12-24

#### Scenario: Known mass
- **WHEN** the zero is 10 000 counts and the user puts 500 g on the shoe, which gives 255 165 counts
- **THEN** the scale is 50 000 ± 10 counts/N

#### Scenario: Finger on the trigger during the zero
- **WHEN** the standard deviation of the signal is 0.3 N in the 2 s of the zero step
- **THEN** the station refuses the zero and asks the user to remove the finger

### Requirement: FR-SEN-026 Trigger metrics at the shot
The core SHALL compute `trigger.peak_n`, `trigger.pull_ms`, `trigger.jump_pct` and `trigger.hold_150ms_pct` for each shot from the force. Without a scale, only `trigger.peak_n` SHALL have no value. Without a zero, with the clock quality `coarse` or with a gap in the window, all SHALL have no value.

Priority: S (Should) · Milestone: M13 · Ref: 18 §5, 11 · Origin: project owner request, 2026-12-24

#### Scenario: Even pull
- **WHEN** the force rises in a line from 0 to 5.0 N in the 500 ms before the shot and stays at 5.0 N for 300 ms
- **THEN** `trigger.peak_n` is 5.0, `trigger.pull_ms` is 450 ± 2, `trigger.jump_pct` is 10 ± 1 and `trigger.hold_150ms_pct` is 100

#### Scenario: Sudden pull
- **WHEN** the force is 1.0 N until 30 ms before the shot and then rises to 5.0 N at the shot
- **THEN** `trigger.jump_pct` is 80 ± 1

#### Scenario: Finger off the trigger
- **WHEN** the force is 5.0 N at the shot and 1.0 N from 100 ms after it
- **THEN** `trigger.hold_150ms_pct` is 20

### Requirement: FR-SEN-027 Force lane and comparison of pulls
History SHALL show the trigger force of a shot as a lane with a line at the shot time. It SHALL show the force curves of up to 10 selected shots on one time axis with the shot at 0 s, with the same shot selection as the trace overlay (FR-REP-004).

Priority: S (Should) · Milestone: M13 · Ref: 13 §6 · Origin: project owner request, 2026-12-24

#### Scenario: Three shots
- **WHEN** the user selects the shots 2, 5 and 9 for the overlay
- **THEN** the view shows three force curves with their shot numbers from −1.0 s to 0.5 s

#### Scenario: Shot without force data
- **WHEN** the shot 5 has no force data
- **THEN** the view shows two curves and the text "Shot 5: no trigger data"

### Requirement: FR-SEN-028 Safety notice for the trigger sensor
Before the first use of a trigger force sensor with an equipment profile, the UI SHALL show a safety notice: unloaded gun, dry fire, free cable, no change of the trigger parts, removal before a competition. The station SHALL start the sensor only after the owner accepts the notice.

Priority: M (Must) · Milestone: M13 · Ref: 18 §4 · Origin: project owner request, 2026-12-24

#### Scenario: Notice not accepted
- **WHEN** the owner selects a trigger force sensor and closes the notice
- **THEN** the station does not start the stream, and the device card shows "Safety notice not accepted"

#### Scenario: Second gun
- **WHEN** the owner accepted the notice for one equipment profile and changes to another profile with the same sensor
- **THEN** the UI shows the notice again
