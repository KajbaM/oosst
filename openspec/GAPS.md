# Known gaps and flaky tests

This file lists the known gaps and the flaky tests. The first status check against the code was on 2026-11-09; later items have their own dates. When an open OpenSpec change covers a gap, the item names the change. Evidence from before the migration stays in `docs/archive/traceability.md`.

## Gaps covered by changes

These changes are archived (2026-11-18 and 2026-11-19, `openspec/changes/archive/`).

| Change | Requirement ids |
| --- | --- |
| `vision-station-wiring` | FR-CAP-003, FR-CAP-004, FR-DET-009, FR-DET-010, FR-DET-012, FR-TRK-001, FR-SET-004 |
| `calibration-versions` | FR-CAL-001, FR-CAL-011, FR-CAL-012, FR-CAL-014, FR-CAL-015, FR-DATA-001, FR-DATA-007 |
| `calibration-wizard` | FR-CAL-002, FR-CAL-004, FR-CAL-005, FR-CAL-006, FR-CAL-007, FR-CAL-010, FR-SIM-001 |
| `profiles-and-session-setup` | FR-PRO-001, FR-PRO-002, FR-CAP-007, FR-SES-001, FR-SCO-006, FR-SHOT-004 |
| `runtime-and-storage-gaps` | FR-NET-002, FR-NET-005, FR-DATA-003, FR-SHOT-008, FR-SES-005, FR-EXT-002, NFR-MAIN-003, NFR-INST-002 |
| `live-ui-polish` | FR-LIVE-001, FR-LIVE-002, FR-PAR-002, FR-PAR-003, FR-SHOT-013, FR-SES-004, FR-MET-004, FR-SIM-003, FR-UI-003, FR-UI-005, FR-REP-001, FR-SET-001 |

## Gaps that need hardware

Do these items on real devices or on the reference laptop. The simulator cannot close them.

- FR-CAP-001, FR-CAP-005: Windows enumeration and KS controls (change `windows-support`, tasks 2.1 and 2.3).
- FR-CAP-002: MJPEG bandwidth estimate and the ENOSPC path on a real camera.
- FR-CAP-008, NFR-REL-003: unplug tests with the WN camera and microphone (Q-CAP-3, Q-CAP-4).
- FR-CAP-009: detect a stream that PipeWire moves to another source.
- FR-CAP-010: 5 ms audio clock residual on hardware.
- FR-DET-001, FR-DET-005: validation on real frames and MJPEG, and on a recorded real-camera dataset.
- FR-SHOT-006: NFR-LAT-004 latency measurement.
- NFR-ACC-001: golden datasets from real devices.
- NFR-PERF-001: 250 fps for 10 minutes on the reference laptop.
- NFR-PERF-002: vision time per frame. Not met (marginal) on the development machine. On 2026-11-27 (`taskset -c 2 cargo xtask bench`, f = 0.574): `luma_mjpeg` p50 488 µs against 459 µs and `track_detection` p50 296 µs against 287 µs; the other stages and `end_to_end_track` pass. Run times vary by about 5 % between runs on this hybrid CPU. Measure on the reference laptop.
- NFR-PERF-005: render time on the reference laptop and a 2019 tablet.
- NFR-REL-001: power-cut test.
- NFR-LAT-002: a coach device over Wi-Fi (120 ms); the e2e check measures the local browser on loopback, at the arrival of each sample.
- NFR-PERF-003: CPU on the reference laptop, and with the two connected clients (the nightly test measures `replay`, which serves no HTTP; 21 % on the development machine).

## Gaps found during implementation

These items have no change yet.

- A9, FR-DATA-003: `aim.v1` storage writes only valid trace points. Store one record per processed frame, with the reject flags (docs/16 §5). Raw pixels of the stored samples are kept since `calibration-versions` group 4.
- FR-REP-002: in History, a selected shot can show the replay slider at the start with the shot not visible. The owner saw it with the "series" shot scope on 2026-11-16, with auto-replay off. The cause is not known; the owner investigates. Related: a promoted shot of a session before `fix-trace-rearm-and-history-scroll` loads the previous shot's trace, which ends before the shot time.
- FR-EXT-002, docs/18 §2: the `SourceAdapter` trait has discover, status, controls and stream descriptors only. Capture open, start and stop stay in the camera pipeline and `AudioService`. Move them behind the trait with a non-blocking stream sink, so adapters are the only way data enters the station.
- FR-SET-001, A10: the settings coverage test (`web/src/settingsCoverage.test.ts`) exempts these keys with the kind `gap`, because no part of the product uses a changed value yet: `calibration.hole_detection.*` (M10), `calibration.reference_px`, `calibration.scale_ema_alpha`, `d4.enabled` (FR-DET-004), `lens.k1` and `lens.focal_px` (FR-CAL-008) and `network.https` (FR-NET-007). Each one waits for an owner decision or a later feature (updated 2026-11-27).
- A3: the Camera page keeps the device, the mode and the driver controls in the camera store of the equipment profile, not in the `camera.*` schema keys. The coverage test exempts these keys with the kind `flow`.
- Tooling, 2026-12-01: `eslint-plugin-react-hooks` 7 adds the React Compiler rules to its recommended set. They report 104 findings in `web/` (`set-state-in-effect` 56, `refs` 29, `use-memo` 11, `purity` 5, `preserve-manual-memoization` 3). `web/eslint.config.js` keeps only `rules-of-hooks` and `exhaustive-deps`, as plugin 5 did. Enable the new rules in a change that refactors the components.

## Metrics: design document and code differ

Found on 2026-12-03 when the user metrics reference (`docs/user/use/metrics-reference.md`) was written from the code. The code was not changed. Each item needs a decision: change the code or change `docs/design/11`.

- L250: §2 and `docs/design/01` give a fixed window of the last 250 ms. The `Speed` analyzer uses the S2 window setting. The two agree only at the default.
- Gaps: §1 says that a sample before a gap counts up to `trace.interp_max_ms`. `metrics::window::max_gap` uses 2.5 × the median sample period, so the metrics do not use `trace.interp_max_ms` (A10).
- Recoil flag: §2.5 says that live-fire follow-through values get a `recoil` flag and are not averaged. The code has only `low_coverage`, so the values are averaged.
- Default columns: §2 gives T, 10.0, 10a0, S1, S2 and DA. The registry (`metrics/registry.rs`) marks T, 10.0, 10a0, S1 and AAPd. The shot table uses `CLASSIC_COLUMNS` (as §2); History **Visible shot metrics** uses the registry. Two defaults exist (A3).
- Keys: the §2 and §3 tables use old keys (`T_ms`, `ft_disp`, `shift_best_score`). The registry keys are `aiming_time_s`, `followthrough_mm`, `shift_best_tenths`.
- S1: `docs/design/01` says that S1 uses the control time. §2 and the code use a fixed 1000 ms.
- DA: the label "Distance to center" and its help text do not change with the DA centre setting (AAP to shot, MPI to shot).
- UI names: three values have two names each: "Elliptical factor (traces)" and "Elliptical factor (trace)", "Stability of aiming" and "Aim stability", "Accuracy of aiming" and "Aim accuracy". The Live S2 tooltip always says "last 250 ms".
- §3.2 lists `score_hold`, `score_aim` and `score_trigger` (FR-PAR-020). They are in `could-requirements-backlog` and not implemented; the user reference leaves them out.

## Gaps moved to later milestones

- FR-PAR-001: session timeline transport for persisted replay (M8, FR-REP-003).
- FR-REP-001: compare tools (M8, FR-HIST-005).
- FR-MET-001: metric options (M8).

## Gaps closed in M8 and later

- NFR-DATA-002: `.oosst` file version checks (moved to M8). `m8-oosst-archive` (archived 2026-11-21) refuses a newer file (`crates/oosst-station/tests/session_archive.rs`). No test imports an older file (see batch 10 below).
- FR-UI-003: Ctrl+P for the PDF report (moved to M8). Done in `m8-pdf-report` (archived 2026-11-21); `web/e2e/sessionExport.spec.ts` presses Ctrl+P.
- FR-SCO-010: "full display and scope modes" was not precise enough to test (section Unclear). Closed 2026-11-27: `docs/21` Q-SCO-5 defines the display modes, and the FR-SCO-010 scenarios test them.

## Gaps closed in M7

The archived M7 changes close these items (2026-11-19).

- FR-UI-001, FR-UI-004: role badge and pairing toasts (`2026-11-18-m7-network-pairing`).
- FR-COACH-003: the composite is a panel of the coach grid (`2026-11-19-m7-coach-view`).
- FR-MOD-001: mode UI through FR-LIVE-005 (`2026-11-19-m7-modes-presets`).

## Gaps closed before migration

The code closes these items. Their traceability rows are out of date.

- FR-DET-001: the station uses D1 (`camera/platform.rs`).
- FR-DET-007, FR-DET-008: the station runs the core tracker and gates.
- FR-TRK-002: episodes are stored in the `episode` table.
- FR-CAP-003 (core part): frames pass through the core timestamp repair.

## Live trace metrics

- The live trace metrics in the web client (`oosst_core::live` through WASM) use the control time of `analysis.preferences` and the schema defaults of the other `metrics.*` values. Shot rows, History and recompute use the session settings (`m8-metric-params`). A later change must give the client the session metric settings.

## Flaky tests

- `fr_pro_002_selecting_equipment_applies_its_settings` (`crates/oosst-station/tests/equipment_api.rs`) failed once in `cargo xtask ci` on 2026-12-01: the request got "Connection reset by peer (os error 104)" at `tests/common/mod.rs:141`. It passed 3 of 3 alone. Cause not known.
- `FR-LIVE-001 FR-PAR-003 zoom modes, auto zoom and double-click on a ring` (`web/e2e/ui.spec.ts:328`) failed in a full e2e run on 2026-11-20 (zoom mode `manual` after the double-click outside the rings) and passed 2 of 2 alone, and also when it ran with one other test. It failed again on 2026-11-24. Cause: the double-click came while the smooth zoom from the auto value still ran, so the corner of the canvas was on ring 1. The test now waits for `data-zoom-shown` 1 first.
- E2E-14 (`web/e2e/soundLog.spec.ts:122`, neighbour shots and handling noise) failed once in a full e2e run on 2026-11-20 (4 shots where 5 were expected) and passed 2 of 2 runs alone. Watch it. It failed in CI on 2026-12-01 (run 46638244459) at line 198: after the page reload, the waveform of a rejected event did not show in 5 s. It passed 4 of 4 runs alone on Linux, also under CPU load. After a reload the envelopes come from `GET /api/v1/sessions/{id}/sound-events`, read once per connection (`web/src/soundLog.ts`).
- FR-CAL-011 History correction (`web/e2e/live.spec.ts:1387`) clicked below the viewport after the History target moved down; the test now scrolls the canvas into view first (2026-11-20).
- `fr_coach_008_mpi_zero_command_stores_an_mpi_version` (`crates/oosst-station/tests/mpi_zero.rs:144`) failed once in `cargo xtask ci` on 2026-11-20 (ΔZ (−1.67, −2.33) where (−2, −2) ± 0.1 was expected) and passed 3 of 3 runs alone. Watch it.
- `FR-CAP-005 opens dynamic camera settings` (`web/e2e/live.spec.ts:537`) failed once in a full e2e run on 2026-11-20 ("Scale not locked" where `px/mm` was expected) and passed alone and in the next full run. Watch it. It failed again in a full run on 2026-11-21 with the same text. A third failure on 2026-11-21. Cause: the test runs against the real camera of the machine, and Lock scale needs a recent frame; the station asks for a retry when the frame is old. The test now retries the clicks of Find target and Lock scale (up to 15 s each) and still requires a detection and `px/mm`. A second cause seen the same day: another station process held the camera ("Device or resource busy"); the camera branch of this test runs only on a machine with a camera, never in CI.
- E2E-07 (`web/e2e/settingsEffect.spec.ts`) failed twice in full e2e runs on 2026-11-24 (3 forms counted, and `storage.compress` not changed). Causes: the test counted the forms before all of them rendered, and other test files of the shared station read and wrote the settings at the same time. The test now waits for the forms and runs alone in the `settings-effect` project. The settings forms also lost the first of two quick changes (the draft came from the render closure); they now use a functional state update.
- E2E-16 (`web/e2e/ui.spec.ts:657`, auto-replay after the configured pause) failed once in a full e2e run on 2026-11-11 and passed 10 of 10 alone. Watch it. It failed again in a full run on 2026-11-20 (`data-replay-us` not cleared after the new episode) and passed 3 of 3 alone. It failed again in CI on 2026-11-28 (`data-replay-us` 4350000). Cause: in the commit of the new episode, the play loop started once more while `playing` was still true, and one animation frame set the playhead to the new first time. `TargetView` now stops that loop with an `interrupted` flag until the next replay start.
- `FR-CAL-006 wizard tap test` (`web/e2e/wizard.spec.ts:303`) failed in CI on 2026-12-01 (run 46656731015): 6 taps from 0.5 ms to 13.6 ms, A/V offset 8.5 ms, MAD 4.5 ms, where 11 to 13 ms is expected. It passed 4 of 4 runs here, also under CPU load. Probable cause: the audio clock model uses callback arrival times, so a busy runner shifts some taps by one audio period. Watch it. It failed in a full e2e run in the Windows 10 VM on 2026-12-02 with a different symptom: tap 1 had "no image shake found", so the result had 5 taps where the test waits for 6. The calibration-wizard project then passed 27 of 27 runs alone (`--no-deps --repeat-each 3`).
- `FR-SIM-003 each simulator control posts its event` (`web/e2e/simulator.spec.ts:118`) failed in CI on 2026-12-01 (run 46664887050): `decisionAt` found no sound decision within 100 ms of the injected time in 10 s. Watch it. In the four CI runs of 2026-12-01 each Ubuntu e2e run had one different timing failure (E2E-14, FR-CAL-006, FR-SIM-003; FR-MOD-004 was a test bug), and one failure stops the dependent Playwright projects.
- `FR-UI-007 laptop live view fits 1366×768` (`web/e2e/responsive.spec.ts`) failed in CI on 2026-11-28: an earlier test left a history error on the shared station, and its storage banner pushed the shot log out of the viewport. The test now clears the history errors in the diagnostics it reads. Which earlier test causes the history error "Session not found" in CI is not known yet.
- Two full e2e runs on 2026-12-03 on an idle Linux host failed with test timeouts on the shared station. Run 1: FR-PRO-001 (`web/e2e/profiles.spec.ts:7`, "Show archived shooters" uncheck). Run 2: 9 tests, `live.spec.ts` FR-DATA-001 (line 55), FR-SES-001 (785, 820), FR-MET-005 (1068), FR-CAL-011 (1338, 1408), and FR-PRO-001, FR-SET-011 (`settingsFile.spec.ts:11`), FR-UI-001 FR-TRK-005 (`ui.spec.ts:119`). The 9 tests passed together in a separate run, and FR-PRO-001 passed 3 of 3 alone. A failure in the `shared-station` project stops the 33 tests of the projects that depend on it. Not investigated yet. Two more full runs later on 2026-12-03 (`replay-determinism`, task 3.4): FR-PRO-001 failed in both, and FR-UI-003 (`ui.spec.ts:265`) in the second. Both passed 3 of 3 alone. The 33 dependent tests then ran project by project with `--no-deps`: all passed except NFR-LAT-002 (`wizard.spec.ts:612`, p95 55.8 ms and 58.5 ms where 50 ms is the limit). That test is near its limit on this host when stations run at the same time: serial runs gave 1 failure in 8 (50.9 ms) with the binary before the change and 0 in 8 with the binary after it.
- `fr_data_009_replay_emits_the_shots_and_repeats_within_tolerance` (`crates/oosst-station/tests/replay.rs`) failed on Ubuntu in CI on 2026-12-02 (run 47001298267, `main`) and 2026-12-03 (run 47096785390, pull request 25): the second replay had 1 shot where the first had 2, because the first sound event got `not_aiming`. Cause, confirmed on 2026-12-03 under CPU load (`replay-determinism` task 1.1): the replay dropped frames (9 to 353 per replay) and audio samples between the pipeline stages, and timeouts ran on the wall clock. The change `replay-determinism` makes the replay lossless and runs its timeouts on the data clock. It passed locally. The pull request run on 2026-12-03 (run 47142500551, pull request 26) failed in the record step only: the simulated camera skipped frames (1342 of 1500, `complete: true`), the recording had gaps of 50 ms before the shots, and both replays gave the same `not_aiming` decisions with 0 lost data (`replay-determinism` task notes, with the options for the owner).
- `fr_cap_011_simulated_devices_give_ground_truth_shots_through_the_pipeline` (`crates/oosst-station/tests/simulator_pipeline.rs:150`) failed on Windows in CI on 2026-12-03 (run 47096785390): 3 shots for 4 planned, the third sound event got `not_aiming` ("Move aim outside the target and return before the next shot"). Same probable cause as `fr_data_009`, with the simulated camera in real time. The record step of `fr_data_009_*` (`record-raw --simulate`) has the same weakness: under a heavy load on 2026-12-03 (44 busy loops on 22 cores), it recorded 63 to 289 of about 1500 frames, or got `complete: false`, and the comparison with `truth.json` failed. The replay itself was the same under load (`replay-determinism` task 3.1). A second probable cause of the `not_aiming` rejection: the shot decider decided on camera samples that the input loop had not yet forwarded to the session actor, so the actor checked the re-arm without them. `replay-determinism` (design D3) makes the decider use only forwarded samples. A CI run must show whether `fr_cap_011` still fails.

## Gaps found by the scenario batches

- No requirement in `openspec/specs/` has the migration placeholder scenario since 2026-12-01 (`spec-scenarios-batch-11`); `LIMIT` in `xtask/src/placeholders.rs` is 0. Requirements with a scenario that the build does not meet yet (the scenarios have no status note since `spec-text-cleanup`, 2026-12-03):
  - NFR-I18N-004: no recorded voice clip sets; speech synthesis only.
  - NFR-INST-001: no Windows download (`windows-support`, `distribution-packaging` 3.1).
  - NFR-PORT-001: Windows 10 and 11 not done (`windows-support`, Q-PLAT-2).
  - NFR-MAIN-004: the Windows CI job has `continue-on-error`, so a Windows failure does not block a merge (`windows-support`, Q-PLAT-2; `ci-release-process` 4.1).
  - NFR-PORT-002: only Chromium runs in e2e; no Edge, Firefox or WebKit project (Edge with `ci-release-process` 4.1).
  - NFR-USA-001: a manual release check; the first-time setup time is not measured yet (batch 5).
- 2 **Must** requirements have no test by the rule of `cargo xtask traceability` (2026-12-01: NFR-INST-001, NFR-PORT-002). `cargo xtask traceability --list` lists them; some have a test that names another id only. Add the id to a test name, or write the test, and lower `LIMIT` in `xtask/src/traceability.rs`.
- Windows e2e, first run 2026-12-01 (run 46664887050; `cargo xtask ci` and `cargo xtask web` pass on Windows): 131 passed, 11 failed, 35 did not run. Failures: `EBUSY` on the unlink of the test library after the station of the test (replay, shotDrawer, simulator; Windows keeps the file open until the process ends); timeouts in `live.spec.ts` FR-SES-001 (two dialogs), FR-DATA-001 and `ui.spec.ts` FR-UI-003 (Alt+N); wrong values in FR-MET-005, FR-CAL-011 (two tests) and FR-LIVE-002 FR-DET-010. Not investigated yet (`windows-support`). The 11 failures did not occur in the local run in the Windows 10 VM on 2026-12-02 (`windows-support` task 1.2).
- Found in batch 6 (2026-11-24). AT-SHOT-06 fails. The new test `at_shot_06_tap_test_with_8_taps_gives_the_offset_within_half_a_millisecond` (`crates/oosst-core/src/wizard/tests_tap.rs`, ignored) uses 8 simulated taps (`testdata/scenarios/cal_taps_8.json`). It gives `av_offset_us` 12 634 µs, but AT-SHOT-06 asks for 12.0 ± 0.5 ms. The code follows the threshold method of docs/09 §6.2; the threshold crossing comes about 0.6 ms after the start of the image shake. A human must decide: change the method (for example, go back from the crossing to the start of the motion), change the limit, or change the simulated shake. Run the test with `cargo test -p oosst-core at_shot_06 -- --ignored`. The older test `fr_cal_006_tap_test_accepts_a_consistent_offset` checks ±1 ms over 6 taps.
- Found in batch 6: `crates/oosst-station/tests/simulator_pipeline.rs` accepted a score ±1 tenth from the expected score. Since 2026-11-24 it requires the exact score when no 0.1 boundary is within 0.05 mm of the true position (docs/19 §3.3). Other gaps: the audio settings page reads the level every 150 ms, but docs/09 §9 asks for 20 Hz; no test checks AT-SHOT-11; no test checks the `audio_snippet` attachment row; `testdata/audio` does not exist (`testdata/golden` has one synthetic dataset since 2026-12-01).
- Found in batch 7 (calibration, 2026-11-24). Not implemented: three parts of the docs/13 §7.5 wizard (FR-CAL-007: device and mode check, "Learn my shot", end summary with a version diff). Untested: the `manual` scale mode (FR-CAL-004; the code treats it as `locked`), versions from lens and reference-pixel changes, and an equipment change of a running station (FR-CAL-015). `crates/oosst-station/tests/calibration_wizard.rs` accepts the MPI zero within 0.1 mm; docs/10 §10 gives no tolerance (FR-CAL-010).
- Found in batch 8 (capture, 2026-11-24). Untested: the `pipeline_drops` and `driver_gaps` counters and the exposure read at most once per second (FR-CAP-003), the 1.5 ms MJPEG luma decode budget of docs/08 §2 (FR-CAP-004), the 180 ms control debounce and the amber mismatch mark (FR-CAP-006), the read-back mismatch report after a re-apply (FR-CAP-007), the 1 s retry interval of docs/14 §10 (FR-CAP-008), and the footer fps colours of docs/13 §2 (FR-CAP-012). The station stores a camera control by its numeric id only; docs/16 §4.7 asks for the snake_case V4L2 name plus the id (FR-CAP-007). The core clock test accepts a residual below 650 µs for an input jitter of ±1 ms (RMS 577 µs); docs/09 §2.1 gives ≤ 0.5 ms, and the hardware line above gives 5 ms (FR-CAP-010).
- Found in batch 9 (detection, 2026-11-24). Untested: the docs/08 §4.2 minimums of D2 (12 inliers, coverage 0.35 with a fixed radius and 0.6 with a free radius; FR-DET-002); a running pipeline that uses a changed parameter on the next frame, and `Tracker::set_config` that keeps the tracking state (FR-DET-013); the rejection rates by reason in `TrackingSettings.tsx` (FR-DET-014). Not implemented: the live per-method centre, radius and confidence on each method card and the radius stability graph of docs/13 §7.3 (FR-DET-014); `preview.max_fps` (FR-DET-013). docs/08 gives no accuracy limit for D3; its tests accept 1 px, or 1.5 px for a partial disk (FR-DET-003). docs/19 §2.3 asks for a test of each detector D1 to D4, but D4 is not built (FR-DET-004, owner decision).
- Found in batch 10 (2026-11-24). No test imports a `.oosst` file of an older version (NFR-DATA-002). The contrast test checks 6 text-token pairs only; no test checks the 3:1 contrast of UI components and graphics (WCAG 1.4.11) or the safe palette in the History overlay (NFR-USA-004). The settings are in `$XDG_CONFIG_HOME/oosst/`, not in the one data directory (NFR-INST-003; portable mode exists since `storage-locations`, 2026-11-27). No test checks that every route validates its input (NFR-SEC-003) or that every docs/17 §4 route exists, and `DELETE` for shooters and equipment is not implemented (FR-NET-008). Nothing starts a recompute after a scoring-mode change, and the startup recompute for another `computed_with` is not tested (FR-SCO-009). No gate makes a behaviour change also change the spec (NFR-MAIN-005). Closed later: a catalogue per language (NFR-I18N-003, `language-catalogues`, 2026-11-25) and the number and date formats (NFR-I18N-002 follows `docs/21` Q-I18N-2, 2026-12-01).
- Untested paths noticed in batch 4: inward gauging (`ring_threshold_um`), the `decimal_threshold` inner-ten rule, and Next phase and Sighters through the UI.

## Soak

- The soak drift check (p95 at the end ≤ 1.1 × p95 at the start) uses one diagnostics sample at each end. A sample without aim points in its window gives 0, and the check then passes without data. A 60 s release run also failed it once by noise (17.10 → 19.13 ms). The NFR-LAT-001 check uses the largest p95 of the samples every 30 s instead.
- `crates/oosst-station/tests/soak.rs` (ignored) runs the docs/19 §2.7 soak; `nightly.yml` runs it for 2 h (`OOSST_SOAK_SECONDS=7200`). The docs/20 M4 "30 min in CI" soak does not run on each pull request (it would add 30 minutes to every run); run it by hand with `OOSST_SOAK_SECONDS=1800 cargo test --release -p oosst-station --test soak -- --ignored` before a release candidate. A 40 s debug run on 2026-11-21: RSS 47.5 → 52.4 MB, p95 37.8 → 38.0 ms, 0 drops.
- The nightly 2 h soak failed on 2026-11-28 and 2026-12-01 (runs 46133204570, 46720934111): `rss 49248 → 169828 kB, p95 24.20 → 411.47 ms, drops 65`. Cause of the latency: after each shot, `patch_mpi_metrics` computed the centres of all shots once for each shot (O(n³) per shot) and ran every analyzer again; about 900 shots in 2 h. Fixed on 2026-12-02: `shot_centers` is linear (property test against the quadratic reference), the patch computes the centres once and runs only the centre analyzers (`center_metrics`), and the actor keeps only W[−C, 0] plus 0.5 s of samples per shot. The patch takes 8.8 ms at 900 shots (release, 30 Hz simulator). Not yet confirmed: the only local 2 h run had a Windows VM on the same host (p95 32.41 → 44.64 ms, before 24.20 → 411.47 ms). The next nightly run gives the result on an idle runner. Open:
  - Each `storage.stream_flush_ms` flush copies the full snapshot twice and the writer writes it again, also when nothing changed. The actor waits for the write: about 25 ms per second at 900 shots, and it grows with the session.
  - Resident memory: still open. The 2 h soak with the latency fix on 2026-12-02 gave `rss 49440 → 190888 kB, p95 32.41 → 44.64 ms (max 92.20), drops 527` (the host also ran a Windows VM, so the latency and the drops are not valid). Heap statistics (`mallinfo2`) of a 12 min soak: the live heap grows to about 30 MB in 300 s while the hub replay buffers fill, then stays flat. The free memory in the glibc arenas grows to about 24 MB, and large live blocks (≥ 128 KiB, mapped) grow from 11 to 20 MB. Tried and rejected: a fixed glibc mmap threshold of 128 KiB (`mallopt`). It stopped the arena growth in 10 min runs (98 → 76 MB), but the 2 h soak still grew by 141 MB, and the aim latency p95 was about 3 ms higher (the simulator allocates three 2.4 MB buffers for each frame, `vision::synth`). The 2 h soak with a log every 30 s on 2026-12-03 (no VM on the host) gave `rss 50608 → 237104 kB, p95 31.28 → 46.43 ms (max 68.16), drops 1208` at 466 shots:
    - The hub rings and client queues stay at about 10 MB from 600 s. The `state` ring holds 8 snapshots of about 1 MB each at the end, because a snapshot grows with the session.
    - The live heap (`mallinfo2`) grows from 44 to 65 MB.
    - The free memory in the glibc arenas grows from 31 to 145 MB. Fragmentation is the largest part of the growth.
  - Allocator runs of 1200 s on 2026-12-03 (two runs at the same time, `LD_PRELOAD`): jemalloc grew by 37.6 MB, glibc with `malloc_trim(0)` every 10 s grew by 52 MB. The 2 h glibc run had grown by 66 MB at 1200 s. Only jemalloc stays below the 50 MB limit, and it is not known if it stops growing.
  - Live heap growth, found on 2026-12-03: the actor kept, for each shot, the allocation of the whole aiming episode instead of W[−C, 0] plus 0.5 s. An in-place `collect` (`into_iter().filter().collect()`) keeps the capacity of its source, and `run_samples` copies the episode (up to 20 000 samples). The test `nfr_rel_002_fr_shot_006_kept_shot_points_cover_the_control_window_only` now checks the capacity (167 for 46 samples before the fix). With the fix, two 1200 s runs at the same time, at the lowest CPU priority next to the VM gates (so the drops and the latency are not valid): glibc grew by 32 MB (before: 66 MB at 1200 s), jemalloc by 66 MB (before: 37.6 MB; not explained, possibly the load).
  - Next: a 2 h glibc run and a 2 h jemalloc run on an idle host with the fix. A change of the global allocator needs an ADR in docs/15 and owner approval; jemalloc is not usable with MSVC, so Windows needs another choice (for example mimalloc). The 8 MB limit for each replay channel (`other_max_bytes`) and the 50 MB growth limit of docs/19 §2.7 may need an owner decision together.
  - Pipeline drops: 1208 in 2 h on an idle host, 225 at 1200 s. NFR-PERF-001 asks for 0. The cause is not known yet.
  - The kept samples follow the `metrics.control_time_ms` of the shot time. After a larger `control_time_ms` in a running session, the patch of earlier shots uses the shorter window; a recompute of the stored session gives the exact values.
