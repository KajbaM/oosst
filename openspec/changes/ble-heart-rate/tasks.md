Each numbered group is one pull request of 800 changed lines or less. The change `sensor-streams` groups 1 to 6 must be merged first.

## 1. Privacy before data

- [ ] 1.1 Tests: a coach client gets no message, also no `withheld`, for the physiological channels (FR-SEN-040); the exports have no `hr.*` metric without the opt-in; "Delete physiological data" keeps the shots (NFR-SEC-006, NFR-SEC-007)
- [ ] 1.2 Consent for each shooter, role filter for channels, streams and metrics, delete command
- [ ] 1.3 Filter of the `.oosst`, CSV, JSON and PDF exports; update `docs/design/16` §7 and §8

## 2. Core: heart data

- [ ] 2.1 Tests: vectors of the Heart Rate Measurement, a property test with random bytes (FR-SEN-011)
- [ ] 2.2 `oosst_core::sensor::heart`: parser and flags
- [ ] 2.3 Tests with the synthetic strap, then the RR chain (FR-SEN-012)

## 3. Metrics

- [ ] 3.1 Tests with exact values, then the analyzers `hr.level` and `hr.cycle` (FR-SEN-013, FR-SEN-014)
- [ ] 3.2 Recompute job: the heart cycle metric after the session; update `docs/design/11`

## 4. Station: BLE adapter

- [ ] 4.1 Tests with a fake BLE transport: scan filter, connect, notification, loss, reconnect (FR-SEN-011)
- [ ] 4.2 `btleplug` adapter, after the owner accepts ADR-026; `cargo deny`, the licence of `libdbus` in the third-party notices, a test of the dynamic libraries of the release binary, `Recommends: bluez`
- [ ] 4.3 Linux tests with a simulated `org.bluez` on a private D-Bus (`docs/design/18` §9, level 2)
- [ ] 4.4 Messages for the states of design decision 7, on Linux and on Windows

## 5. UI

- [ ] 5.1 Unit tests, then code: "Find sensors", select, place of the sensor, consent
- [ ] 5.2 Unit tests, then code: metrics in the shot table and the shot card
- [ ] 5.3 Tests, then code: session view of the heart cycle (FR-SEN-015)
- [ ] 5.4 Playwright with `sensors_ap10.json`: consent, live value, metric, export without heart data

## 6. Documentation

- [ ] 6.1 User documentation: heart rate with the Garmin Venu 4 and with a chest strap, and the privacy rules

## 7. Hardware tests (need a device)

- [ ] 7.1 Garmin Venu 4, first with a generic BLE tool on a phone (`docs/design/18` §10 has the steps and the table). Record: the advertised services, the flags byte of 0x2A37 (bit 4 = RR), the notification rate, the pairing need, the broadcast with and without an activity, two centrals at one time, and the connection to the phone during the broadcast
- [ ] 7.2 Garmin Venu 4 with the station on Linux and on Windows for 30 min: reconnect after the shooter leaves the range of the radio
- [ ] 7.3 Chest strap with RR intervals: length and residual of the chain in a session of 60 shots
- [ ] 7.4 Raspberry Pi 4: the Wi-Fi delay of the live view with a BLE connection, on 5 GHz and on 2.4 GHz. The rights of the service user and the delay during a scan on 5 GHz are verified (2026-12-25, design decision 1 and Risks)
