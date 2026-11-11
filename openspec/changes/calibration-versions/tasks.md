# Tasks

Each numbered group is one pull request of at most about 800 changed lines.

## 1. Data model (FR-DATA-001, FR-CAL-015)

- [x] 1.1 Add the calibration parameter type to the core with serde and JSON Schema. Verify: core round-trip test.
- [x] 1.2 Add the migration for `calibration_profile`, `calibration_version` and `calibration_event`, with version-zero rows. Verify: `fr_data_001_calibration_tables_migrate_from_previous_version` on the fixture.
- [x] 1.3 Add station functions to create a version and read the current version. Verify: `fr_cal_015_every_change_creates_an_immutable_version`.
- [x] 1.4 Add REST endpoints to list profiles and versions. Update `docs/17`. Verify: station API test.

## 2. Transform in the station (FR-CAL-001)

- [x] 2.1 Add station tests for AT-CAL-02 and AT-CAL-04 through the camera path with the simulator. Verify: they fail first.
- [x] 2.2 Replace `camera_to_aim` calls with `AimTransform` built from the current version. Verify: tests 2.1 and AT-CAL-01, 03 pass.
- [x] 2.3 Write a `calibration_event` row when the version changes during a session. Verify: `fr_cal_015_aim_samples_resolve_to_one_version`.
- [x] 2.4 Add the calibrated centre crosshair (reference pixel p0 adjusted for Z) to the preview debug vectors and the overlay (docs/08 §8.2). Verify: station test on the `preview.debug` message and the Playwright debug overlay test.
- [x] 2.5 Add manual orientation controls (rotate 0/90/180/270, mirror_h, mirror_v) and a roll angle in degrees to Settings, Calibration. Each change creates a calibration version. Show the camera preview and its debug overlay in the oriented, roll-corrected frame. Verify: station test that rotate 90 and roll 5 degrees give the AT-CAL aim values, and a Playwright test that the preview turns with the setting.
- [x] 2.6 At startup, import the camera calibrations of the station settings file (scale and zero per device and target) as `import` versions of the current equipment profile, before the station builds the transform from the current version. Remove the `expect(dead_code)` attributes of the group 1 writer methods. Verify: station test with a settings file that holds a camera calibration.

## 3. Versioned corrections (FR-CAL-011, FR-CAL-012)

- [x] 3.1 Make nudge, numeric zero and last-shot correction create versions with reasons `nudge`, `manual` and `last_shot`. Verify: `fr_cal_012_nudge_creates_a_version`.
- [x] 3.2 Add last-shot correction of ended sessions to History, with scope. Verify: `fr_cal_011_correct_an_ended_session` and a Playwright test.
- [x] 3.3 After a History correction or a recompute of a session that the session actor still holds (ended), make the actor drop or reload that session, so its next save cannot overwrite the stored changes and the Live view shows the corrected positions. Verify: station test that corrects an ended session in History, then discards and undoes the discard, and the corrected positions stay.

## 4. Recompute over the timeline (FR-CAL-014, FR-DATA-007)

- [x] 4.1 Add tests for AT-CAL-07 with a scale and a roll change, and for restore of a previous version. Verify: they fail first.
- [x] 4.2 Recompute samples and shots from raw pixels with the version in force at each time. Stamp results with the core version. Verify: tests 4.1 and `fr_data_007_recompute_follows_the_calibration_timeline`.
- [x] 4.3 Add a Recalibrate panel to History for ended and recovered sessions: restore an earlier version, or change orientation, roll or scale, with the scope from_shot, series or session, through POST /api/v1/sessions/{id}/recalibrate. For a version-1 session (no raw pixels) show a clear message that only a zero correction is possible. Verify: Playwright tests for a restore, a roll change and the version-1 message.

## 5. Verification

- [ ] 5.1 Run `cargo xtask ci`, `npm --prefix web test` and `npm --prefix web run e2e`. Verify: all pass.
- [ ] 5.2 Update `oosst-spec/docs/10` §8 and `docs/16` §4.1 if the design refined them. Run `openspec validate --all --strict`. Verify: it passes.
