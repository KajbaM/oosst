Each numbered group is one pull request of 800 changed lines or less. The change `sensor-streams` must be merged first.

## 1. Core: metrics

- [ ] 1.1 Tests with synthetic signals: 10 Hz, 3 Hz, a step before the shot, a roll angle, a saturated sample (FR-SEN-023)
- [ ] 1.2 Analyzers `imu.tremor`, `imu.sway`, `imu.release`, `imu.cant`; update `docs/design/11`

## 2. Core: alignment

- [ ] 2.1 Tests: a known rotation and offset, noise, a sweep on one axis only (FR-SEN-021)
- [ ] 2.2 Rotation from the sweeps and gravity
- [ ] 2.3 Tests, then code: offset from the cross-correlation and from the taps (FR-SEN-022)

## 3. Simulator

- [ ] 3.1 Tests, then code: the angular rate from the simulated aim path, gravity, a click, a mount rotation and an offset

## 4. Station and wizard

- [ ] 4.1 Tests, then code: IMU data in the sweep steps and in the tap test; the result in the equipment profile

## 5. UI

- [ ] 5.1 Unit tests, then code: wizard step result, metric columns and lanes
- [ ] 5.2 Playwright with `sensors_ap10.json`: wizard with an IMU, metrics in History
- [ ] 5.3 User documentation: mounting, safety, removal before a competition

## 6. Reference firmware

- [ ] 6.1 Decide with the owner the board and the place of the firmware (Q-SEN-4)
- [ ] 6.2 Firmware with `oosst.sensor.v1`: IMU at 1000 Hz, timer time stamps, `hello`, `status`

## 7. Hardware tests (need a board and a gun)

- [ ] 7.1 Noise at rest for 10 min; compare with the data sheet
- [ ] 7.2 Tap test with camera, microphone and IMU; compare the three offsets
- [ ] 7.3 A 60-shot dry-fire session: mass on the gun, movement of the mount, cable
- [ ] 7.4 Air gun and .22 live fire: saturation and mount, only after a safety check by the owner
