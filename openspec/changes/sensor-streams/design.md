## Context
`docs/design/18` defines the extension points. Rules that limit the design: the real-time path does not block (A4), one writer (A5), one sequence for each client (A6), `i64` µs on the session clock (A7), raw data (A9), no silent drops (A10) and the core without I/O (A1).

Data rates of the planned sensors:

| Sensor | Rate | Payload | Data in one hour |
|---|---|---|---|
| Heart rate and RR | about 1 to 3 records a second | 8 bytes | less than 0.1 MB |
| Respiration waveform | 25 Hz | 4 bytes | 0.4 MB |
| Trigger force | 1000 Hz | 4 bytes | 14.4 MB |
| IMU | 1000 Hz | 12 bytes | 43.2 MB |

The sizes are before compression.

## Goals and non-goals
- Goals: one path for each sensor from the device to the metric; a wrong or slow sensor never disturbs the aim, the shot or the session.
- Non-goals: a sensor does not decide a shot in this change. A sensor does not control the gun.

## Decisions

### 1. The adapter gets `open`, `start` and `stop` only for sensors
A new trait `SensorAdapter` has `discover` and `open`. An open device has `run`, which reads the device until the stop request of the station. A drop closes the device. So each transport has the same start, stop, new try and panic protection from the sensor manager. The source list has one `SourceAdapter` entry for each sensor, because each sensor has its own status. The camera pipeline and the audio service keep their own start and stop, because their real-time threads work. Rejected: one trait for all inputs. It changes the capture code without a benefit.

### 2. One thread for each selected device, then one bounded queue for each stream
- The sensor manager runs each selected device on a thread `sensor-N`. A driver that hangs or panics stops only its own device. A BLE adapter can wait for the runtime on this thread.
- The adapter decodes frames, applies the clock model and sends batches of at most 20 ms to the session actor. Each stream has a bounded queue of 256 batches, so a flood of one stream does not drop the batches of another one.
- The session actor empties the queues on its 33 ms tick. No sensor message goes through the command inbox.
- Each sample has a number in its stream. Lost, refused and dropped samples have numbers too, so a jump of the number shows a loss to the storage.
- The station refuses and counts a sample whose time goes back or is more than 1 s in the future, a value that is not a number, and a rate above 1.25 times the declared rate (with a burst of 5 s).
- A full queue drops the oldest batch and counts it for each stream. The aim samples, the shots and the commands have their own capacity, so a sensor cannot use it.

### 3. Clock model in the core
`oosst_core::sensor::clock` is a pure function of (device time, arrival time) pairs. It supports four methods:

| Method | Input | Expected error (synthetic test, not a measured value) |
|---|---|---|
| `round_trip` | Time request and answer of the wire protocol; the line between the requests (lower limits of the offset) and the answers (upper limits) | 1.5 ms or less over USB serial |
| `arrival_envelope` | Device time of the last sample and arrival time of each frame; a line below (arrival − device) | The smallest latency of the link stays as an unknown constant |
| `arrival` | Arrival time only, minus `sensors.arrival_latency_ms` (default 30) | ±50 ms |
| `event` | A constant from taps that the audio and the sensor both see (`gun-imu`) | 2 ms or less |

*Refined 2026-12-25 (implementation of group 1):*
- The method follows from the data. A clock that gets answers uses `round_trip`, else `arrival_envelope`. After 60 s of frames without an answer it uses the arrivals again.
- Each pair gives a limit of the offset, because no message arrives before it goes out. The result is the mean of all lines with a drift of ±500 ppm that keep the limits. A late message does not change it. In a simulation it was better than the pair with the smallest round trip and than a regression.
- The window is 60 s, or the newest 10 pairs after a pause. The model gives the offset, the drift in ppm (positive = fast device clock) and the residual (median absolute deviation).
- A device time that goes back by more than 2 s, a frame that is more than 50 ms early, frames that are more than 50 ms late for 1 s with a constant delay, or answers that no line with ±500 ppm explains start the model again. The station counts it (`restarts`). A late burst is not a jump. A 32-bit timer that wraps at 2^32 µs is not a restart.
- One device has one `SensorClock`. Each stream has one `StreamClock`, which gives one line (segment) for each frame. A new fit applies to the next frames only, and only when it changes a time by more than 0.2 ms. When a correction goes back, the stream runs at 90 % until it is on the new line, so its times never go back.
- Quality class: `fine` when the residual and the largest error of the constant offset (half of the smallest round trip) are 2 ms or less; `medium` when both are 10 ms or less; else `coarse`. An analyzer declares the class that it needs.
- `stream.clock_json` is `{method, offset_us, drift_ppm, residual_us, offset_known, offset_error_us, quality, restarts, segments: [{t_dev_us, t_us, drift_ppm, quality}], segments_joined}`. Thus the device time of each sample can be calculated again (A9). The top `quality` is the lowest class of the segments, so an analyzer can look at the segment of its shot. `ClockLog` keeps 1024 segments; then it joins the parts with the smallest step and counts them.
- Work of the model for 1 s of an IMU with 1000 samples/s and one frame for each sample: 80 µs with round trips and 89 µs without them (`cargo bench -p oosst-core --bench sensor`, development computer with other load, 2026-12-25). This is 0.01 % of one core. The Raspberry Pi 4 is not measured.
- A batch carries the segment of its samples, so a dropped batch does not lose a segment of another batch. The adapter gives all arrivals of one read to the clock before it maps the first frame.

### 4. Storage uses the existing tables
*Refined 2026-12-25 (implementation of group 5):* one stream row for each device and kind. The session actor finds a loss from the sample numbers of the batches, so a pause is not a loss. `meta_json` has the sum as `lost_samples`. The actor empties the queues before each session command, so the samples from before a pause or the end are in the session.
- The history writer gets one generic writer for each open sensor stream. `audio.env.v1` and `sys.perf.v1` already use this pattern (`history/streams.rs`).
- A uniform stream starts a new chunk when the measured time differs from the uniform time by more than half a period. Thus the drift of the device clock does not accumulate.
- `stream.meta_json` has the scales, the range, the calibration of the device and the adapter version. `stream.source_json` has the device id, the name and the firmware.
- The version is in the kind id (`imu.v1`), in the chunk header and in the `user_version` of the library. No table changes, so no migration is necessary (A12). A station of an older version ignores unknown kinds.
- The station stores sensor samples only while a session is `created` or `running`, as for the audio envelope.

### 5. Live channels show a reduced view, storage has all samples
- Codes: `0x10` `hr.bpm.v1`, `0x11` `hr.rr.v1`, `0x12` `imu.v1`, `0x13` `resp.v1`, `0x14` `resp.rate.v1`, `0x15` `trigger.force.v1`, `0x16` `ecg.v1`.
- Frame: `u8 code, u8 version, u16 count, u64 seq, u8 mode, u8 source, u16 reserved, u32 lost`, then records of `i64 t_us` and the values (`docs/design/17` §3.5.4).
- *Refined 2026-12-25 (group 6).* `source` is the number of the device, because two devices can give the same kind. `lost` makes a loss before the session visible in the live view too (A10). The values are `f32` in the unit of the channel, so the client needs no scale factor (A2). One frame has one sequence number.
- A stream with a rate above `sensors.live_max_hz` (default 100) sends the smallest and the largest value of each interval (mode 1). The mode is in the frame, so the client knows that it does not have all samples (A10). History reads the stored samples.
- Rejected: all 1000 Hz samples to each client. A display cannot show them, and a tablet on Wi-Fi would pay for them.

### 6. Wire protocol `oosst.sensor.v1`
The hardware of the trigger sensor is not decided (Q-SEN-5). The protocol does not depend on the transport or on the microcontroller.

*Implemented 2026-12-25 (group 2).* The reference for firmware authors is `docs/design/17` §7, and the code is `oosst_core::sensor::wire`. The first transport is a USB serial port with COBS frames; BLE is a later option. The service and characteristic UUIDs for BLE are random 128-bit values that the BLE task generates and records in `docs/design/17`.

The parser is in the core. It refuses a wrong CRC, a wrong length, another version and an unknown type, and counts each refusal. Its buffer has the size of one frame (1051 bytes).

### 7. Device selection
- `sensors.enabled` is false by default. With false, the station opens no port, starts no radio and lists no sensor.
- The user selects a device in Settings → Devices. The station opens only this device again after a restart or a reconnect.
- The station sends nothing to a serial port that the user did not select. The list shows the USB vendor, product and serial number, which the station reads without an open. A blind open can reset or disturb other equipment.
- One `app_setting` row for each selected device keeps the selection. A simulated sensor needs a selection as each other sensor.
- No link of a sensor to an equipment profile or to a shooter in this change. `trigger-pressure` uses one sensor with more than one profile, and `ble-heart-rate` brings the consent of the shooter. Each one adds the link that it needs.

### 7a. Physiological kinds only for the owner
The consent rules come with `ble-heart-rate`. Until then, only the role `owner` gets the kinds with the tag `physiology` (FR-SEN-040). A `withheld` message is not enough: `hr.rr.v1` sends one message for each beat, so the time and the number of the messages are the heart rate. Thus the other roles get no message and no channel table entry, and their record counters are null. The diagnostics have no record count of these kinds, because a support bundle goes to other persons.

### 8. Simulated sensors
The scenario file gets an optional object `sensors`. Each value is a deterministic function of the seed and the scenario time (A15). The model uses the same shooter as the camera: the pulse, the breath and the shot times are equal in the aim trace and in the sensors. Thus a test can compare a metric with the ground truth. The faults are `sensor_disconnect`, `sensor_drop` and `sensor_clock_jump`.

*Implemented 2026-12-25 (group 4).* The devices go through the manager, the clock model, the queue and the selection, so a test with them covers the way of a real sensor. The heart rate and the respiration device have no answer to a time request (as a radio sensor), and the IMU and the trigger device answer once a second (as a serial device).

## Risks
- **Two USB devices on the gun.** The camera and the microphone already use the cable. A USB hub on the gun adds mass, and the camera bandwidth stays in one controller. The hardware tasks measure it.
- **USB permissions on Linux.** A serial port needs the group `dialout` on Debian. The `.deb` adds the service user to this group. For a desktop user, the UI shows the command, as for the camera.
- **Disk load.** The IMU and the trigger add about 16 kB in each second. The flush interval and the chunk size do not change.
- **Bench and soak.** The soak gets a variant with all simulated sensors. The limits of NFR-LAT-001 and NFR-REL-002 do not change.
