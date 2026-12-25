Each numbered group is one pull request of 800 changed lines or less. The changes `sensor-streams` and `ble-heart-rate` groups 1 to 4 must be merged first.

## 1. Core: rate

- [ ] 1.1 Tests: synthetic RR series with a known rate, noise only, a breath hold, a rate above the limit (FR-SEN-017)
- [ ] 1.2 `oosst_core::sensor::respiration`: rate from the RR chain
- [ ] 1.3 Tests, then code: rate from a waveform, source priority and flags (FR-SEN-016)

## 2. Core: breath metrics

- [ ] 2.1 Tests with exact values: hold time, level, fewer than 3 breaths (FR-SEN-018)
- [ ] 2.2 Analyzer `resp.breath`; update `docs/design/11` and `docs/design/18` §5

## 3. Simulator

- [ ] 3.1 Tests, then code: waveform with holds from the breath model of the shooter; the RR intervals follow the breath

## 4. UI

- [ ] 4.1 Unit tests, then code: live rate with its source, "no data" state
- [ ] 4.2 Unit tests, then code: respiration lane with the holds (FR-SEN-019)
- [ ] 4.3 Playwright with `sensors_ap10.json`: rate, lane, metric columns
- [ ] 4.4 User documentation: what the rate and the hold tell, and their limits

## 5. Hardware tests (need a device)

- [ ] 5.1 Chest strap with RR intervals: count the breaths by hand for 10 min standing without a gun and 10 min with shots; compare with the rate
- [ ] 5.2 Record the accelerometer of a chest strap with the app of a third party, standing and with shots, and look for the breath and the hold in the curve
- [ ] 5.3 If 5.2 does not show the hold, select a belt sensor with the owner (Q-SEN-7); record the waveform in a 60-shot session
- [ ] 5.4 Compare the hold time with a video of the chest for 20 shots
- [ ] 5.5 Set the default limits of design decisions 3 and 4 from this data, with a spec change if a scenario changes
