# Known gaps and flaky tests

This file lists the open gaps and the flaky tests. Remove an item when a change closes it or a fix removes its cause; git history keeps the evidence of the change or the commit. When an open OpenSpec change covers a gap, the item names the change. Evidence from before the migration is in `git show a411423:docs/archive/traceability.md`.

Cleanup on 2026-12-10: the closed items, the fixed flaky tests and the older soak measurements were removed. Their text is in the git history of this file, at commit `034b856`.

## Gaps that need hardware

Do these items on real devices or on the reference laptop. The simulator and the VMs cannot close them.

- FR-CAP-001, FR-CAP-005, FR-CAP-009, NFR-PORT-001: on Windows, the USB camera `32e6:9221` and its microphone work in the Windows 10 and Windows 11 VMs (enumeration, KS controls, capture, the camera microphone match, loss and reopen after an unplug; archived change `windows-support`, 2026-12-10). Open: a run on real Windows hardware (M6) and the time stamp accuracy (A-CAP-1).
- FR-CAP-002: MJPEG bandwidth estimate and the ENOSPC path on a real camera. On 2026-12-25, the camera `32e6:9221` on USB 2.0 started YUYV 640×480 at 100 fps without ENOSPC and delivered 29.6 fps (now `low-rate-usb`). MJPEG 640×480 delivered 100 fps with 0.02 bytes per pixel, but the room was dark, so this value does not replace the estimate of 0.5.
- FR-CAP-008, NFR-REL-003: the WN camera and its microphone (`32e6:9221`) return on a Raspberry Pi 4 without a sound server after 0.3 s, 1 s, 3 s and 8 s without the USB device (2026-12-24, change `usb-device-return`; the test removed the device with `authorized`, not with the hand). Camera back after 0.9 to 1.4 s, microphone after 0.2 to 0.9 s. Open: a Linux computer with a sound server (Q-CAP-3, Q-CAP-4).
- NFR-REL-003: on 2026-12-22 the USB controller of the Raspberry Pi 4 stopped after the camera was unplugged. The firmware did not answer, and the kernel logged "HC died". Then no USB device works until a restart of the Raspberry Pi. OOSST shows the camera as disconnected and cannot correct this.
- FR-CAP-010: 5 ms audio clock residual on hardware.
- FR-DET-001, FR-DET-005: validation on real frames and MJPEG, and on a recorded real-camera dataset.
- FR-SHOT-006: NFR-LAT-004 latency measurement.
- FR-SHOT-004: `testdata/audio` with recorded sounds does not exist (docs/19 §2.4). The tests use synthetic sounds (`crates/oosst-core/src/audio/corpus_tests.rs`).
- NFR-ACC-001: golden datasets from real devices.
- NFR-PERF-001: 250 fps for 10 minutes on the reference laptop.
- NFR-PERF-003: CPU on the reference laptop, and with two connected clients. The CPU test measures `replay`, which serves no HTTP.
- NFR-PERF-005: render time on the reference laptop and a 2019 tablet.
- NFR-REL-001: a real power cut with a microSD card or a USB disk. In a VM, `tools/vm/power-cut.mjs` passed 15 of 15 power cuts on 2026-12-24: no published shot and no settings change lost, at most 0.66 s of trace lost (limit 1 s). The control file without a sync was lost in 8 of 15 cuts. The VM does not test a disk that reports a sync too early.
- NFR-REL-019: a laptop with a sleep time of a few minutes stays awake during a session on Windows, GNOME and KDE. The tests check the request, not the reaction of the desktop.
- NFR-REL-020: the user closes the lid of a real laptop with a real camera during a session and opens it again, on Linux and on Windows. On 2026-12-26, debug builds with a simulator session passed a real suspend to RAM in the Ubuntu 22.04 VM and a real hibernate in the Windows 11 VM: the session was paused, and its active time did not include the sleep. On Windows, the session clock went from 5 s to 3657 s during the sleep, and the active time was 7.8 s.
- NFR-LAT-002: a coach device over Wi-Fi (120 ms). The e2e check measures the local browser on loopback, at the arrival of each sample.

## Tests of the project owner

The code and the automatic tests of these items are complete, and their changes are archived. Only a test with real devices is open. This list replaces the open task in each change (2026-12-30). The project owner reports the result of a row. Then remove the row, or start a change for the defect. An item is not tested before that report.

### At home: camera and target, dry fire

| Test | Passes when | Requirements |
|---|---|---|
| Aim with 1920×1080 at 120 fps for some minutes, and fire dry shots. | The trace has no breaks, and no shot has the mark for an approximate position. | FR-TRK-007, FR-SHOT-006 |
| In dim light, lift the gun from a bright place to the target, some times. | The trace starts at once, also when the edge of the disc is soft. | FR-DET-015, FR-DET-019, FR-DET-020, FR-DET-021 |
| Lift the gun past a dark round object or a second target. Then aim at the target. | The trace is on the target in less than 1 s. | FR-TRK-008, FR-DET-018 |
| In Settings → Detection, set limits for the disc radius, with other dark objects in the room. | The station ignores an object outside the limits. | FR-DET-017 |
| In dim light, set the noise filter to `auto`, `off` and `strong`. | `auto` is as good as the better one of the two others. | FR-DET-016 |
| Click **Record camera images** in Diagnostics and download the file. | The file downloads. If the detection failed, send the file. | FR-DATA-011 |
| Use a camera that gives damaged frames. | The banner tells the reason. | FR-CAP-013 |
| In the wizard, do the Roll step with the gun in the hand. | The step gives a result, and a manual roll angle applies. | FR-CAL-005, FR-CAL-015 |
| Use the default detection settings with the own camera and target. | The station finds the target and keeps it, without a change of a setting. | FR-DET-001, FR-DET-002, FR-DET-005 |
| On a slow computer, use a camera with more than one frame rate, for example 60 and 30 fps, at its highest rate. | When the computer is too slow, the banner names a slower mode of the same size, and the warning ends in this mode. | FR-CAP-016 |
| On an Android tablet and on an iPad, pull the page down during a session. | The page does not load again. | FR-UI-007 |

### At the range: real shots

| Test | Passes when | Requirements |
|---|---|---|
| Do the wizard with the gun, and accept the step of the trigger. | The step accepts the sound of a real shot. | FR-CAL-017 |
| Fire a rapid-fire series. | Each shot counts and has its own trace. | FR-TRK-006 |
| Fire a .22 pistol with `trace.recoil_correction` off and then on. Compare the shots with the holes in the target. | The report tells which setting is nearer to the holes (Q-SHOT-15). | FR-SHOT-016, FR-SHOT-008 |
| Turn on the hole detection and fire live shots. | Record the contrast of the holes, the frames after the recoil and the confidence. They decide the limit. | FR-CAL-013 |

### With Raspberry Pi stations

| Test | Passes when | Requirements |
|---|---|---|
| Run a Raspberry Pi 4 at 640×480 and 100 fps without a target in the image, in a lit room with dark objects. In a dark room, it passed on 2026-12-31: 0 dropped frames in 5 minutes with a real camera. | 0 dropped frames. | FR-DET-015, FR-DET-018 |
| Run a range hub with 3 Raspberry Pi stations with cameras. On 2026-12-24, 1 hub, 2 simulated lanes and 1 simulated lane on a Raspberry Pi 4 passed: the spread of the start was 22 ms (limit 100 ms), and a lost lane came back by itself. | Each lane shows live values, a range command starts all lanes, and the hub collects each session. | FR-HUB-001 to FR-HUB-007 |

## Gaps found during implementation

These items have no change yet.

- FR-SET-001, A10: the settings coverage test (`web/src/settingsCoverage.test.ts`) exempts these keys with the kind `gap`, because no part of the product uses a changed value yet: `calibration.reference_px` and `calibration.scale_ema_alpha`. Each one waits for an owner decision or a later feature (checked 2026-12-10).
- A3: the Camera page keeps the device, the mode and the driver controls in the camera store of the equipment profile, not in the `camera.*` schema keys. The coverage test exempts these keys with the kind `flow`.
- FR-DATA-004: the CSV export does not change a text that starts with `=`, `+`, `-` or `@`, so a spreadsheet can read such a shooter name as a formula. A change of the text would not follow RFC 4180. The project owner decides.

## Requirements that the build does not meet or test yet

Found by the scenario batches (2026-11-24 to 2026-12-01) and updated since. Each **Must** requirement has a test by the rule of `cargo xtask traceability` (`LIMIT` 0 since 2026-12-08). `cargo xtask traceability --list` lists the requirements without a test.

- NFR-I18N-004: no recorded voice clip sets; speech synthesis only.
- NFR-INST-001: the Windows zip and the per-user msi have the camera and the microphone. The msi install test passed in the Windows 10 and Windows 11 VMs. The release run 51106334126 (2026-12-22) passed `msi-test.ps1` on a CI runner.
- NFR-PORT-002: CI runs the full Playwright suite on Chromium (Ubuntu) and Edge (Windows), and the `@viewing` tests on Firefox and WebKit (Ubuntu, `e2e-firefox-webkit`). Open: Safari on iPadOS has no automated test; it is a manual check of the release checklist (docs/19 §8).
- NFR-USA-001: a manual release check; the first-time setup time is not measured yet.

## Flaky tests

CI runs a failed Playwright test once more (since 2026-12-03, `web/playwright.config.ts`, docs/19 §2.6), and `cargo xtask ci` in CI runs a failed Rust test once more (since 2026-12-07, `xtask/src/test_retry.rs`). A test that passes only on the retry shows as "flaky" in the run summary. Add each flaky test of a CI run to this section. Each Playwright worker has its own station (since 2026-12-25, `ci-parallel-jobs`). Note: use `--repeat-each` with `--workers 1` for a test that starts its own station, because the copies use the same port.

- Tests that run a live session with the simulated camera in real time: `fr_cap_011_simulated_devices_give_ground_truth_shots_through_the_pipeline` (`simulator_pipeline.rs`) and `fr_cal_010_at_cal_06_wizard_mpi_zero_through_the_station` (`calibration_wizard.rs`). Under CPU load the simulated camera skips frames. Before 2026-12-30, a gap longer than `trace.gap_break_ms` made G4 reject a shot (`not_aiming`). Since `shot-after-missing-frames` (FR-SHOT-017), missing frames do not reject a shot, but the shot still needs 300 ms of tracking in the frames that came. Measured on 2026-12-30 on the 22-core development host, debug build. With 10 runs at the same time, each test of this item, `e2e_14_…` and `fr_coach_008_…` passed 10 of 10. With 14 runs (load 60 to 95), `fr_cap_011` passed 4 of 14 (former rule: 3 of 14), and `fr_cal_010` 14 of 14 with both rules. In the failed runs the camera delivered only 22 % to 90 % of the frames.
- `FR-CAL-006 wizard tap test` (`web/e2e/wizard.spec.ts:323`): the two causes were found and corrected on 2026-12-23 (`tap-test-onset`). A sound from before the step hid the first tap, and lost frames gave a wrong offset. It passes 8 of 8 runs with 1 and with 4 workers. With 8 workers at the same time, the debug build loses frames at 250 fps, and the test fails: the step then correctly refuses the taps. On 2026-12-25 it failed once in a full local run while other work ran on the host, and passed in the next full run.
- `FR-DET-005 detection methods panel round-trips the detector settings` (`web/e2e/live.spec.ts:1225`): the 30 s test timeout at an `uncheck` in the Windows 10 VM on 2026-12-10. Alone it passed 5 of 5 runs. Watch it.
- e2e in the Windows 11 VM on 2026-12-12 (commit `6743d2c`, runs `20261212-042555` and `20261212-045317`): each run stopped after 4 failed tests (169 and 168 passed), with a different set of tests each time. Most failures were the 30 s test timeout at a click or a wait: `csp.spec.ts:7`, `latencyTool.spec.ts:8`, `network.spec.ts:55` and `:110`, `analysisCharts.spec.ts:178`, `help.spec.ts:8`, `orientation.spec.ts:97`. `settingsGroups.spec.ts:91` (phone layout) found a page 9 px too wide in the first run and passed in the second. The Windows 10 VM passed all gates on the same commit. Cause not known.
- NFR-LAT-002 (`web/e2e/wizard.spec.ts:612`): p95 55.8 ms and 58.5 ms where 50 ms is the limit, when stations of other tests run at the same time (2026-12-03). Serial runs: 1 failure in 8. Cause found on 2026-12-22 (`live-send-at-once`): the connection had no `TCP_NODELAY`, and the last sample before a tracking loss waited more than one frame. After the correction, the p95 on an idle host is 24 to 31 ms (before: up to 62 ms), and 25 of 25 runs on 4 processors pass (24.0 to 48.1 ms). With 2 processors the check can still fail. Watch it.
- `e2e_14_simulator_neighbour_and_handling_are_rejected_with_reasons` (`crates/oosst-station/tests/sound_events.rs:158`): "one shot per own shot" gave 4 where 5 are expected, once in `cargo xtask ci` while other worktrees built (2026-12-11). Alone it passed 3 of 3 runs. It runs a live session with the simulated camera in real time, like the tests above. On 2026-12-23, 6 runs at the same time passed 6 of 6. 10 runs at the same time are the CPU limit of the 22-core development host for the debug build: 10 of 10 or 1 to 3 of 10 passed, with and without the stack of that day. The camera then loses frames, and G4 rejects a shot. On 2026-12-30, with FR-SHOT-017, 10 of 14 runs at the same time passed; with the former rule, 2 of 14.
- E2E-09 (`web/e2e/modes.spec.ts:539`): failed once in a full e2e run on a loaded host (2026-12-11, `settings-layout`) and passed alone. Watch it.
- `FR-DATA-001` (`web/e2e/live.spec.ts:55`, 60 s, in the Live view) timed out on 2026-12-03 when the Ubuntu VM gates ran on the same host. `live.spec.ts` ends a running session after a failed test, so the next tests do not fail too.
- `nfr_lat_004_nfr_lat_005_shot_and_command_latency_at_two_clients` (`crates/oosst-station/tests/latency.rs:121`): shot latency 103 ms and 322 ms on the Windows CI runner (runs 47303595394, 47408061846), where the limit is 100 ms (NFR-LAT-004). The retry covers it. On 2026-12-23 it failed on a busy Linux host for three reasons. (1) No `shot.created`, because the target was lost between the shot and the decision: corrected by `shot-before-target-loss`. (2) No `shot.created`, because the simulated camera lost about half of its frames and G4 found no 300 ms of tracking before the shot. (3) Shot latency of 117 ms (limit 100 ms) or pause latency of 275 ms (limit 150 ms, NFR-LAT-005). On an idle host it passed 10 of 10 runs. The test prints the sound decisions and the episodes when the shot does not come. On an idle host the shot latency is 70 to 73 ms: 60 ms of them are the feature window after the onset (docs/09 §4). On 2026-12-23 it failed in both tries on the Windows CI runner (run 51213738360): 208 ms and 116 ms. Probable cause (not verified): `shot.created` comes after the History commit of the shot, and commits are slow on this runner (up to 330 ms, `windows-write-cost`). When the shot comes late, the test prints the History write times. Read them at the next failure. In the Windows 11 VM on 2026-12-23, 8 of 8 shots came in 75 to 92 ms, and one commit took 5 to 15 ms, at most 64 ms. On 2026-12-24 it failed once on the Windows CI runner (run 51675466642) and printed the cause: shot latency 130.5 ms, and the History write of the shot took 64.6 ms (wait of the actor 64.9 ms). So the shot waited for the commit, as assumed. Q-SHOT-14 (docs/21) asks the project owner if `shot.created` can come before the commit. On 2026-12-30 it failed once on the development host during the full station test suite: shot latency 416 ms, and one History write took 445 ms. Alone it passed 4 of 4 runs with 65 to 76 ms.
- `fr_coach_008_mpi_zero_command_stores_an_mpi_version` (`crates/oosst-station/tests/mpi_zero.rs:144`): ΔZ (−1.67, −2.33) on 2026-11-20 and (−2.00, −1.33) in CI run 47408035399, where (−2, −2) ± 0.1 is expected. The positions are correct: the first value is the exact mean of the shots 1, 3 and 4, and the second one of the shots 1, 2 and 4. So one shot was missed, and the fourth shot took its place. The scenario moves the target away 0.5 s after each shot, so a late decision found no target. `shot-before-target-loss` (2026-12-23) corrects this case. With 16 runs at the same time it passed 16 of 16. On 2026-12-25 it failed again on the loaded development host, on code that has this correction: ΔZ (−2.00, −1.33), so shot 3 was missed. The reason why the shot was missed is not known. The failure message of the test now has the sound decisions and the episodes, so the next failure shows the reason. Remove this item when it does not fail in CI until 2027-02.
- `session_actor::tests_storage::nfr_inst_002_quit_commits_and_closes_the_library` hung once in CI on Ubuntu (2026-12-03, run 47220062929) until the run was cancelled. It passed 150 of 150 runs alone. Cause not known. Each wait of the test now fails after 30 s with the name of the step, and the CI test job stops after 120 minutes.
- `fr_pro_002_selecting_equipment_applies_its_settings` (`crates/oosst-station/tests/equipment_api.rs`) failed once (2026-12-01) with "Connection reset by peer (os error 104)". Cause not known. The test client reads until the response is complete, so a reset after a complete response does not fail a test; a reset before the response still fails it.
- Nightly job `rpi-image`, step "the system does not stop" (run 51757906424, 2026-12-25). The test pressed the power button of the virtual machine 1 s after the station answered. The start of the system was not complete, so no program read the button, and the test pressed it only once. The image is not the cause: the console shows no begin of a shutdown. `packaging/rpi-image/boot-test.sh` now presses the button again each 10 s; the limit of 2 min stays.
- `fr_cap_002_the_session_thread_opens_the_camera_again` (`crates/oosst-station/tests/camera_mode_change.rs`): failed once on Ubuntu (2026-12-24, run 51674219702) at 10 fps, the first mode change. The test connects a preview client and changes the mode at once. A client that came during the change opened the camera before the session did. `flaky-test-causes` corrects this defect of the station. The log does not prove that it is the cause of this failure. Remove this item when the test does not fail in CI until 2027-02.
- `nfr_lat_001_slow_commit_does_not_delay_aim` (`crates/oosst-station/tests/slow_commit.rs`): failed once in the local suite (2026-12-31) with 77 `aim` messages in the 2 s of the second lock; the limit is 100. 38 runs alone and 2 more full suites passed. With 36 copies on 22 cores it fails often, because the simulated camera is late (`driver_gaps`). The log of the first failure had no counters, so its cause is not known. The failure text now has the longest pause and the camera counters. Remove this item when the test does not fail in CI until 2027-02.
- Tests that failed only on the loaded development host (2026-12-25) and passed alone:
  - `fr_par_011_flickering_light_warns_and_steady_light_does_not`: the simulated camera gave 32.6 of 100 fps, so the test had too few frames.
  - `fr_cal_013_hole_detection_is_off_by_default`: two runs of the complete workspace failed. In one of them, 2 of 3 shots came before the time limit.
  - `fr_cal_002_wizard_orientation…`: failed once in a run of the complete workspace. The message was not kept.
- `FR-UI-007 laptop live view fits 1366×768` (`web/e2e/responsive.spec.ts`) failed in CI on 2026-11-28, because an earlier test left the history error "Session not found" on the shared station. The test now clears the history errors in the diagnostics it reads. The test that causes the error is not known.

- `E2E-07 each generic settings form field changes the effective value` (`web/e2e/settingsEffect.spec.ts:70`): failed two times in one CI run on Windows (2026-12-24, run 51583272151). The cause was a defect of the product, corrected in `settings-in-order`: the browser sent two dependent settings (`d1.r_min_pct`, `d1.r_max_pct`) at the same time, and the station got the second one first and refused it. The retry failed because it started with the half-changed settings.

## Soak

The soak test (`crates/oosst-station/tests/soak.rs`, ignored) runs the docs/19 §2.7 soak, NFR-REL-002. `nightly.yml` runs it for 2 h at 100 fps on Linux and on Windows. The release reference is the 2 h soak at 250 fps on the idle development host (`RELEASING.md`). The checks, in this order: memory growth after the 600 s warm-up ≤ 50 MiB, resident memory ≤ 300 MiB, 0 pipeline drops, largest aim latency p95 ≤ 29 ms (NFR-LAT-001; 35 ms at 100 fps), and the p95 drift (p95 at the end ≤ the larger of 1.1 × p95 at the start and p95 at the start + 1 ms).

The investigation of 2026-12-08 to 2026-12-24 is closed: the memory growth, the p95 drift, the slow commits on Windows and the lost frames. Its measurements are in git history: `git show c1978cbe:openspec/GAPS.md`. The decisions are in ADR-020, ADR-024 and ADR-025.

### Last results

| Soak | Drops | Late camera frames | p95 start → end (largest) | Memory start → end |
|---|---|---|---|---|
| Development host, 250 fps, 2026-12-25 (version 0.9.0) | 0 | 0 of 1814356 | 1.13 → 1.49 ms (6.16) | 90528 → 107884 kB |
| Nightly Linux, 100 fps, 2026-12-26 (run 51921631983) | 0 | 0 of 725724 | 1.12 → 1.29 ms (1.48) | 78904 → 113976 kB |
| Nightly Windows, 100 fps, 2026-12-26 (run 51921631983) | 0 | 5 of 725781 | 1.66 → 1.92 ms (7.69) | 47636 → 74392 kB |
| Raspberry Pi 4, YUYV 100 fps, 30 min, 2026-12-25 | 0 | 0 of 185639 | 3.91 → 4.09 ms (4.55) | 128756 → 142656 kB |
| Raspberry Pi 4, MJPEG 60 fps, fixed clock, 30 min, 2026-12-25 | 0 | 0 of 111391 | 4.42 → 4.49 ms (5.66) | 69972 → 80848 kB |
| Raspberry Pi 4, YUYV 100 fps, fixed clock, 2 h, 2026-12-31 | 0 | 0 of 725780 | 5.17 → 3.14 ms (5.20) | 147696 → 182344 kB |

### Open

- Raspberry Pi 4 at 60 fps: the soak fails only the aim count check (57431 aim samples; the check needs more than 90000). The check `received > seconds × 50` needs aim samples in 83 % of the frames at 60 fps, but the session has aim samples only while the simulated shooter aims. The project owner decides if the check scales with the frame rate, for example `seconds × min(50, fps / 2)`. The limit stays the same at 100 fps and more.
- Raspberry Pi 4: a soak needs the governor `performance` (docs/19 §2.7). With `ondemand`, the clock changes at the low load of 60 fps, and the drift check can fail.
- Real-camera soak on the Raspberry Pi 4 (NFR-PERF-010): it needs the lit target card in view of the camera.
- The timing of a virtual machine is not valid for the drop check and the latency checks (`tools/vm/README.md`).
