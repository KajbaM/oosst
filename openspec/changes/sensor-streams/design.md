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
A new trait `SensorAdapter: SourceAdapter` has these three calls. The camera pipeline and the audio service keep their own start and stop, because their real-time threads work. Rejected: one trait for all inputs. It changes the capture code without a benefit.

### 2. One thread or task for each transport, then one bounded queue
- A serial adapter has a thread with a name (`sensor-serial`). A BLE adapter uses the runtime.
- The adapter decodes frames, applies the clock model and sends batches of at most 20 ms to the session actor through a bounded queue of 256 batches.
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
- A batch carries the segment of its samples, so a dropped batch does not lose a segment of another batch. The adapter gives all arrivals of one read to the clock before it maps the first frame.

### 4. Storage uses the existing tables
- The history writer gets one generic writer for each open sensor stream. `audio.env.v1` and `sys.perf.v1` already use this pattern (`history/streams.rs`).
- A uniform stream starts a new chunk when the measured time differs from the uniform time by more than half a period. Thus the drift of the device clock does not accumulate.
- `stream.meta_json` has the scales, the range, the calibration of the device and the adapter version. `stream.source_json` has the device id, the name and the firmware.
- The version is in the kind id (`imu.v1`), in the chunk header and in the `user_version` of the library. No table changes, so no migration is necessary (A12). A station of an older version ignores unknown kinds.
- The station stores sensor samples only while a session is `created` or `running`, as for the audio envelope.

### 5. Live channels show a reduced view, storage has all samples
- Codes: `0x10` `hr.bpm.v1`, `0x11` `hr.rr.v1`, `0x12` `imu.v1`, `0x13` `resp.v1`, `0x14` `resp.rate.v1`, `0x15` `trigger.force.v1`, `0x16` `ecg.v1`.
- Frame: `u8 code, u8 version, u16 count, u64 seq, u8 mode, 7 bytes reserved`, then records of `i64 t_us` and the values.
- A stream with a rate above `sensors.live_max_hz` (default 100) sends the smallest and the largest value of each interval (mode 1). The mode is in the frame, so the client knows that it does not have all samples (A10). History reads the stored samples.
- Rejected: all 1000 Hz samples to each client. A display cannot show them, and a tablet on Wi-Fi would pay for them.

### 6. Wire protocol `oosst.sensor.v1`
The hardware of the trigger sensor is not decided (Q-SEN-5). The protocol does not depend on the transport or on the microcontroller. All numbers are little-endian.

**Frame**

| Off | Type | Field |
|---|---|---|
| 0 | u8 | type: 1 `hello`, 2 `data`, 3 `sync_request`, 4 `sync_answer`, 5 `status`, 6 `config`, 7 `config_answer` |
| 1 | u8 | protocol version = 1 |
| 2 | u8 | stream index in `hello`; 0 for the other types |
| 3 | u8 | flags of the data frame: bit 0 saturated, bit 1 samples lost before this frame |
| 4 | u32 | frame sequence number of the device; it wraps |
| 8 | u64 | device time in µs from the start of the device; for `data`, the time of the first sample |
| 16 | u16 | payload length in bytes, 1024 or less |
| 18 | … | payload |
| 18 + n | u32 | CRC-32 (IEEE) of all bytes before it |

- **USB serial (first transport).** The device is a USB CDC ACM port. Each frame is COBS-encoded and ends with one zero byte. So the receiver finds the next frame after a lost byte.
- **BLE (optional, later).** One notification has one frame without COBS. The device limits the payload to the negotiated MTU. The service and characteristic UUIDs are random 128-bit values that the BLE task generates and records in `docs/design/17`.
- **`hello`** is JSON (UTF-8): `{"proto":"oosst.sensor.v1","device_id":"…","name":"…","firmware":"…","streams":[{"kind":"imu.v1","rate_hz":1000,"range":{…},"scale":{…}}]}`. The device sends it once a second until it receives `config` with `start`. A kind that the registry does not have gives an error in the device status.
- **`data`** has whole records of the kind in the layout of `docs/design/16` §5.3. An ADC of a load cell sends `i32` counts with `"raw":"i32"` in `hello`; the station converts them (`trigger-pressure`).
- **`sync_request`** has a `u32` id. The device answers with the id, its receive time and its send time. The station sends one request each second.
- **`status`** has the battery in % (255 = none), the temperature in 0.1 °C (`i16`, −32768 = none) and the lost samples since the start (`u32`).
- **`config`** has a JSON object: `start`, `stop`, or a rate of the list in `hello`. No message makes the device move or switch a part of the gun.

The parser is in the core. It refuses a wrong CRC, a wrong length and an unknown type, and counts each refusal.

### 7. Device selection
- `sensors.enabled` is false by default. With false, the station opens no port, starts no radio and lists no sensor.
- The user selects a device in Settings → Devices. The station opens only this device again after a restart or a reconnect.
- The station sends nothing to a serial port that the user did not select. The list shows the USB vendor, product and serial number, which the station reads without an open. A blind open can reset or disturb other equipment.
- Sensors of the gun belong to the equipment profile. Sensors of the body belong to the shooter. Both references are `app_setting` rows.

### 8. Simulated sensors
The scenario file gets an optional object `sensors`. Each value is a deterministic function of the seed and the scenario time (A15). The model uses the same shooter as the camera: the pulse, the breath and the shot times are equal in the aim trace and in the sensors. Thus a test can compare a metric with the ground truth. The faults are `sensor_disconnect`, `sensor_drop` and `sensor_clock_jump`.

## Risks
- **Two USB devices on the gun.** The camera and the microphone already use the cable. A USB hub on the gun adds mass, and the camera bandwidth stays in one controller. The hardware tasks measure it.
- **USB permissions on Linux.** A serial port needs the group `dialout` on Debian. The `.deb` adds the service user to this group. For a desktop user, the UI shows the command, as for the camera.
- **Disk load.** The IMU and the trigger add about 16 kB in each second. The flush interval and the chunk size do not change.
- **Bench and soak.** The soak gets a variant with all simulated sensors. The limits of NFR-LAT-001 and NFR-REL-002 do not change.
