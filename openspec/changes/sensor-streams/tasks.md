Each numbered group is one pull request of 800 changed lines or less. In each group, the test task is first.

## 1. Core: stream kinds and clock model

- [x] 1.1 Tests: the ten kinds, golden bytes of `resp.rate.v1`, no reserved kind (FR-EXT-001)
- [x] 1.2 Add `resp.rate.v1` and remove the reserved mark; update `docs/design/16` §5.3
- [x] 1.3 Tests: clock model with a drift of +80 ppm, a random latency, a jump and a device restart (FR-SEN-003)
- [x] 1.4 `oosst_core::sensor::clock` with the methods `round_trip`, `arrival_envelope` and `arrival`

## 2. Core: wire protocol

- [x] 2.1 Tests: frame vectors, property test of COBS and CRC, a random byte stream never panics (FR-SEN-007)
- [x] 2.2 `oosst_core::sensor::wire`: frame parser, encoder and `hello` validation
- [x] 2.3 Move the protocol text of the design to `docs/design/17` as the reference for firmware authors

## 3. Station: adapter and queue

- [x] 3.1 Tests: a full queue drops the oldest batch and counts it; a panic of a sensor thread does not stop the session (FR-SEN-001)
- [x] 3.2 Trait `SensorAdapter`, sensor manager, one bounded queue for each stream to the session actor; extend `GET /api/v1/devices/sources` (FR-EXT-002)
- [x] 3.3 Tests, then code: settings `sensors.*`, off by default, device selection (FR-SEN-002)

## 4. Simulated sensors

- [x] 4.1 Tests: the same seed gives the same samples; the ground truth has the beats, the breath phase and the force curve (FR-SEN-008)
- [x] 4.2 Scenario object `sensors`, the simulated adapter and the three faults; update `docs/design/19` §4
- [x] 4.3 Scenario `testdata/scenarios/sensors_ap10.json` with all kinds

## 5. Storage

- [x] 5.1 Tests: a stored stream reads back equal; a crash loses 1 s or less; a session delete removes the rows (FR-SEN-004)
- [x] 5.2 Generic stream writer in `history/sensor_streams.rs`, `clock_json` with segments, `meta_json`
- [x] 5.3 Test and code: export and import of each kind

## 6. Live channels

- [x] 6.1 Tests: two clients get equal frames; a gap is explicit; the reduced view has the smallest and largest value (FR-SEN-005)
- [x] 6.2 Channels `sensor.<kind>` in the stream hub; update `docs/design/17` §3.5

## 7. Serial adapter

- [ ] 7.1 Tests with a pseudo terminal (Linux) and an in-memory port (Windows): hello, data, unplug, reconnect (FR-SEN-007)
- [ ] 7.2 `serialport` adapter (`default-features = false`, so that the `.deb` needs only `libc6`), after the owner accepts ADR-026; licence exception for `MPL-2.0` in `deny.toml`
- [ ] 7.3 Group `dialout` for the service user in the `.deb`; permission text in the UI

## 8. UI

- [x] 8.1 Unit tests, then code: sensor cards with clock quality, select and forget a device (FR-SEN-006)
- [x] 8.2a Unit tests, then code: History lanes from the channel names (FR-SEN-010)
- [x] 8.2b Unit tests, then code: live value widget (FR-SEN-009)
- [x] 8.3 Playwright: `sensors_ap10.json` shows each lane and value; a disconnect shows a warning
- [x] 8.4 User documentation: Settings → Devices → Sensors

## 9. Load

- [x] 9.1 Soak variant with all simulated sensors (`OOSST_SOAK_SENSORS=1`); compare the aim latency p95 and the drops with the soak without sensors
- [x] 9.2 The same run on the Raspberry Pi 4 test device
  - Result (2026-12-25, 1800 s, YUYV 100 fps with a frame loop of 100 frames): with all simulated sensors 0 drops, 0 late camera frames of 185641, aim latency p95 4.11 → 2.85 ms (largest 4.63), RSS 132624 → 143708 kB. Without sensors: 0 drops, 0 late of 185639, p95 3.91 → 4.09 ms (largest 4.55), RSS 128756 → 142656 kB. The sensors changed neither the drops nor the latency.

## 10. Hardware tests (need a board; not a condition for groups 1 to 8)

- [ ] 10.1 Any USB microcontroller board with test firmware that sends a counter at 1000 Hz: no lost sample in 30 min on Linux and on Windows
- [ ] 10.2 Measure the round trip and the residual of the clock model on USB serial
- [ ] 10.3 Measure the camera frame rate with a USB hub on the gun
