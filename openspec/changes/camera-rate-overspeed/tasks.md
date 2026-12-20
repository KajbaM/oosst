# Tasks

## 1. Warning

- [x] 1.1 Write the tests first: the core check of 120 of 60 fps, the limits at 95 % and 90 %, the banner text and the readiness line. Verify: `fr_cap_012_warns_above_the_mirrored_threshold`, `fr_cap_012 warns when the camera delivers more frames than the mode requests` and the readiness test fail before the change and pass after it.
- [x] 1.2 Add `high` to the core rate check, `rate.high` to the camera performance and `rate_high` to the readiness item. Show the banner, the readiness line and the Camera page note. Verify: `cargo xtask ci` and `cargo xtask web` pass.
- [x] 1.3 Name `rate.high` and `rate_high` in docs/17. Verify: `cargo xtask links` passes.

## 2. Close

- [ ] 2.1 Archive the change, then delete its archive folder.
