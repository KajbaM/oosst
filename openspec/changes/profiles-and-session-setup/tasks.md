# Tasks

Each numbered group is one pull request of at most about 800 changed lines.

## 1. Shooter profiles (FR-PRO-001)

- [x] 1.1 Add the `shooter` table migration and tests on the previous-version fixture. Verify: `fr_pro_001_shooter_table_migrates`.
- [x] 1.2 Add REST endpoints to list, create, edit and archive shooters. Verify: station API tests.
- [x] 1.3 Add the shooter page in the UI. Verify: Playwright test creates, edits and archives a shooter.

## 2. Equipment profiles (FR-PRO-002, FR-CAP-007)

- [ ] 2.1 Store camera identity, mode, control values, detection, audio and projectile override in `equipment_profile`. Verify: `fr_pro_002_equipment_profile_round_trip`.
- [ ] 2.2 Move camera control values from the per-device store to the equipment profile. Keep the per-device values as the default profile. Verify: `fr_cap_007_control_values_are_scoped_to_equipment` with the simulated camera.
- [ ] 2.3 Apply the profile settings when a session opens, before the first frame. Verify: `fr_pro_002_selecting_equipment_applies_its_settings`.
- [ ] 2.4 Add the equipment page in the UI. Verify: Playwright test.

## 3. New session and scoring (FR-SES-001, FR-SCO-006, FR-SHOT-004)

- [ ] 3.1 Add shooter, equipment, discipline and fire mode to `session.new` and the session row. Verify: `fr_ses_001_new_session_takes_all_overrides`.
- [ ] 3.2 Pass the discipline to `effective_projectile_mm`, with the override order. Verify: `fr_sco_006_discipline_projectile_is_used` and `fr_sco_006_override_order`.
- [ ] 3.3 Use the session fire mode for gate switches and fingerprints. Verify: `fr_shot_004_fire_mode_comes_from_the_session`.
- [ ] 3.4 Add the selectors to the New session dialog. Verify: Playwright test and E2E-01 still passes.

## 4. Verification

- [ ] 4.1 Run `cargo xtask ci`, `npm --prefix web test` and `npm --prefix web run e2e`. Verify: all pass.
- [ ] 4.2 Run `openspec validate --all --strict`. Verify: it passes.
