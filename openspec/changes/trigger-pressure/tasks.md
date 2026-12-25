Each numbered group is one pull request of 800 changed lines or less. The change `sensor-streams` must be merged first.

## 1. Core: conversion and calibration

- [ ] 1.1 Tests: counts to N and back, zero with noise, weight step, zero drift (FR-SEN-024, FR-SEN-025)
- [ ] 1.2 `oosst_core::sensor::trigger`

## 2. Core: metrics

- [ ] 2.1 Tests with exact curves: ramp, step, two stages, no force after the shot (FR-SEN-026)
- [ ] 2.2 Analyzer `trigger.pull`; update `docs/design/11` and `docs/design/18` §5

## 3. Simulator

- [ ] 3.1 Tests, then code: force curve for each planned shot with a smooth or a sudden pull, noise and zero drift

## 4. Station

- [ ] 4.1 Tests, then code: calibration commands, storage in the equipment profile, safety notice (FR-SEN-028)

## 5. UI

- [ ] 5.1 Unit tests, then code: calibration dialog and safety notice
- [ ] 5.2 Unit tests, then code: force lane and overlay of the pulls (FR-SEN-027)
- [ ] 5.3 Playwright with `sensors_ap10.json`: calibration, metrics, overlay
- [ ] 5.4 User documentation: safety, mounting, calibration, removal and check of the trigger weight

## 6. Hardware tests (need parts and an unloaded gun)

- [ ] 6.1 Select the parts with the owner (Q-SEN-5)
- [ ] 6.2 Bench test without a gun, with a ready USB interface for the load cell if the owner wants no own circuit yet: noise, linearity with five masses, drift in 60 min, force at five places of the shoe
- [ ] 6.3 Dry fire: 60 shots, position of the cable, feeling of the trigger, time of the force drop against the sound
- [ ] 6.4 Live fire: only when the owner accepts it after 6.3
