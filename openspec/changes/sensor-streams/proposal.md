## Why
The project owner asked on 2026-12-24 for sensor inputs: an IMU on the gun, a trigger force sensor, heart rate and respiration. All of them need the same base: a way to open a sensor, one clock, storage, a live channel and a simulated source. This change builds that base once. The other sensor changes add only their device protocol, their metrics and their UI texts.

## What exists already

| Part | State |
|---|---|
| Stream kinds `hr.bpm.v1`, `hr.rr.v1`, `imu.v1`, `resp.v1`, `trigger.force.v1`, `ecg.v1` with codec (FR-EXT-001) | Built, marked reserved |
| Tables `stream` and `stream_chunk`, chunk container, `GET …/streams` | Built. The station writes only `aim.v1`, `audio.env.v1` and `sys.perf.v1` |
| `SourceAdapter` with `kind`, `discover`, `status`, `controls`, `streams` (FR-EXT-002) | Built for the camera, the audio and the simulator. `open`, `start` and `stop` do not exist |
| Analyzer registry (FR-EXT-003), lane component (FR-EXT-004), device cards (FR-EXT-006) | Built |
| Channel codes from `0x10` and `sensor.announce` (FR-EXT-005) | Reserved. The announcement gets `not_implemented` |
| `.oosst` export without physiology streams (NFR-SEC-006) | Built |
| Clock model for a source other than audio (`docs/design/18` §1 X4) | Not built. The audio model is specific to audio periods |
| Sensor transport (BLE, USB serial), sensor storage, live sensor channel, simulated sensors | Not built |

## What Changes
- New capability `sensors` with FR-SEN-001 to FR-SEN-010:
  - a sensor adapter with `open`, `start` and `stop`, off by default, and only for devices that the user selects
  - a clock model for each sensor stream, with a quality class
  - storage of the raw samples, live channels, a live value and History lanes
  - device status, readiness and diagnostics
  - the wire protocol `oosst.sensor.v1` for microcontroller sensors, first over USB serial
  - simulated sensors in the scenario file
- FR-EXT-001 (modified): new kind `resp.rate.v1`. No kind is reserved after this change.
- FR-EXT-002 (modified): the sensor sources use the same adapter interface.

## Out of scope
- BLE and heart rate (`ble-heart-rate`), respiration (`respiration`), the IMU metrics (`gun-imu`), the trigger metrics (`trigger-pressure`), the watch app (`garmin-watch-app`).
- Sensors through the browser (Web Bluetooth, Web Serial). `sensor.announce` keeps the answer `not_implemented`. The reasons are in `docs/design/18` §6.
- Firmware for a specific board. This change has only the protocol and a reference encoder in the tests.

## Impact
Capabilities: new `sensors`; modified `extensibility`. Code: `oosst-core` (`stream`, new `sensor` module), `oosst-station` (`sources`, history writer, hub channels, diagnostics, simulator), `web/` (devices, lanes, live value). Dependency: `serialport` (`default-features = false`) (ADR-026, proposed). Storage: no new table and no migration. Milestone: M11 (base) and M13. The owner decided on 2026-12-25 that this work starts before the acceptance of M9 (Q-SEN-2).

## Order of the sensor changes
1. `sensor-streams` (this change)
2. `ble-heart-rate` (needs 1)
3. `respiration` (needs 1 and the RR intervals of 2)
4. `gun-imu` (needs 1)
5. `trigger-pressure` (needs 1; it is independent of 4)
6. `garmin-watch-app` (needs 1, 2 and 3). Its test on the watch (task 1) can run at once.
