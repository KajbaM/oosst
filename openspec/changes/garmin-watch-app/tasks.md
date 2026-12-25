Each numbered group is one pull request of 800 changed lines or less. Group 1 can start at once. Groups 2 to 5 wait for the result of group 1 and for `respiration`.

## 1. Test on the watch (needs the Garmin Venu 4 of the owner; no product code)

- [ ] 1.1 Do task 7.1 of `ble-heart-rate` (steps and table in `docs/design/18` §10, about 10 min): is bit 4 of the flags byte (RR) set in the broadcast?
- [ ] 1.2 A test app shows on the watch: the largest rates of `getMaxSampleRateForSensorType`, the beat intervals and `respirationRate` with the time of each change
- [ ] 1.3 Count the breaths for 5 min at 6, 12 and 18 breaths/min; compare with `respirationRate`
- [ ] 1.4 The test app writes one packet each second to a BLE peripheral test tool on a PC for 30 min: lost packets, reconnect, battery use, state of the phone connection and of the broadcast
- [ ] 1.5 Record one activity with "Log HRV" on and one Breathwork activity; list the messages of the FIT files
- [ ] 1.6 Write the results into this change; the owner decides about the gate

## 2. Station: watch link

- [ ] 2.1 Tests: packet vectors, wrong version, wrong token, sequence gap (FR-SEN-029, FR-SEN-030)
- [ ] 2.2 Core parser; UUIDs and packet format in `docs/design/17`
- [ ] 2.3 Tests with a fake transport, then the GATT server on Linux, after the owner accepts the library for the peripheral role
- [ ] 2.4 Windows GATT server with a check of the peripheral role

## 3. Simulator

- [ ] 3.1 Tests, then code: a simulated watch with lost packets and a restart

## 4. Watch app

- [ ] 4.1 Unit tests in the Connect IQ simulator: packets, code of 6 digits, no data (FR-SEN-031)
- [ ] 4.2 App: start and stop, state of the connection, heart rate, respiration rate
- [ ] 4.3 Build instructions, licence header, privacy text

## 5. UI

- [ ] 5.1 Tests, then code: pair and forget a watch, state of the link
- [ ] 5.2 User documentation: installation on the watch, privacy, limits of the respiration rate

## 6. FIT import (independent of groups 2 to 5)

- [ ] 6.1 Tests with a synthetic FIT file, a damaged file and a file of another day (FR-SEN-032)
- [ ] 6.2 Reader, after the decision for Q-SEN-10; time alignment in the core
- [ ] 6.3 UI: import in History, move the data on the time axis

## 7. Hardware tests

- [ ] 7.1 A 60-shot session with the app on Linux, on Windows and on the Raspberry Pi 4
- [ ] 7.2 Compare the beat intervals with a chest strap at the same time, standing, with the arm down and with the arm raised
