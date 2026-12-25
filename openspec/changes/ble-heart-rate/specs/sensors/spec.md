## ADDED Requirements

### Requirement: FR-SEN-011 Heart rate from the standard Bluetooth service
The station SHALL read the heart rate, the contact state and the RR intervals from a sensor with the Bluetooth Heart Rate Service (0x180D, characteristic 0x2A37). A scan SHALL run only on a user command and for 15 s at most. A sensor without RR intervals SHALL give the heart rate only, and the device card SHALL tell this.

Priority: S (Should) · Milestone: M11 · Ref: 18 §4 · Origin: project owner request, 2026-12-24

#### Scenario: Heart rate with one RR interval
- **WHEN** a notification has the bytes `10 48 00 04`
- **THEN** the station stores one `hr.bpm.v1` record with 72 and one `hr.rr.v1` record with 1000.0 ms

#### Scenario: Contact and two RR intervals
- **WHEN** a notification has the bytes `16 3C 34 03 9A 03`
- **THEN** the heart rate is 60, the contact flag is set, and the RR intervals are 800.78125 ms and 900.390625 ms in this order

#### Scenario: Heart rate with 16 bits
- **WHEN** a notification has the bytes `01 2C 01`
- **THEN** the heart rate is 300 and no RR record exists

#### Scenario: Short notification
- **WHEN** a notification has the bytes `10 48 00`
- **THEN** the station refuses it, the refused counter is 1, and no record is stored

#### Scenario: Sensor without RR intervals
- **WHEN** a sensor sends 60 notifications without RR intervals
- **THEN** the device card shows "Heart rate only, no beat times"

#### Scenario: Device without the service in the scan
- **WHEN** another program widens the scan, and Bluetooth reports one device with 0x180D and one device without it
- **THEN** the list has only the device with 0x180D

#### Scenario: Bluetooth is blocked
- **WHEN** the system blocks the Bluetooth adapter and the user starts "Find sensors"
- **THEN** no scan starts, and the UI shows "Bluetooth is blocked" and not "no sensor found"

### Requirement: FR-SEN-012 Beat times from RR intervals
The core SHALL calculate the time of each beat from the sum of the RR intervals and the arrival times of the notifications. It SHALL give the residual and SHALL mark the constant offset as not known. A lost notification SHALL start a new chain. The stored RR records SHALL NOT change.

Priority: S (Should) · Milestone: M11 · Ref: 18 §3 · Origin: project owner request, 2026-12-24

#### Scenario: Synthetic chest strap
- **WHEN** a synthetic strap gives beats of 800 ± 50 ms for 20 min, one notification each second, with a latency of 20 to 50 ms and the seed 42
- **THEN** the standard deviation of the beat time error is 10 ms or less, and the mean error is reported as not known

#### Scenario: Lost notification
- **WHEN** the notification at 600 s with two RR intervals of 800 ms is lost
- **THEN** the core gives two chains, and no beat time exists between them

### Requirement: FR-SEN-013 Heart rate at the shot
The core SHALL compute for each shot `hr.bpm_at_shot`, the mean heart rate over the 5 s before the shot, and `hr.delta_10s`, the heart rate 1 s before the shot minus the heart rate 10 s before it. When the newest record is more than 3 s older than the shot, both SHALL have no value.

Priority: S (Should) · Milestone: M11 · Ref: 18 §5 · Origin: project owner request, 2026-12-24

#### Scenario: Falling heart rate
- **WHEN** the heart rate is 90 until 6 s before the shot and 80 after it, with one record each second
- **THEN** `hr.bpm_at_shot` is 80 and `hr.delta_10s` is −10

#### Scenario: Sensor lost
- **WHEN** the last heart rate record is 8 s before the shot
- **THEN** both metrics have no value, and the shot table shows an empty cell

### Requirement: FR-SEN-014 Place of the shot in the heart cycle
After the session, the core SHALL compute `hr.cardiac_phase_pct`: the time from the last beat before the shot divided by the RR interval around the shot, in %. It SHALL give a value only for a chest sensor with a chain of 5 min or more and a residual of 10 ms or less. The UI SHALL call it a relative value.

Priority: C (Could) · Milestone: M11 · Ref: 18 §5 · Origin: project owner request, 2026-12-24

#### Scenario: Shot between two beats
- **WHEN** the beats are at 100.000 s and 100.800 s, the shot is at 100.200 s, and the chain has 10 min and a residual of 6 ms
- **THEN** `hr.cardiac_phase_pct` is 25.0

#### Scenario: Wrist sensor
- **WHEN** the Body Sensor Location is 2 (wrist) and the sensor sends RR intervals
- **THEN** the metric has no value, and its help text gives the reason

#### Scenario: Short chain
- **WHEN** the chain is 3 min long
- **THEN** the metric has no value

### Requirement: FR-SEN-015 Session view of the heart cycle
History SHALL show the shots of a session on a circle of the heart cycle with the score of each shot, the number of shots and the length of the mean vector (0 to 1). With fewer than 20 shots with a value, the view SHALL show the points only. The view SHALL give no advice.

Priority: C (Could) · Milestone: M11 · Ref: 18 §5 · Origin: project owner request, 2026-12-24

#### Scenario: Equal places
- **WHEN** 20 shots all have the value 25.0 %
- **THEN** the length of the mean vector is 1.00

#### Scenario: Few shots
- **WHEN** 12 shots have a value
- **THEN** the view shows 12 points, the text "12 shots, not sufficient for a statistic" and no mean vector
