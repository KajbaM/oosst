## Why

The core has the math for orientation, scale, roll, tap test and MPI zero. No user can run these steps. Without the wizard, a new user cannot calibrate the system. E2E-06 also needs the MPI zero step.

## What Changes

- Add the calibration wizard that chains the steps. Each step can also run alone (FR-CAL-007).
- Orientation step: move right, then up. The wizard proposes the mirror and rotate setting (FR-CAL-002).
- Scale-lock step: at least 100 detections over at least 1 s, the median, and an IQR stability report (FR-CAL-004).
- Roll step: horizontal sweep, PCA, and vertical verification (FR-CAL-005).
- Tap-test step: video onset per tap, median and MAD, acceptance rule (FR-CAL-006).
- MPI zero step: calibration shots, exclusion from results (FR-CAL-010).
- Simulator: allow rotate 90, 180 and 270, and draw ring numbers, so the wizard can be tested (FR-SIM-001).

Out of scope:
- The image-quality step (FR-CAL-003) is a Should requirement. It is not in `openspec/GAPS.md`. The wizard keeps a place for it.
- Hardware tests of the wizard (`openspec/GAPS.md`).

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `calibration`: FR-CAL-002, FR-CAL-004, FR-CAL-005, FR-CAL-006, FR-CAL-007, FR-CAL-010.
- `simulator`: FR-SIM-001.

## Impact

- Depends on `calibration-versions`: each step writes a calibration version.
- Depends on `vision-station-wiring`: the tap test needs per-frame samples with driver timestamps.
- `crates/oosst-station`: a calibration wizard module in the session actor or beside it, REST endpoints.
- `crates/oosst-core/src/simulator`: rotation, ring numbers, tap and sweep scenarios.
- `web/src`: wizard UI.
