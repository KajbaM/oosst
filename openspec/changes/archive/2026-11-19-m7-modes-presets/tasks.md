# Tasks

Each numbered group is one pull request of at most about 800 changed lines. Write each test first and make sure that it fails before the implementation. Groups 1 to 4 are in order. Groups 5 to 8 need only group 1 for their test presets. Group 9 comes after groups 1 to 8.

## 1. Custom preset store (FR-MOD-005, FR-MOD-002)

- [x] 1.1 Add station tests `fr_mod_005_custom_preset_round_trip`, `fr_mod_005_invalid_preset_is_refused_with_the_core_problem`, `fr_mod_005_built_in_preset_is_read_only`, `fr_mod_005_import_refuses_an_unknown_field` and `fr_mod_005_mode_preset_migration`. Verify: they fail first.
- [x] 1.2 Add the `mode_preset` migration, the history writer calls, and `POST`, `PATCH`, `DELETE` `/api/v1/presets`, `GET /api/v1/presets/{id}/export` and `POST /api/v1/presets/import`. Let `session.new` take a custom preset id. Validate each write with the core parser and validator. Verify: tests 1.1 pass. Update docs/16 §4 and docs/17 §4.3.
- [x] 1.3 Add the station test `fr_mod_002_every_bundled_preset_starts_a_session` (requirement done; the test is missing). Verify: it passes without code changes.
- [x] 1.4 Close Q-MOD-10 after the project owner decides. With a yes, add `additionalProperties: false` to `oosst-spec/schemas/preset.v1.schema.json`. Verify: `fr_mod_002_every_bundled_preset_loads_and_validates` passes and docs/21 shows the decision.

## 2. Timeline preview in the core (FR-MOD-005)

- [x] 2.1 Add core tests `fr_mod_005_timeline_total_of_fixed_durations`, `fr_mod_005_timeline_random_durations_have_min_and_max` and `fr_mod_005_timeline_signal_times_match_the_engine_cues`. Verify: they fail first.
- [x] 2.2 Add the pure timeline function from the schedule builder. Export it and the preset validator from `oosst-wasm`. Verify: tests 2.1 pass and a WASM test calls both exports. Update docs/12 §6.

## 3. Presets and Targets pages (FR-SET-007, FR-MOD-005)

- [x] 3.1 Add Playwright tests `FR-SET-007 presets page lists built-in and custom presets`, `FR-SET-007 targets page lists built-in targets read-only` and `FR-MOD-005 copy, export and import a preset`. Verify: they fail first.
- [x] 3.2 Add Settings → Presets (list, copy, delete, import, export) and Settings → Targets (built-in list with a preview, no editor control). Verify: tests 3.1 pass, and the existing profiles tests pass. Update docs/13 §7.4.

## 4. Preset editor (FR-MOD-005)

- [x] 4.1 Add vitest tests for the editor form model, and the Playwright test `FR-MOD-005 editor shows validation problems and the timeline preview`. Verify: they fail first.
- [x] 4.2 Add the editor form for phases, windows and signals, a JSON tab, problems from the WASM validator at each field, and the timeline view. Verify: tests 4.1 pass and every editor control changes the saved JSON (A11).

## 5. Timer bar, elimination markers and conformity (FR-LIVE-005, FR-MOD-006, FR-MOD-007)

- [x] 5.1 Add tests: vitest `fr_live_005_countdown_shows_tenths_under_10_s`; station `fr_mod_006_snapshot_keeps_elimination_points` and `fr_mod_007_history_summary_keeps_the_conformity_reasons`; Playwright `FR-LIVE-005 timer bar shows tenths, remaining shots and the window state`, `FR-MOD-006 final shows elimination markers` and `FR-MOD-007 summary and History show the conformity reasons`. Verify: they fail first.
- [x] 5.2 Add the elimination points to the session snapshot. Keep the conformity reasons in the stored summary. Verify: the station tests of 5.1 pass.
- [x] 5.3 Add the timer bar (phase, countdown, remaining shots, window state, also in distance mode), the elimination markers and the conformity reasons with i18n labels. Verify: the vitest and Playwright tests of 5.1 pass. Update docs/13 §5.1.

## 6. Cue scheduler, beeps and light frame (FR-MOD-004)

- [x] 6.1 Add the proposed ADR for browser signal output to docs/15. Add the settings key `display.signals` to the core schema and to appendix A. Add Q-MOD-13 (`triple` beep) to docs/21. Verify: doc review and `nfr_main_003_defaults_defined_once` passes.
- [x] 6.2 Add vitest tests `fr_mod_004_cue_time_uses_the_clock_offset`, `fr_mod_004_cue_is_rescheduled_when_the_offset_changes` and `fr_mod_004_beep_patterns`, and the Playwright test `FR-MOD-004 two clients schedule one cue within 20 ms`. Verify: they fail first.
- [x] 6.3 Add the client cue scheduler, the Web Audio beeps, the light frame, the "Turn on sound" button and a counter of cues not played. Verify: tests 6.2 pass. Update docs/12 §3.3 and docs/17 §3.9 (`signal_type`, the lead of cues that are due at once).

## 7. Voice cues and the per-client choice (FR-MOD-004)

- [x] 7.1 Add vitest `fr_mod_004_voice_text_comes_from_the_catalogue` and `fr_mod_004_voice_without_speech_synthesis_is_counted`, and Playwright `FR-MOD-004 visual and mute choices change only this client`. Verify: they fail first.
- [x] 7.2 Add voice cues with speech synthesis and the clip texts in the i18n catalogue. Add the play, visual and mute choice as the view setting `live.signals`. Verify: tests 7.1 pass. Update docs/13 §1.1.

## 8. Target-swap break (FR-MOD-008)

- [x] 8.1 Add station tests `fr_mod_008_swap_loads_the_profile_of_the_new_target`, `fr_mod_008_scale_relock_in_the_swap_break_stores_a_version` and `fr_mod_008_skip_without_a_scale_warns_and_counts`, and the Playwright test `FR-MOD-008 swap dialog confirms the new target`. Verify: they fail first.
- [x] 8.2 Switch the calibration profile at the swap. Allow the wizard single step `scale_lock` in a `target_swap` break. Verify: the station tests of 8.1 pass. Update docs/12 §3.4 and §3.5, and docs/17 §4.3 (wizard).
- [x] 8.3 Add the swap dialog with the re-lock step, Confirm and Skip. Verify: the Playwright test of 8.1 passes.

## 9. E2E-09 and the requirements that are done (FR-MOD-003, FR-MOD-009)

- [x] 9.1 Add the Playwright test `E2E-09 match preset phases, time limits, flag and zero policies, 25 m target swap`. Use short copies of `issf_10m_ap_qualification`, `issf_25m_pistol_precision_stage` and `issf_25m_pistol_full`, imported through the presets API. Verify: it passes against the simulator.
- [x] 9.2 Confirm the core tests of FR-MOD-003 (`fr_mod_003_*`) and FR-MOD-009 (`fr_mod_009_*`). These requirements are done and their tests carry the ids. Verify: `cargo test -p oosst-core -- fr_mod_003 fr_mod_009` passes.

## 10. Verification

- [x] 10.1 Run `cargo xtask ci`, `npm --prefix web test` and `npm --prefix web run e2e`. Verify: all pass.
- [x] 10.2 Run `openspec validate --all --strict`. Verify: it passes.
- [x] 10.3 Manual: on one laptop, run `issf_25m_pistol_rapid_stage` with sound on. Verify by ear and eye that the beeps, the voice cues and the light frames agree with the duel cycle.
  - Result (2026-11-19): the user reports a pass.
