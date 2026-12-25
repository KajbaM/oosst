## ADDED Requirements

### Requirement: FR-SEN-001 Sensor adapter that cannot disturb the session
The station SHALL open, start and stop each sensor through one adapter interface. Sensor batches SHALL reach the session actor through a bounded queue of their own that drops the oldest batch and counts the loss for each stream. A sensor that is slow, fails or disconnects SHALL NOT delay or drop an aim sample, a shot or a command.

Priority: S (Should) · Milestone: M11 · Ref: 18 §2 · Origin: project owner request, 2026-12-24

#### Scenario: Full sensor queue
- **WHEN** a test sensor sends 300 batches while the session actor takes none, and the queue holds 256 batches
- **THEN** the queue has the newest 256 batches, the drop counter of the stream is 44, and the actor inbox for aim samples has its full capacity

#### Scenario: Sensor disconnect during a session
- **WHEN** the simulated IMU disconnects for 3 s in a session with 10 planned shots
- **THEN** the session records the 10 shots, the pipeline drops of the camera do not increase, and the adapter opens the sensor again within 2 s after its return

#### Scenario: Sensor thread fails
- **WHEN** the thread of a sensor adapter panics
- **THEN** the station logs the error, the sensor has the status "not connected" with the reason, and the session continues

### Requirement: FR-SEN-002 Sensors are off until the user selects a device
The setting `sensors.enabled` SHALL be false by default. While it is false, the station SHALL open no sensor port and start no radio scan. The station SHALL connect only to a sensor that the user selected, and SHALL connect to it again after a restart. The user SHALL be able to forget a sensor.

Priority: S (Should) · Milestone: M11 · Ref: 18 §7 · Origin: project owner request, 2026-12-24

#### Scenario: New station
- **WHEN** a station with a new library starts while a USB serial sensor is connected
- **THEN** the station does not open the port, and `GET /api/v1/devices/sources` has no sensor source

#### Scenario: Port that the user did not select
- **WHEN** `sensors.enabled` is true, two serial ports exist and the user selected one of them
- **THEN** the station opens the selected port only, and lists the other one with its USB vendor id, product id and serial number

#### Scenario: Forget a sensor
- **WHEN** the owner selects "Forget" for a connected sensor
- **THEN** the station closes it within 1 s, and does not open it after a restart

### Requirement: FR-SEN-040 Physiological sensor data only for the owner
Until the consent rules of NFR-SEC-007 exist, the station SHALL give data of the kinds with the tag `physiology` only to the role `owner`. Each other role, which includes a hub, SHALL get no message, no channel table entry, no stored stream, no record count and no export with this data. The diagnostics SHALL have no record count of these kinds.

Priority: M (Must) · Milestone: M11 · Ref: 18 §7, 17 §3.5 · Origin: `sensor-streams`

#### Scenario: Counters of a heart rate sensor
- **WHEN** a sensor sent one `hr.rr.v1` record, and the owner and a coach read `GET /api/v1/devices/sources`
- **THEN** the owner gets the received counter 1, and the coach gets the counter `null`

#### Scenario: Diagnostics
- **WHEN** a client reads the diagnostics or the owner exports the bundle
- **THEN** the stream `hr.rr.v1` has its kind and no received counter

#### Scenario: Stored streams and session file
- **WHEN** a stored session has one stream of each sensor kind, and a coach and the owner read `GET /api/v1/sessions/{id}/streams` and the export with `include_physiology=true`
- **THEN** the owner gets 7 streams and the file, and the coach gets only `imu.v1` and `trigger.force.v1` and the answer 403 `not_allowed` for the file

#### Scenario: Live channels
- **WHEN** an owner and a coach subscribe to all channels, and a sensor sends `hr.rr.v1` records and `trigger.force.v1` records
- **THEN** the owner gets both, and the coach gets only `sensor.trigger.force.v1` and no message, `withheld`, `gap` or channel table entry for `sensor.hr.rr.v1`

### Requirement: FR-SEN-003 Clock model for each sensor stream
The core SHALL map the device time of each sensor stream to the session clock in `i64` µs with an offset, a drift and a residual over a window of 60 s. It SHALL give each stream the quality class `fine`, `medium` or `coarse`. The times of a stream SHALL never go back, and a new fit SHALL NOT change a stored time.

Priority: S (Should) · Milestone: M11 · Ref: 18 §3 · Origin: project owner request, 2026-12-24

#### Scenario: Round trip over a serial link
- **WHEN** a synthetic device clock runs 80 ppm fast, one time request is sent each second for 120 s, and each direction takes 0.3 to 2.0 ms
- **THEN** after 10 s each mapped time differs from the true time by 1.5 ms or less, and the drift estimate is 80 ± 20 ppm at 120 s

#### Scenario: Arrival times only
- **WHEN** a synthetic device sends its time with a batch each 20 ms and the latency is random from 5 to 45 ms
- **THEN** after 60 s the mapped time is 4 to 8 ms after the true time, the method is `arrival_envelope`, `offset_known` is false and the quality is `coarse`

#### Scenario: Device restart
- **WHEN** the device time goes from 90 000 000 µs back to 0
- **THEN** the model starts a new segment, the counter of clock restarts is 1, and no sample has a time before the sample that came before it

#### Scenario: Late frames are not a clock jump
- **WHEN** the frames of 3 s arrive together, then the link is 2 s behind and catches up in 4 s, then no frame comes for 5 min
- **THEN** the counter of clock restarts stays 0, and each mapped time is 0 to 2.5 ms after the true time for a link delay of 1 to 3 ms

#### Scenario: 32-bit device timer
- **WHEN** the device time falls from 4 294 967 295 µs to 0 while the frames continue
- **THEN** the mapped times continue without a step, and the counter of clock restarts stays 0

### Requirement: FR-SEN-004 Raw sensor samples in the session
While a session is `created` or `running`, the station SHALL store each received sensor sample as a stream of its kind with the device, the scales and the clock segments. A crash SHALL lose no more sensor data than aim data. A delete of the session SHALL delete its sensor rows. The change SHALL need no new table.

Priority: S (Should) · Milestone: M11 · Ref: 16 §4.4, §5 · Origin: project owner request, 2026-12-24

#### Scenario: Stored samples
- **WHEN** a simulated session of 60 s with an IMU at 1000 Hz ends
- **THEN** the stream `imu.v1` has 60 000 ± 20 samples, `clock_json` has the method and at least one segment, and `meta_json` has `acc_lsb_per_g` and `gyro_lsb_per_dps`

#### Scenario: Crash
- **WHEN** the station process is killed 30 s after the session start with each commit below 100 ms
- **THEN** the recovered session has the sensor samples up to 29 s or later

#### Scenario: Session delete
- **WHEN** the user deletes the session and the undo time expires
- **THEN** no row of `stream` or `stream_chunk` has the session id

#### Scenario: Dropped samples stay visible
- **WHEN** the queue dropped 3 batches of a stream
- **THEN** the stored stream has a chunk break at the loss, and `meta_json` has the number of lost samples

### Requirement: FR-SEN-005 Live sensor channels
The station SHALL send each sensor stream to the subscribed clients on its channel `sensor.<kind>` with its own sequence numbers and `gap` messages. A stream above `sensors.live_max_hz` (default 100) SHALL send the smallest and largest value of each interval and SHALL mark the frame as reduced.

Priority: S (Should) · Milestone: M11 · Ref: 17 §3.5 · Origin: project owner request, 2026-12-24

#### Scenario: Two clients
- **WHEN** two clients subscribe to `sensor.hr.bpm.v1` and one of them does not read for 5 s
- **THEN** the other client gets each record without delay, and the slow client gets the records or an explicit `gap`

#### Scenario: Reduced view
- **WHEN** a trigger force stream at 1000 Hz has one sample of 9 N between samples of 2 N
- **THEN** the frame has the mode 1, and the interval of this sample has the largest value 9 N

#### Scenario: Channel table
- **WHEN** a client connects
- **THEN** the channel table of `welcome` has the code 18 (`0x12`) for `sensor.imu.v1`

### Requirement: FR-SEN-006 Sensor status, readiness and diagnostics
The device card of a sensor SHALL show the connection, the battery, the signal, the rate, the lost samples and the clock quality. A selected sensor that is not connected SHALL give a readiness item `warn`, never `fail`. The diagnostics SHALL have the counters of each sensor and SHALL NOT have a sample value or a hardware address.

Priority: S (Should) · Milestone: M11 · Ref: 18 §7, 13 §3 · Origin: project owner request, 2026-12-24

#### Scenario: Sensor not connected
- **WHEN** a selected sensor is off and no session runs
- **THEN** the readiness has the item `warn` with the name of the sensor, and the user can start a session

#### Scenario: Diagnostics bundle
- **WHEN** the user exports the diagnostics bundle while a heart rate sensor gives 72 beats/min
- **THEN** the bundle has the received, lost and refused counters and the clock residual, and it has no heart rate and no Bluetooth address

### Requirement: FR-SEN-007 Wire protocol for microcontroller sensors
The station SHALL accept the protocol `oosst.sensor.v1` over a USB serial port: frames with a type, a sequence number, the device time, a length and a CRC-32. It SHALL count each refused frame and each gap of the sequence numbers. It SHALL send only time requests and stream settings to the device.

Priority: S (Should) · Milestone: M13 · Ref: 18 §8 · Origin: project owner request, 2026-12-24

#### Scenario: Damaged byte
- **WHEN** one payload byte of frame 5 of 10 data frames changes to another value that is not zero
- **THEN** the station takes the other 9 frames, the refused counter is 1 and the gap counter is 1

#### Scenario: Unknown stream kind
- **WHEN** the `hello` of a device has the kind `gps.v1`
- **THEN** the station does not start this stream, and the device card shows `unknown stream kind "gps.v1"`

#### Scenario: Random data
- **WHEN** the port gives 1 MB of random bytes
- **THEN** the parser accepts no data frame, uses 64 KB of buffer or less and does not stop

### Requirement: FR-SEN-008 Simulated sensors
The simulator SHALL give heart rate, RR, respiration, IMU and trigger force from the object `sensors` of the scenario file as deterministic functions of the seed and the scenario time. The ground truth SHALL have the beat times, the breath phase and the force curve. The simulator SHALL inject a sensor disconnect, lost samples and a clock jump.

Priority: S (Should) · Milestone: M11 · Ref: 19 §4 · Origin: project owner request, 2026-12-24

#### Scenario: Same seed
- **WHEN** two runs use `testdata/scenarios/sensors_ap10.json` with the seed 42
- **THEN** the samples of each sensor kind are equal in both runs

#### Scenario: Old scenario
- **WHEN** the station starts with `testdata/scenarios/basic_ap10.json`, which has no object `sensors`
- **THEN** no simulated sensor exists, and the ground truth equals the ground truth before this change

### Requirement: FR-SEN-009 Live value of a sensor
The Live view and the Coach view SHALL show the newest value of each selected sensor with its unit when the user turns this display on. A value older than 5 s SHALL show as "no data" and not as a number.

Priority: S (Should) · Milestone: M11 · Ref: 18 §7 · Origin: project owner request, 2026-12-24

#### Scenario: Old value
- **WHEN** the simulated heart rate sensor sends 72 beats/min and then nothing for 6 s
- **THEN** the display shows "72 bpm", and after 5 s it shows "no data"

#### Scenario: Display off
- **WHEN** a new client opens the Live view
- **THEN** no sensor value shows until the user turns it on

#### Scenario: Station that cannot connect a sensor
- **WHEN** the station has no way to connect a sensor, and the user edits the layout of the Coach view (`web/e2e/coach.spec.ts`, `web/e2e/sensors.spec.ts`)
- **THEN** the editor does not offer the panel "Sensors", and a station that can connect a sensor offers it

### Requirement: FR-SEN-010 Sensor lanes in History
History SHALL show one timeline lane for each stored sensor stream of the session with the lane component of FR-EXT-004. A stream with two units SHALL have one lane for each unit. The time axis SHALL be the axis of the aim lanes. The lane of a stream with the clock quality `coarse` SHALL show this quality.

Priority: S (Should) · Milestone: M11 · Ref: 18 §7, 13 §6 · Origin: project owner request, 2026-12-24

#### Scenario: Lanes of a session
- **WHEN** the user opens a shot of a session with trigger force and heart rate streams
- **THEN** History shows a lane "Trigger force" in N and a lane "Heart rate" in bpm, and the time 0 of both is the shot time

#### Scenario: Session without sensors
- **WHEN** the user opens a session without a sensor stream
- **THEN** History shows no sensor lane and no empty place
