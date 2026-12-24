## ADDED Requirements

### Requirement: FR-SEN-016 Respiration sources and quality
The station SHALL take respiration from a waveform sensor, from RR intervals or as a rate of a device, in this order of priority. Each rate SHALL have its source and a quality flag. The UI SHALL show the source with the rate, and SHALL show "no data" when no source fulfils its limits.

Priority: S (Should) · Milestone: M11 · Ref: 18 §4 · Origin: project owner request, 2026-12-24

#### Scenario: Two sources
- **WHEN** a waveform sensor gives 12 breaths/min and the RR intervals give 14
- **THEN** the display shows "12 /min, belt", and both `resp.rate.v1` values are in the session

#### Scenario: Waveform sensor lost
- **WHEN** the waveform sensor disconnects and the RR intervals fulfil their limits
- **THEN** within 15 s the display shows "14 /min, from heart beats"

### Requirement: FR-SEN-017 Respiration rate from RR intervals
The core SHALL estimate the respiration rate from 60 s of RR intervals of a chest sensor, from 6 to 30 breaths/min. It SHALL give no value for a chain shorter than 45 s, for a spectrum peak with less than 50 % of the band power, or for a rate above 45 % of the heart rate.

Priority: S (Should) · Milestone: M11 · Ref: 18 §4 · Origin: project owner request, 2026-12-24

#### Scenario: Regular breath
- **WHEN** synthetic RR intervals have a mean of 850 ms and a sine of ±40 ms at 0.25 Hz for 60 s
- **THEN** the rate is 15 ± 1 breaths/min, and the source is "RR intervals"

#### Scenario: No breath signal
- **WHEN** synthetic RR intervals have a mean of 850 ms and random noise of 20 ms (SD) with the seed 42
- **THEN** the core gives no value

#### Scenario: Short chain
- **WHEN** the chain is 40 s long
- **THEN** the core gives no value

#### Scenario: Wrist sensor
- **WHEN** the RR intervals come from a sensor on the wrist
- **THEN** the core gives no value

### Requirement: FR-SEN-018 Breath metrics at the shot
With a respiration waveform, the core SHALL compute for each shot `resp.hold_s`, the length of the breath hold that ends at the shot, and `resp.level_at_shot_pct`, the lung level between the median bottom (0) and the median top (100) of the breaths of the last 60 s. A hold below 1.5 s SHALL be 0. With fewer than 3 breaths, both SHALL have no value.

Priority: S (Should) · Milestone: M13 · Ref: 18 §5 · Origin: project owner request, 2026-12-24

#### Scenario: Hold after an exhalation
- **WHEN** a synthetic waveform has 10 breaths from 0 to 1, then goes to 0.2 and stays there for 7.0 s until the shot
- **THEN** `resp.hold_s` is 7.0 ± 0.3 and `resp.level_at_shot_pct` is 20 ± 2

#### Scenario: Shot without a hold
- **WHEN** the waveform is a sine from 0 to 1 at 0.25 Hz until the shot
- **THEN** `resp.hold_s` is 0.0

#### Scenario: Rate source only
- **WHEN** the session has `resp.rate.v1` and no `resp.v1`
- **THEN** both metrics have no value

### Requirement: FR-SEN-019 Respiration lane
History SHALL show the respiration waveform of a shot as a lane and SHALL mark the breath hold that ends at the shot. Without a waveform, History SHALL show the rate as a lane with its source, and SHALL NOT draw a breath curve.

Priority: C (Could) · Milestone: M13 · Ref: 13 §6 · Origin: project owner request, 2026-12-24

#### Scenario: Marked hold
- **WHEN** the user opens a shot with `resp.hold_s` 7.0
- **THEN** the lane has a marked area from −7.0 s to 0 s

#### Scenario: Rate only
- **WHEN** the session has a rate from RR intervals and no waveform
- **THEN** the lane "Respiration rate" shows steps in breaths/min and the source "from heart beats"
