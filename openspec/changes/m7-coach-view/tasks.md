# Tasks

Each numbered group is one pull request of at most about 800 changed lines. Write each test first and make sure that it fails before the implementation. Group 3 comes before groups 4, 5, 7, 9 and 10. Group 2 comes before group 5. Group 6 comes before groups 7 and 8.

## 1. Session metadata (FR-SES-008)

- [x] 1.1 Add the core test `fr_ses_008_metadata_limits`, the station tests `fr_ses_008_session_update_changes_the_snapshot_and_the_row` and `fr_ses_008_patch_stored_session_metadata`, and the Playwright test `FR-SES-008 metadata from the New session dialog appears in History`. Verify: they fail first.
- [x] 1.2 Add the core metadata validator, the `session.update` command and `PATCH /api/v1/sessions/{id}`. Verify: the core and station tests of 1.1 pass. Update docs/16 §4.3 and docs/17 §3.9 and §4.4.
- [x] 1.3 Add the notes, tags and conditions fields to the New session dialog, and show them in History. Verify: the Playwright test of 1.1 passes.

## 2. Annotation storage and commands (FR-COACH-005)

- [x] 2.1 Add station tests `fr_coach_005_annotation_migration`, `fr_coach_005_annotation_add_edit_delete_on_the_notes_channel`, `fr_coach_005_stored_session_annotations_rest` and `fr_coach_005_quick_tags_default_from_the_schema`. Verify: they fail first.
- [x] 2.2 Add the `annotation` migration, `annotation.add`, `annotation.edit`, `annotation.delete`, the `notes` channel, the `/annotations` REST routes and the settings key `coach.quick_tags`. Verify: tests 2.1 pass and `nfr_main_003_defaults_defined_once` passes. Update docs/16 §4.3, docs/17 §3.9 and §4.4, and appendix A.

## 3. Coach view and panel grid (FR-COACH-001)

- [x] 3.1 Add vitest tests `fr_coach_001_layout_presets` and `fr_coach_001_invalid_stored_layout_gives_the_preset`, and the Playwright test `FR-COACH-001 coach layout presets and per-client layout`. Verify: they fail first.
- [x] 3.2 Add the Coach view at `/coach`, the panel registry, the Tablet and Wide presets, show, hide and move, and the layout storage. Add the panels live target, composite, shot table, statistics and session controls from the existing components. Verify: tests 3.1 pass. Update docs/13 §1.1 and §5.2.

## 4. Camera preview and live graphs panels (FR-COACH-002, FR-COACH-004)

- [x] 4.1 Add the Playwright tests `FR-COACH-002 camera panel shows the overlay and stops the stream when hidden` and `FR-COACH-004 live graphs panel shows the ring reference lines`, and the vitest test `fr_coach_004_ring_reference_distances`. Verify: they fail first.
- [x] 4.2 Move the preview and its debug overlay into a shared component. Add the camera panel with fps and confidence, and the visibility rule. Add the live graphs panel with the 10-ring and 9-ring lines from the target definition. Verify: tests 4.1 pass, and `FR-DET-012` and `FR-MET-001` tests still pass.

## 5. Notes panel (FR-COACH-005)

- [x] 5.1 Add the Playwright test `FR-COACH-005 quick tag on a shot and a note at the current time`. Verify: it fails first.
- [x] 5.2 Add the notes panel with quick tags, free text, edit and delete. Show the notes of a shot in the shot table tooltip. Verify: test 5.1 passes.

## 6. Sound event record and manual reject (FR-SHOT-010, FR-SHOT-011)

- [x] 6.1 Add station tests `fr_shot_010_sound_message_has_the_envelope_and_features`, `fr_shot_010_stored_sound_event_keeps_the_envelope`, `fr_shot_011_delete_sets_manual_reject_and_restore_clears_it` and `e2e_14_simulator_neighbour_and_handling_are_rejected_with_reasons`. Verify: they fail first. Check that the simulator events reach the core gates (Q-SIM-4).
- [x] 6.2 Add the envelope slice and the gate input to each decision. Store the envelope in `features_json`. Set `manual_reject` on delete and clear it on restore. Verify: tests 6.1 pass and E2E-04 still passes. Update docs/09 §5.3 and docs/17 §3.9.

## 7. Sound event log panel and E2E-14 (FR-COACH-006)

- [x] 7.1 Add the Playwright tests `FR-COACH-006 log panel promotes a rejected event and rejects an accepted shot` and `E2E-14 neighbour shots and handling noise are rejected with reasons shown`. Verify: they fail first.
- [x] 7.2 Add the sound event log panel with decision, reason, level, similarity, mini waveform, Promote and Reject. Verify: tests 7.1 pass.

## 8. What-if and the ultra-sensitive test (FR-SHOT-012, FR-PAR-009)

- [x] 8.1 Add the core tests `fr_shot_012_what_if_replays_in_order_with_a_fresh_history` and `fr_shot_012_what_if_keeps_the_recorded_session_state`, the station test `fr_shot_012_what_if_does_not_change_the_settings`, and the Playwright test `FR-SHOT-012 what-if shows old and new decisions and applies the values`. Verify: they fail first.
- [x] 8.2 Add the core what-if function, `POST /api/v1/audio/what-if` and the what-if panel with Apply. State the limit of the re-evaluation in the panel. Verify: tests 8.1 pass. Update docs/09 §5.3 and docs/17 §4.1.
- [x] 8.3 Add the core test `fr_par_009_ultra_sensitive_bundle_accepts_quiet_clicks` from the existing corpus case (requirement done; the id is missing). Verify: it passes without code changes.

## 9. Shot detail drawer and kind change (FR-COACH-007, FR-SES-011)

- [x] 9.1 Add the station tests `fr_ses_011_set_kind_renumbers_and_audits` and `fr_ses_011_set_kind_of_a_stored_session`, and the Playwright tests `FR-COACH-007 shot drawer shows trace, lanes, metrics and notes` and `FR-SES-011 kind change from the drawer`. Verify: they fail first.
- [x] 9.2 Add `POST /api/v1/sessions/{id}/set-kind` through the history writer. Verify: the station tests of 9.1 pass. Update docs/17 §4.4.
- [x] 9.3 Add the shot drawer from the History replay components, with Replay, Delete or Restore, and the kind selector. Verify: the Playwright tests of 9.1 pass.

## 10. Calibration panel (FR-COACH-008)

- [x] 10.1 Add the station test `fr_coach_008_mpi_zero_command_stores_an_mpi_version` and the Playwright test `FR-COACH-008 calibration panel nudge, last-shot correction and MPI zero`. Verify: they fail first.
- [x] 10.2 Add `calib.mpi_zero` in the session actor with the wizard core function. Add the calibration panel from `NudgePad` and `ShotCorrection` with the scope selector. Verify: tests 10.1 pass and E2E-06 still passes. Update docs/17 §3.9.

## 11. Fingerprint per equipment profile (FR-SHOT-005)

- [x] 11.1 Add the station tests `fr_shot_005_fingerprint_is_stored_in_the_current_equipment_profile` and `fr_shot_005_other_profile_has_no_fingerprint`. Verify: they fail first.
- [x] 11.2 Store and read fingerprints in the current equipment profile. Verify: tests 11.1 pass and the existing `fr_shot_005_*` tests pass. Update docs/09 §5.1, docs/17 §4.3 and docs/21 Q-DATA-8.

## 12. Responsive layouts (FR-UI-007)

- [x] 12.1 Add the Playwright tests `FR-UI-007 tablet coach layout without horizontal scroll and with 44 px targets`, `FR-UI-007 pinch zoom on the live target` and `FR-UI-007 phone viewer layout`, at 1024×768, 1180×820 and 390×844 with touch on, and `FR-UI-007 laptop live view fits 1366×768`. Verify: they fail first.
- [x] 12.2 Add the hit-size token, the pinch zoom and double-tap reset, and the tablet and phone layouts. Verify: tests 12.1 pass. Update docs/13 §11.

## 13. Verification

- [x] 13.1 Run `cargo xtask ci`, `npm --prefix web test` and `npm --prefix web run e2e`. Verify: all pass, including E2E-02, E2E-04, E2E-06 and E2E-14.
- [x] 13.2 Run `openspec validate --all --strict`. Verify: it passes.
- [x] 13.3 Manual: pair a real Android tablet over the LAN as `coach`, and open the Coach view. Verify the touch zoom and the 44 px targets by hand.
  - Result (2026-11-19): the user reports a pass. Device: an Android phone (not a tablet), Chrome browser, Wi-Fi.
