# Known gaps and flaky tests

This file lists the open gaps and the flaky tests. Remove an item when a change closes it or a fix removes its cause; git history keeps the evidence of the change or the commit. When an open OpenSpec change covers a gap, the item names the change. Evidence from before the migration is in `git show a411423:docs/archive/traceability.md`.

Cleanup on 2026-12-10: the closed items, the fixed flaky tests and the older soak measurements were removed. Their text is in the git history of this file, at commit `034b856`.

## Gaps that need hardware

Do these items on real devices or on the reference laptop. The simulator and the VMs cannot close them.

- FR-CAP-001, FR-CAP-005, FR-CAP-009, NFR-PORT-001: on Windows, the USB camera `32e6:9221` and its microphone work in the Windows 10 and Windows 11 VMs (enumeration, KS controls, capture, the camera microphone match, loss and reopen after an unplug; archived change `windows-support`, 2026-12-10). Open: a run on real Windows hardware (M6) and the time stamp accuracy (A-CAP-1).
- FR-CAP-002: MJPEG bandwidth estimate and the ENOSPC path on a real camera. On 2026-12-25, the camera `32e6:9221` on USB 2.0 started YUYV 640×480 at 100 fps without ENOSPC and delivered 29.6 fps (now `low-rate-usb`). MJPEG 640×480 delivered 100 fps with 0.02 bytes per pixel, but the room was dark, so this value does not replace the estimate of 0.5.
- FR-CAP-008, NFR-REL-003: the WN camera and its microphone (`32e6:9221`) return on a Raspberry Pi 4 without a sound server after 0.3 s, 1 s, 3 s and 8 s without the USB device (2026-12-24, change `usb-device-return`; the test removed the device with `authorized`, not with the hand). Camera back after 0.9 to 1.4 s, microphone after 0.2 to 0.9 s. Open: a Linux computer with a sound server (Q-CAP-3, Q-CAP-4).
- NFR-REL-003: on 2026-12-22 the USB controller of the Raspberry Pi 4 stopped after the camera was unplugged. The firmware did not answer, and the kernel logged "HC died". Then no USB device works until a restart of the Raspberry Pi. OOSST shows the camera as disconnected and cannot correct this.
- FR-CAP-009: detect a stream that PipeWire moves to another source.
- FR-CAP-010: 5 ms audio clock residual on hardware.
- FR-DET-001, FR-DET-005: validation on real frames and MJPEG, and on a recorded real-camera dataset.
- FR-SHOT-006: NFR-LAT-004 latency measurement.
- FR-SHOT-004: `testdata/audio` with recorded sounds does not exist (docs/19 §2.4). The tests use synthetic sounds (`crates/oosst-core/src/audio/corpus_tests.rs`).
- NFR-ACC-001: golden datasets from real devices.
- NFR-PERF-001: 250 fps for 10 minutes on the reference laptop.
- NFR-PERF-003: CPU on the reference laptop, and with two connected clients. The CPU test measures `replay`, which serves no HTTP.
- NFR-PERF-005: render time on the reference laptop and a 2019 tablet.
- NFR-REL-001: a real power cut with a microSD card or a USB disk. In a VM, `tools/vm/power-cut.mjs` passed 15 of 15 power cuts on 2026-12-24: no published shot and no settings change lost, at most 0.66 s of trace lost (limit 1 s). The control file without a sync was lost in 8 of 15 cuts. The VM does not test a disk that reports a sync too early.
- NFR-LAT-002: a coach device over Wi-Fi (120 ms). The e2e check measures the local browser on loopback, at the arrival of each sample.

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

- Tests that run a live session with the simulated camera in real time: `fr_cap_011_simulated_devices_give_ground_truth_shots_through_the_pipeline` (`simulator_pipeline.rs`) and `fr_cal_010_at_cal_06_wizard_mpi_zero_through_the_station` (`calibration_wizard.rs`). Under CPU load the simulated camera skips frames, the session gets gaps longer than `trace.gap_break_ms`, and G4 rejects a shot (`not_aiming`) or the MPI zero times out. A live session must keep the real-time behaviour (A4), so it is not in a change. Last seen: `fr_cal_010` in the Windows 10 VM on 2026-12-08; it then passed 3 of 3 alone.
- `FR-CAL-006 wizard tap test` (`web/e2e/wizard.spec.ts:323`): the two causes were found and corrected on 2026-12-23 (`tap-test-onset`). A sound from before the step hid the first tap, and lost frames gave a wrong offset. It passes 8 of 8 runs with 1 and with 4 workers. With 8 workers at the same time, the debug build loses frames at 250 fps, and the test fails: the step then correctly refuses the taps. On 2026-12-25 it failed once in a full local run while other work ran on the host, and passed in the next full run.
- `FR-DET-005 detection methods panel round-trips the detector settings` (`web/e2e/live.spec.ts:1225`): the 30 s test timeout at an `uncheck` in the Windows 10 VM on 2026-12-10. Alone it passed 5 of 5 runs. Watch it.
- e2e in the Windows 11 VM on 2026-12-12 (commit `6743d2c`, runs `20261212-042555` and `20261212-045317`): each run stopped after 4 failed tests (169 and 168 passed), with a different set of tests each time. Most failures were the 30 s test timeout at a click or a wait: `csp.spec.ts:7`, `latencyTool.spec.ts:8`, `network.spec.ts:55` and `:110`, `analysisCharts.spec.ts:178`, `help.spec.ts:8`, `orientation.spec.ts:97`. `settingsGroups.spec.ts:91` (phone layout) found a page 9 px too wide in the first run and passed in the second. The Windows 10 VM passed all gates on the same commit. Cause not known.
- NFR-LAT-002 (`web/e2e/wizard.spec.ts:612`): p95 55.8 ms and 58.5 ms where 50 ms is the limit, when stations of other tests run at the same time (2026-12-03). Serial runs: 1 failure in 8. Cause found on 2026-12-22 (`live-send-at-once`): the connection had no `TCP_NODELAY`, and the last sample before a tracking loss waited more than one frame. After the correction, the p95 on an idle host is 24 to 31 ms (before: up to 62 ms), and 25 of 25 runs on 4 processors pass (24.0 to 48.1 ms). With 2 processors the check can still fail. Watch it.
- `e2e_14_simulator_neighbour_and_handling_are_rejected_with_reasons` (`crates/oosst-station/tests/sound_events.rs:158`): "one shot per own shot" gave 4 where 5 are expected, once in `cargo xtask ci` while other worktrees built (2026-12-11). Alone it passed 3 of 3 runs. It runs a live session with the simulated camera in real time, like the tests above. On 2026-12-23, 6 runs at the same time passed 6 of 6. 10 runs at the same time are the CPU limit of the 22-core development host for the debug build: 10 of 10 or 1 to 3 of 10 passed, with and without the stack of that day. The camera then loses frames, and G4 rejects a shot.
- E2E-09 (`web/e2e/modes.spec.ts:539`): failed once in a full e2e run on a loaded host (2026-12-11, `settings-layout`) and passed alone. Watch it.
- `FR-DATA-001` (`web/e2e/live.spec.ts:55`, 60 s, in the Live view) timed out on 2026-12-03 when the Ubuntu VM gates ran on the same host. `live.spec.ts` ends a running session after a failed test, so the next tests do not fail too.
- `nfr_lat_004_nfr_lat_005_shot_and_command_latency_at_two_clients` (`crates/oosst-station/tests/latency.rs:121`): shot latency 103 ms and 322 ms on the Windows CI runner (runs 47303595394, 47408061846), where the limit is 100 ms (NFR-LAT-004). The retry covers it. On 2026-12-23 it failed on a busy Linux host for three reasons. (1) No `shot.created`, because the target was lost between the shot and the decision: corrected by `shot-before-target-loss`. (2) No `shot.created`, because the simulated camera lost about half of its frames and G4 found no 300 ms of tracking before the shot. (3) Shot latency of 117 ms (limit 100 ms) or pause latency of 275 ms (limit 150 ms, NFR-LAT-005). On an idle host it passed 10 of 10 runs. The test prints the sound decisions and the episodes when the shot does not come. On an idle host the shot latency is 70 to 73 ms: 60 ms of them are the feature window after the onset (docs/09 §4). On 2026-12-23 it failed in both tries on the Windows CI runner (run 51213738360): 208 ms and 116 ms. Probable cause (not verified): `shot.created` comes after the History commit of the shot, and commits are slow on this runner (up to 330 ms, `windows-write-cost`). When the shot comes late, the test prints the History write times. Read them at the next failure. In the Windows 11 VM on 2026-12-23, 8 of 8 shots came in 75 to 92 ms, and one commit took 5 to 15 ms, at most 64 ms. On 2026-12-24 it failed once on the Windows CI runner (run 51675466642) and printed the cause: shot latency 130.5 ms, and the History write of the shot took 64.6 ms (wait of the actor 64.9 ms). So the shot waited for the commit, as assumed. Q-SHOT-14 (docs/21) asks the project owner if `shot.created` can come before the commit.
- `fr_coach_008_mpi_zero_command_stores_an_mpi_version` (`crates/oosst-station/tests/mpi_zero.rs:144`): ΔZ (−1.67, −2.33) on 2026-11-20 and (−2.00, −1.33) in CI run 47408035399, where (−2, −2) ± 0.1 is expected. The positions are correct: the first value is the exact mean of the shots 1, 3 and 4, and the second one of the shots 1, 2 and 4. So one shot was missed, and the fourth shot took its place. The scenario moves the target away 0.5 s after each shot, so a late decision found no target. `shot-before-target-loss` (2026-12-23) corrects this case. With 16 runs at the same time it passed 16 of 16. On 2026-12-25 it failed again on the loaded development host, on code that has this correction: ΔZ (−2.00, −1.33), so shot 3 was missed. The reason why the shot was missed is not known. Remove this item when it does not fail in CI until 2027-02.
- `session_actor::tests_storage::nfr_inst_002_quit_commits_and_closes_the_library` hung once in CI on Ubuntu (2026-12-03, run 47220062929) until the run was cancelled. It passed 150 of 150 runs alone. Cause not known. Each wait of the test now fails after 30 s with the name of the step, and the CI test job stops after 120 minutes.
- `fr_pro_002_selecting_equipment_applies_its_settings` (`crates/oosst-station/tests/equipment_api.rs`) failed once (2026-12-01) with "Connection reset by peer (os error 104)". Cause not known. The test client reads until the response is complete, so a reset after a complete response does not fail a test; a reset before the response still fails it.
- Nightly job `rpi-image`, step "the system does not stop" (run 51757906424, 2026-12-25). The test pressed the power button of the virtual machine 1 s after the station answered. The start of the system was not complete, so no program read the button, and the test pressed it only once. The image is not the cause: the console shows no begin of a shutdown. `packaging/rpi-image/boot-test.sh` now presses the button again each 10 s; the limit of 2 min stays.
- `fr_cap_002_the_session_thread_opens_the_camera_again` (`crates/oosst-station/tests/camera_mode_change.rs`): failed once on Ubuntu (2026-12-24, run 51674219702) at 10 fps, the first mode change. The test connects a preview client and changes the mode at once. A client that came during the change opened the camera before the session did. `flaky-test-causes` corrects this defect of the station. The log does not prove that it is the cause of this failure. Remove this item when the test does not fail in CI until 2027-02.
- Tests that failed only on the loaded development host (2026-12-25) and passed alone:
  - `fr_par_011_flickering_light_warns_and_steady_light_does_not`: the simulated camera gave 32.6 of 100 fps, so the test had too few frames.
  - `fr_cal_013_hole_detection_is_off_by_default`: two runs of the complete workspace failed. In one of them, 2 of 3 shots came before the time limit.
  - `fr_cal_002_wizard_orientation…`: failed once in a run of the complete workspace. The message was not kept.
- Tests of the History that drop the writer and then open the same file again (for example in `history/tests.rs` and `session_actor/tests_flush.rs`) can fail with "database is locked" when one sync of the disk takes more than 4 s. The writer then still closes the library. `fr_data_001_migration_to_version_13_keeps_the_shots` failed once on 2026-12-25, when the disk of the development host had such times. A test with a sync delay of 4 s showed this cause, and the test now waits for the close. The other tests have no known failure. Use `writer.close().await` in new tests.
- `oosst-station replay` on a loaded host: one run gave 1 shot and the next run gave 2 shots (seen once, 2026-12-25). It did not occur again: 4 runs on 2 busy processors, 2 runs without load, and runs with a delay of 100, 300 and 700 ms for each sync of the disk all gave the same 2 shots. With a delay of 2 s or more, no replay ended, and the station gave the error "the replay did not end within 180 s". Cause not known. Look at the counts that the replay prints when it occurs again.
- `FR-UI-007 laptop live view fits 1366×768` (`web/e2e/responsive.spec.ts`) failed in CI on 2026-11-28, because an earlier test left the history error "Session not found" on the shared station. The test now clears the history errors in the diagnostics it reads. The test that causes the error is not known.

- `E2E-07 each generic settings form field changes the effective value` (`web/e2e/settingsEffect.spec.ts:70`): failed two times in one CI run on Windows (2026-12-24, run 51583272151). The cause was a defect of the product, corrected in `settings-in-order`: the browser sent two dependent settings (`d1.r_min_pct`, `d1.r_max_pct`) at the same time, and the station got the second one first and refused it. The retry failed because it started with the half-changed settings.

## Soak

The soak test (`crates/oosst-station/tests/soak.rs`, ignored) runs the docs/19 §2.7 soak, NFR-REL-002. `nightly.yml` runs it for 2 h (`OOSST_SOAK_SECONDS=7200`). Run the 30 min soak of docs/20 M4 by hand before a release candidate: `OOSST_SOAK_SECONDS=1800 cargo test --release -p oosst-station --test soak -- --ignored`. The checks, in this order: memory growth after the 600 s warm-up ≤ 50 MiB, resident memory ≤ 300 MiB, 0 pipeline drops, largest aim latency p95 ≤ 29 ms (NFR-LAT-001), and the p95 drift (p95 at the end ≤ the larger of 1.1 × p95 at the start and p95 at the start + 1 ms; the floor of 1 ms is from 2026-12-22, `soak-drift-floor`). The drift check uses one diagnostics sample at each end, so it is sensitive to noise.

Status on 2026-12-11 (after the merge of `shot-work-flat` 3.x): the Nightly soak at 100 fps passed all checks for the first time (run 48775195190: 34.5 MiB growth, p95 4.21 → 4.23 ms, 0 drops). On the development host at 250 fps, a 2 h soak passed the memory check (41.6 MiB) and the drift check, but had 33 pipeline drops in one period with a host stall (`shot-work-flat` task 4.2). The release reference needs a 2 h run at 250 fps on an idle host. On 2026-12-19 this run passed all checks (`shot-work-flat` task 4.2): 40.2 MiB growth, p95 6.67 → 6.61 ms, largest p95 7.01 ms, 0 drops, 0 late camera frames of 1814473.

Status on 2026-12-25: the scheduled Nightly of `main` (run 51757906424) passed the 2 h soaks with 0 drops. Linux: 0 late of 725731 frames, p95 2.19 → 2.19 ms (largest 2.27), RSS 78604 → 112696 kB. Windows: 0 late of 725793 frames, p95 3.36 → 3.03 ms (largest 3.77), RSS 47708 → 73768 kB. Only the job `rpi-image` failed, because of its stop test (see Flaky tests).

Status on 2026-12-24: the scheduled Nightly runs of `main` on 2026-12-23 (51287841165) and 2026-12-24 (51546569282) pass all jobs on Linux and Windows. The entries below are the history of the investigation.

Actor load test (`shot-work-flat` task 4.1, 2026-12-19, release, idle development host, two runs): p50 at 100 → 900 shots: shot 0.24 → 0.55 ms, write after a change 1.46–1.56 → 5.31–5.95 ms, periodic write 0.66–0.69 → 0.90–0.97 ms, `publish_state` 0.04 → 0.08 ms, camera sample 0.0006 → 0.0004 ms. Before the fixes (2026-12-10): shot 28.74 ms and write after a change 13.45 ms at 900 shots. The project owner replaced the 2 × rule for the shot and the write after a change with absolute limits (2 ms and 15 ms) on 2026-12-19. All steps pass.

Windows (`windows-soak`, 2026-12-11): `nightly.yml` runs the same 2 h soak at 100 fps on `windows-latest` (job `soak-windows`). On Windows the soak measures the working set as the resident memory, and logs the private bytes. Before this change, the soak read Linux `/proc` only and used 0 kB on Windows. The first Nightly run of the job (run 48999346830, 2026-12-12, commit `23643a0`, 466 shots) failed on the drop check only:

  | Check | Result |
  |---|---|
  | Memory after the 600 s warm-up | Pass: working set 53832 → 69860 kB (15.6 MiB); private bytes 66008 → 88212 kB |
  | p95 drift | Pass: 8.15 → 8.63 ms (1.06 ×) |
  | Pipeline drops | Fail: 431 drops and 988 late camera frames of 726005, in bursts from 6692 s to 7023 s |
  | Largest p95 of a period | 5229 ms (NFR-LAT-001 limit 29 ms) |

  - The late camera frames come with the drops, so the simulator thread did not get CPU time on the runner, as in the VM soak.
  - Also: every 20 to 30 min, one 5 min period has a p95 of about 400 ms in the stage "vision to actor", without drops (at 3061 s, 4261 s, 5162 s and 6362 s). Three periods have no p95 value (`NaN`), as in the VM soak. The cause of both is not known.
  - The owner decides: (a) investigate the 400 ms stalls of the stage "vision to actor" on Windows (a change after 0.8.5); (b) let the drop check of the Windows Nightly soak accept drops that come with late camera frames, and report them (a spec change of docs/19 §2.7); (c) keep `soak-windows` red and read its memory lines before each release (`RELEASING.md`). Recommendation: (a), and (c) until (a) is done. *Closed 2026-12-22:* option (a) found and corrected the causes (`history-write-outbox`, `thread-priority`, `aim-wake`, `thread-start-priority`). The drop check did not change.
  - The change `history-write-timing` (2026-12-20) measures hypothesis 1: the actor waits for slow History commits, so the camera samples wait too. The next Nightly soak lines show the largest write and actor wait; the values are below.
  - Result of `history-write-timing` (task 5.2): Nightly run 50675733201 (2026-12-20, commit `bdef4e1`, 484 shots). It is the first run with the write and wait values, and the first run with the frame loop of the simulated camera (`soak-frame-loop`). It failed on the drop check and the latency check:

    | Check | Result |
    |---|---|
    | Memory after the 600 s warm-up | Pass: working set 47412 → 68320 kB (20.4 MiB); private bytes 67172 → 89652 kB |
    | p95 drift | Pass: 8.03 → 7.97 ms |
    | Pipeline drops | Fail: 20 drops and 73 late camera frames of 725827, all from 6451 s to 6511 s |
    | Largest p95 of a period | 187.72 ms (NFR-LAT-001 limit 35 ms at 100 fps) |

  - The actor commit wait is the History write time plus less than 0.1 ms in each line. So the actor waits for each commit (hypothesis 1).
  - The write time on the Windows runner grows during the session. The largest write of a 5 s window is 7 to 11 ms up to 1260 s, and 250 to 330 ms in most windows after 5700 s. Full writes (`save`) and light writes (`save_light`) both reach these values. `snapshot_json` grows from 12579 to 1058914 bytes. The Linux Nightly soak of the same run, with the same `snapshot_json` size, has a largest write of 18 ms in 2 h.
  - The drop burst comes with the largest write of the run (1873 ms) and with 63 late camera frames. The late camera frames show that the simulator thread also did not get CPU time. So the runner stalled. The slow commit is a second effect of the stall: a commit cannot cause a pipeline drop (see the correction of 2026-12-21 below).
  - The 400 ms periods of "vision to actor" without drops did not occur in this run. In the nine runs before it, they occurred every 20 to 30 min. One run is not sufficient to show that the frame loop removed them.
  - In the nine Windows runs from 2026-12-13 to 2026-12-20, the largest drop burst starts between 5760 s and 6670 s of the soak. Seven of these runs also have a smaller burst between 2220 s and 3060 s. The cause of this period of about 1 h is not known. A scheduled task of the runner image or the virus scanner are possible causes.
  - The owner decides the fix (option (a)): (a1) the actor does not wait for the commit of a periodic or light write (a write outbox; the crash recovery of FR-DATA-002 must stay); (a2) a full write does not rewrite the whole `snapshot_json`; (a3) find the cause of the slow light writes on Windows (`synchronous=FULL`, the size of the WAL file, the virus scanner). Recommendation: (a3) first, because it is a measurement only, then (a1). *Closed 2026-12-21:* all three options are done (`windows-write-cost`, `session-shots-from-rows`, `history-write-outbox`).
  - Result of `windows-write-cost` (option (a3), 2026-12-21). The History diagnostics now show the phases of each save (`history.write_phases_us`) and the WAL checkpoints (`history.checkpoints`). Actor load test `nfr_rel_002_actor_load_at_900_shots`, release build, 900 shots (1800 full writes, 5400 light writes), the code of this change. Windows 11 VM: 8 vCPU, 8 GB, emulated SATA disk, virus scanner real-time protection on; VM times are valid only for a comparison on the same VM. "max" is the largest value of the last 100 writes of a kind.

    | Run | Write after a change p95 at 100 / 300 / 600 / 900 shots (ms) | Full write at 900 shots: commit p50, checkpoint max (ms) | Light write at 900 shots: commit p50, max (ms) |
    |---|---|---|---|
    | Linux host, `FULL` | 3.9 / 8.7 / 14.1 / 11.5 | 2.1, 5.1 | 0.56, 1.7 |
    | Linux host, `NORMAL` | 4.0 / 6.1 / 9.4 / 13.5 | 0.96, 10.6 | 0.03, 0.71 |
    | VM as installed, run 1 | 21.1 / 50.6 / 80.3 / 155.7 | 8.9, 381 | 1.8, 57 |
    | VM as installed, run 2 | 19.7 / 56.1 / 96.0 / 194.9 | 11.1, 2267 (commit max 2624) | 1.6, 181 |
    | VM, scanner exclusion of the test folder | 19.2 / 47.7 / 85.6 / 116.2 | 8.0, 125 | 1.5, 3.1 |
    | VM, `NORMAL` | 23.7 / 82.3 / 130.6 / 278.9 | 2.0, 317 | 0.07, 12 |

  - The p50 of the actor wait is the p50 of the writer op plus 0.1 to 0.6 ms in all runs. So the time is in the writer op, not in the channel or in the actor.
  - The WAL checkpoint makes the large writes. A checkpoint writes about 1000 pages to the library file and syncs it. On Linux the largest checkpoint is 5 to 26 ms; on the VM it is 125 to 2267 ms.
  - The checkpoints come more often in a longer session, because each full write rewrites the whole `snapshot_json`: 10 checkpoints in the first 100 shots, 44 from 100 to 300 shots, 113 from 300 to 600 shots and 166 from 600 to 900 shots. So the p95 of the write after a change grows from about 20 ms to 116–279 ms on the VM. On Linux it stays below 15 ms.
  - Light writes start no checkpoint in the load test. Their `statements` phase grows with the session (Linux: p50 0.26 ms at 100 shots, 0.97 ms at 900 shots; VM: 1.2 ms at 900 shots) (the `UPDATE` of the session row, which holds `snapshot_json`). Their large values on the VM (57 and 181 ms) are in the commit (the sync of the WAL file).
  - `synchronous=NORMAL` divides the commit p50 on the VM by about 4 (full writes) and 25 (light writes), but the checkpoint stays slow (317 ms), and the p95 does not improve. The scanner exclusion makes the largest values smaller in one run (125 ms against 381 and 2267 ms), but the p50 does not change. One run of each is not sufficient to show a scanner effect.
  - Checkpoint failures: 0. The last checkpoint of each run wrote all WAL pages (1064 of 1064), so no reader stopped it.
  - Result of `session-shots-from-rows` (option (a2), schema 13, ADR-024, 2026-12-21). A full write stores the session text without the shot list. Actor load test `nfr_rel_002_actor_load_at_900_shots`, release build, the same Linux host and Windows 11 VM (as installed) on the same day. "Before" is the code of pull request A (schema 12), "after" the code of pull request B.

    | Run | Write after a change p95 at 100 / 300 / 600 / 900 shots (ms) | p50 at 900 shots (ms) | Checkpoints in 900 shots | Largest checkpoint, last 100 full writes at 900 shots (ms) | Session text at 900 shots | `read_snapshot` at 900 shots (ms) |
    |---|---|---|---|---|---|---|
    | Linux host, before | – / – / – / 9.6 | 6.1 | 333 | 5.3 | 1 321 947 bytes | 14.1 |
    | Linux host, after | – / – / – / 4.8 | 2.3 | 114 | 4.7 | 186 066 bytes (14 %) | 19.9 |
    | VM, before | 16.1 / 45.8 / 82.6 / 118.1 | 15.9 (over the 15 ms limit: the test fails) | 333 | 133 | 1 321 947 bytes | 20.3 |
    | VM, after | 5.1 / 7.5 / 21.1 / 27.6 | 5.0 | 114 | 33 | 186 066 bytes (14 %) | 24.2 |

  - The p95 of the write after a change on the VM is about 4 times smaller at 900 shots, and the load test passes on the VM. The checkpoints still come more often in a longer session (8, 21, 38 and 47 in the four blocks), because the session text still holds the episodes and the sound events (186 KB at 900 shots). If the Windows soak still has slow checkpoints, a later change can move the episodes to their rows.
  - The read of a stored session at 900 shots takes 4 to 6 ms more (it parses 900 shot rows). The History view, the History jobs and the resume of a session read it; the actor loop does not.
  - The Windows Nightly soak after the merge gives the result on the runner (task 5.3).
  - 30 min soak at 100 fps on the same VM (as installed, two runs). Run a: 83 drops and 30 late camera frames; the largest light write was 3.7 s, between two soak lines, so its phase is not known. Then the soak lines got the largest phase values since start. Run b: 7 drops and 0 late camera frames; the largest light write was 2.12 s, and 2.120 s of it was the commit (the sync of the WAL file). The largest checkpoint was 50 ms, and 47 checkpoints ran (failed 0, the last one wrote 1005 of 1005 WAL pages). Memory: 10.5 MiB growth in run b. So in the soak, a commit sync of more than 2 s stops the actor. The 7 drops came at other times than the slow commit, and their cause is not known.
  - Conclusion for the owner: the slow writes on Windows come from the WAL checkpoints (load test) and from the sync of each commit (load test and soak). The cause of their growth is the full rewrite of `snapshot_json`: it makes WAL volume that grows with the session. The values support (a2) first (a full write does not rewrite the whole `snapshot_json`, so its WAL volume does not grow with the session), and (a1) second (the actor does not wait for a commit, so a slow checkpoint cannot stop the camera samples). A change to `synchronous=NORMAL` removes the sync of each commit in WAL mode, so it can remove the stalls of the light writes, but it does not remove the checkpoint stalls, and it changes NFR-REL-001 (a commit can be lost at a power cut). A scanner exclusion is not a product fix, because the users have the scanner on.
  - Correction (`history-write-outbox`, 2026-12-21): the actor wait for a commit does not cause pipeline drops. A pipeline drop occurs in the queue between the capture thread and the vision thread, and the vision thread does not wait for the actor. The wait delays the camera samples, and it can lose them in the ring of 512 samples between the vision thread and the input loop (`performance.forward_overruns`). Evidence:
    - Nightly run 50762056922 (2026-12-21, commit `faeb23d3`, before schema 13): 0 pipeline drops and 0 late camera frames of 725935, with actor waits up to 715 ms. It failed only on the latency check: the largest p95 was 309.10 ms (limit 35 ms).
    - A lock on the library from a second connection, unmodified station, Linux, release build. A stall of 2 s at 100 fps: largest p95 1791 ms, 0 drops, 0 overruns. A stall of 3 s at 250 fps: largest p95 1957 ms, 0 drops, 220 overruns.
    - So (a1), the write outbox, corrects the latency and the overruns. The drops come with stalls of the whole computer. `thread-priority` corrected them (see below), so option (b) is not necessary.
  - Result of `history-write-outbox` (option (a1), ADR-025, 2026-12-21). The same lock on the library as in the correction above, release build. "Before" is schema 13 without the outbox. The VM is the Windows 11 VM as installed.

    | Stall of the commit | Host | Largest aim latency p95 (ms) | Lost samples (`forward_overruns`) | Pipeline drops |
    |---|---|---|---|---|
    | 2 s at 100 fps (limit 35 ms) | Linux, before | 1791 | 0 | 0 |
    | 2 s at 100 fps | Linux, after | 3.5 | 0 | 0 |
    | 2 s at 100 fps | VM, after | 11.9 | 0 | 0 |
    | 3 s at 250 fps (limit 29 ms) | Linux, before | 1957 | 220 | 0 |
    | 3 s at 250 fps | Linux, after | 7.6 | 0 | 0 |
    | 3 s at 250 fps | VM, after | 14.0 | 0 | 0 |

  - The test `nfr_lat_001_slow_commit_does_not_delay_aim` (`tests/slow_commit.rs`) repeats this measurement with `OOSST_SLOW_COMMIT_FPS` and `OOSST_SLOW_COMMIT_SECONDS`. The actor load test at 900 shots does not change (shot p50 0.49 ms, write after a change p50 2.2 ms).
  - The Windows Nightly soak of `main` after the merge (`history-write-outbox` task 5.4) is run 51105827061 below.
  - Three Nightly runs of `main` with schema 13 and without the outbox (2026-12-21, commit `3cc22e7b`; `history-write-outbox` task 1.1, `session-shots-from-rows` task 5.3, `windows-write-cost` task 5.3). The three runs started at the same time (16:19 UTC), each on its own runners. All three Windows soaks fail the drop check, and their largest p95 is also above the limit of 35 ms:

    | Windows soak, 7200 s at 100 fps | 50844393120 | 50844412283 | 50844430683 |
    |---|---|---|---|
    | Largest p95 of a period (ms) | 118.97 | 549.08 | 626.02 |
    | p95 start → end (ms) | 6.53 → 6.69 | 6.35 → 6.74 | 8.29 → 8.13 |
    | Pipeline drops | 21 | 11 | 35 |
    | Late camera frames | 20 of 725797 | 25 of 725804 | 36 of 725817 |
    | Time of the drops (s of the soak) | 6060–6120 | 6150–6210 | 6151–6211 |
    | Largest write (ms) | 983 | 969 | 643 |
    | Largest statements / commit / checkpoint (ms) | 19 / 261 / 949 | 14 / 686 / 903 | 15 / 453 / 612 |
    | Largest checkpoint before the drops (ms) | 259 | 232 | 191 |
    | Checkpoints (failed), WAL pages of the last one | 180 (0), 1050 of 1050 | 181 (0), 1015 of 1015 | 182 (0), 1024 of 1024 |
    | Session text at the end (bytes) | 211992 | 214510 | 214507 |
    | Working set after the warm-up (MiB) | +25.8 | +26.6 | +25.4 |

  - So schema 13 alone does not pass the latency check. The session text is about 5 times smaller than before schema 13 (1052363 bytes in run 50762056922), but a checkpoint still takes 190 to 260 ms before the drops and 610 to 950 ms with them.
  - Run 50844412283 has a p95 above the limit also without drops: 57.94 ms at 1860 s and 94.02 ms at 2760 s. At 2760 s, 82.5 ms of it is "vision to actor", and the largest write of the last 5 s is 151 ms. This is the wait that the outbox removes.
  - The drops depend on the age of the runner, not on the time of day. In the 12 Windows runs from 2026-12-14 to 2026-12-21, the main drop burst starts 117 to 120 min after the job start in 10 runs and 107 min after it in one run. One run (50762056922) has no drops. The jobs started at different times of the day (07:39 to 21:27 UTC). Four runs also have a smaller burst at 58 to 62 min. So an event of the runner about each hour is the probable cause. The process that makes the event is not known. The outbox does not remove these drops. The next entry has the cause and the correction.
  - The Linux soak of the same three runs: one passed (50844393120) and two failed. All three have 0 drops and 0 late camera frames.
    - Run 50844412283: "latency accumulates: p95 2.68 → 7.12 ms". The p95 is 6.84 ms at 360 s and stays between 6.99 and 7.18 ms until the end, so it does not accumulate. The Linux runs have a p95 of about 3 ms or of about 5 to 7 ms, and this run changed between them after the start value. The cause of the levels is not known.
    - Run 50844430683: largest p95 36.24 ms (limit 35 ms). One commit took 16.3 s between 6960 s and 7261 s; other commits of this run took up to 870 ms. The run has 484 shots and the other runs have 485. The outbox waits as before when a write takes longer than 10 s (ADR-025), so it does not fully remove a stall of this length.
  - Cause of the drops at about 118 min (`thread-priority` task 1.2, 2026-12-21, run 50873742845 of the temporary branch `diag-windows-stalls`). Three Windows jobs ran at the same time: an idle job without the station, a 2 h soak without raised priorities, and a 2 h soak with them. Each job logged the CPU of each process each second, and read the event logs at the end.
    - In all three jobs, Windows Update starts 120 to 121 min after the boot of the runner. The scheduled task `\Microsoft\Windows\InstallService\ScanForUpdates` and `MoUsoCoreWorker` start it. Then the Windows Modules Installer service starts, the runner downloads updates ("Windows Update started downloading an update", 18 times), and the Defender scanner installs a signature update (KB2267602, `MpSigStub`, `MsMpEng`).
    - The CPU of the runner is at 60 to 99 % for about 50 s, mostly in `svchost`, `MoUsoCoreWorker`, `taskhostw`, `sppsvc` and `MsMpEng`. The job starts about 10 min after the boot, so the event comes about 110 min into the soak.
    - Soak without raised priorities (as `main`): 24 drops at 6060 to 6090 s of the soak, inside the event (20:43:23 UTC). Largest p95 27.4 ms.
    - Soak with raised priorities: the same event at 20:50 UTC, and 0 drops and 0 late camera frames of 725804. The 2 h soak passed all checks: p95 6.52 → 6.31 ms, largest p95 12.34 ms, working set 46848 → 72208 kB.
    - Before 2026-12-21, the soak threads had the normal priority, so the update work got the same CPU share as the camera and vision threads. These jobs have no CPU event at about 60 min, so the cause of the smaller bursts at about 60 min in earlier runs is not verified. The drops come from the station: it did not use the thread priorities of docs/14 §3. The change `thread-priority` fixes this.
  - Validation runs (2026-12-21, `thread-priority` task 3.1 and `aim-wake` task 1.4). Three Nightly runs of `thread-priority` (raised priorities, frame queue of `camera.buffer_count` + 2) and three of `aim-wake` (the same, and the vision thread wakes the input loop), on the outbox stack. The 2 h soaks:

    | Run | Branch | Windows p95 start → end (max), ms | Windows drops, late frames | Linux p95 start → end (max), ms |
    |---|---|---|---|---|
    | 50879068676 | `thread-priority` | 7.69 → 7.72 (8.04) | 0, 0 of 725801 | 3.41 → 3.51 (3.59) |
    | 50879081967 | `thread-priority` | 4.36 → 4.47 (8.59) | 0, 0 of 725794 | 2.72 → 2.65 (3.80) |
    | 50879097232 | `thread-priority` | 8.36 → 8.48 (9.02) | 0, 0 of 725826 | 6.59 → 6.60 (6.66) |
    | 50880384274 | `aim-wake` | 2.70 → 3.05 (3.79) | 0, 0 of 725820 | 2.22 → 2.19 (2.51) |
    | 50880398048 | `aim-wake` | 2.92 → 2.71 (5.55) | 0, 0 of 725822 | 3.42 → 2.56 (3.60) |
    | 50880412515 | `aim-wake` | 3.42 → 3.04 (6.65) | 0, 0 of 725819 | 2.24 → 2.26 (2.56) |

    - All twelve 2 h soaks have 0 drops and 0 late camera frames. The largest Windows p95 is 9.02 ms. Before these changes, the three runs of `main` had 11 to 35 drops and a largest p95 of 119 to 626 ms. The six Linux soaks pass all checks.
    - The Windows soak of 50880384274 failed the drift check: p95 2.70 → 3.05 ms (1.13 × the start value; the limit is 1.1 ×). The drift check uses one sample at each end. With `aim-wake` the p95 is about 3 ms, so a change of 0.3 ms is above the limit. Decision of the project owner (2026-12-22): the limit is the larger of 1.1 × the start value and the start value + 1 ms (`soak-drift-floor`).
    - `max_queue_wait_us` (the largest value since the start of the station) is 7.9 to 17.1 ms at the end of the 2 h soaks. It was 94 to 119 ms in the load step below, with 0 drops.
    - The load step (120 s, 16 busy threads on the 4 vCPU of the runner) failed in all six runs, but not on the drops: 0 drops in each run, `vision_priority_raised` true. The checks that failed: "client 0 received only 5713 to 5881 aim samples" (more than 6000 are necessary) in five runs, and the drift check (p95 2.90 → 6.23 ms) in one run. The load step now uses two busy threads for each logical processor (design D4).
    - The actor load test `nfr_rel_002_actor_load_at_900_shots` on the Windows runner: write after a change p50 12.18 to 15.91 ms in the six runs (limit 15 ms; one run failed). The three runs of `main` on the same day had 19.37, 16.00 and 12.24 ms, so the test failed before these changes too. The commit is p50 9 to 13 ms of it (the sync of the WAL file on the runner disk); the statements take about 2 ms. With the outbox, the actor does not wait for this commit in a session, but the test measures the whole write. Decision of the project owner (2026-12-22): the test measures the work of the actor only (`actor-load-own-work`). On the development host at 900 shots, the work of the actor has a p50 of 0.18 ms (0.03 ms at 100 shots), and the whole write has 2.43 ms. With a delay of 10 ms in the start step and 10 ms in the end step, the test fails (20.46 ms > 15 ms). The limit of 15 ms is thus about 80 × the measured value, so only a large regression fails. The project owner keeps 15 ms for now (2026-12-22). Later choice: a lower limit, for example 2 ms as for a shot, when the Windows Nightly runs show the work of the actor there. The time of the History writer has no limit in this test.
  - Three Nightly runs of `aim-wake` with two busy threads for each processor in the load step (2026-12-21, commit `0e6bdea2`): 50908307465, 50908324344 and 50908337960. Run 50908324344 passed all jobs: it is the first Nightly run with a green Windows soak. The 2 h soaks of all three runs have 0 drops and 0 late camera frames. The largest p95 is 3.67, 3.31 and 7.24 ms on Windows, and 2.81, 2.65 and 2.46 ms on Linux. In 2 h a client receives 383241 to 383249 aim samples (53.2 each second).
    - The load step failed again in two runs on the aim samples: 5893 and 5888 (more than 6000 are necessary), with 0 drops and 246 and 259 late camera frames. The run that passed had 6009 aim samples and 83 late frames. So the missing aim samples are the frames that the simulated camera skipped. The cause was the render of the frame loop during the playback (design D5); the simulated camera now renders the loop before its first frame.
    - The actor load test failed in run 50908337960 (write after a change p50 15.29 ms); see above.
  - Three Nightly runs of `aim-wake` with the frame loop rendered before the first frame (2026-12-22, commit `59a37201`): 50941578350, 50941589807 and 50941606660.

    | Run | Load step: drops at 60 s, late frames, aim samples | Windows 2 h: p95 start → end (largest), drops, late | Linux 2 h: p95 start → end (largest) | Actor load test |
    |---|---|---|---|---|
    | 50941578350 | 1, 24, 6032 | 2.61 → 2.41 (4.05), 0, 0 of 725745 | 1.72 → 1.99 (2.07), drift check fails | pass |
    | 50941589807 | 4, 22, 6039 | 3.01 → 3.11 (3.85), 0, 0 of 726786 | pass | pass |
    | 50941606660 | 4, 24, 6044 | 2.77 → 3.29 (12.77), 0, 0 of 725778, drift check fails | pass | pass |

    - All six 2 h soaks have 0 drops and 0 late camera frames. No 30 s sample of them showed a drop.
    - **The load step hid its drops.** The soak scenario disconnects the camera at 120 s. The new start of the pipeline sets `pipeline_drops` to 0, and the soak read the value at the end. The 30 s samples showed 1, 4 and 4 drops at 60 s, but the test passed. The change `drop-count-restart` adds `pipeline_drops_since_station_start`, and the soak checks it.
    - The nine earlier runs (2026-12-21) have 0 drops at each 30 s sample of the load step, so their load step results stay valid. Their load steps had 34 to 674 late camera frames. With the frame loop rendered before the first frame, the late frames are 22 to 24, and the drops are 1 to 4. The cause of these drops is not known yet.
    - **Cause of the drops of the load step (change `thread-start-priority`):** four diagnostic runs of the load step on the Windows runner (branch `diag-load-step`, six load steps of 120 s each, 8 busy threads on 4 logical processors, timing logs):

      | Run | Station | Drops (all samples) | Late camera frames | Finding |
      |---|---|---|---|---|
      | 50963711451 | `aim-wake` | 0 of 6 runs | 31 to 50 each run | All late frames in the first 150 ms after a camera open; first frame 110 to 216 ms late. A probe thread at priority 15 was never 10 ms late, so the machine did not stall. |
      | 50968633765 | + starter raises the new thread | 8 in 1 of 6 runs | 5 to 16 | The first frame is no longer 110 ms late, but the vision thread still waits 38 to 55 ms after an open. |
      | 50972153635 | + timing of the open | 2 in 1 of 6 runs | 5 to 16 | A new thread starts 34 to 96 ms after its spawn, also when it is raised: its first statement shows priority 15. |
      | 50975872013 | + clock at the first read, first read waits for vision | 0 in 6 runs | 0 in 6 runs | Clients get 6074 to 6121 aim samples. Largest vision wait 37 ms (queue 3 of 6), just after an open. |

    - Three Nightly runs of `thread-start-priority` (2026-12-22, commit `9da303f5`, all changes of the stack): 50980900897, 50980918217 and 50980934244.

      | Run | Load step (120 s, 8 busy threads) | Windows 2 h: p95 start → end (largest) | Linux 2 h: p95 start → end (largest) | Actor load test (write after a change p50, limit 15 ms) |
      |---|---|---|---|---|
      | 50980900897 | 0 drops, 0 late, 6091 aim samples | 2.96 → 3.13 (3.56), pass | 2.28 → 2.27 (2.38), pass | pass |
      | 50980918217 | 0 drops, 0 late, 6076 aim samples | 2.33 → 2.56 (10.74), drift check fails | 1.81 → 2.04 (2.18), drift check fails | 15.16 ms, fails |
      | 50980934244 | 0 drops, 0 late, 6079 aim samples | 2.71 → 2.78 (3.72), pass | 1.82 → 1.94 (2.56), pass | pass |

      - Each load step and each 2 h soak has 0 pipeline drops and 0 late camera frames, at each 30 s sample (`pipeline_drops_since_station_start`). Runs 50980900897 and 50980934244 pass all jobs.
      - Run 50980918217 failed only on the drift check (changes of 0.23 ms) and on the limit of the Windows actor load test. The project owner decided both on 2026-12-22 (`soak-drift-floor`, `actor-load-own-work`).

    - Three Nightly runs of `actor-load-own-work` (2026-12-22): 51011744876 and 51011775651 (commit `02d02a26`), and 51067338803 (commit `0e1cdb08`, the same code). All three runs pass all jobs.

      | Run | Windows 2 h: p95 start → end (largest) | Linux 2 h: p95 start → end (largest) | Work of the actor after a change p50 / p95 (limit p50 15 ms) |
      |---|---|---|---|
      | 51011744876 | 2.82 → 2.61 ms (3.37) | 1.82 → 1.82 ms (2.52) | Windows 0.31 / 0.39 ms, Linux 0.18 / 0.22 ms |
      | 51011775651 | 2.36 → 2.74 ms (7.50) | 2.17 → 2.17 ms (2.23) | Windows 0.27 / 0.42 ms, Linux 0.20 / 0.22 ms |
      | 51067338803 | 2.89 → 3.12 ms (9.42) | 2.20 → 2.25 ms (2.33) | Windows 0.24 / 0.33 ms, Linux 0.23 / 0.27 ms |

      - Each of the six 2 h soaks has 0 pipeline drops and 0 late camera frames of about 725,700. The three Windows load steps (120 s) also have 0 drops and 0 late frames.
      - The longest wait of a frame for the vision thread (`max_queue_wait_us`) in the 2 h soaks is 11.6, 6.2 and 25.7 ms on Windows, and 1.7, 3.7 and 3.7 ms on Linux.
      - The longest History write in the Windows soaks took 3.68 s and 3.47 s. The writer thread did the writes, and the runs had 0 drops.
      - In the first two runs, three to five of the 5 min samples in each soak have no aim latency value (`NaN`). The samples at 660 s, 1260 s and 3960 s have none in both Linux runs. The two live clients had 0 gaps. The cause is not examined; a time without aim in the simulated scenario is possible.

    - Nightly run of `main` (2026-12-22, run 51105827061, commit `5430f4fb`). It is the first run of `main` with the outbox, the raised thread priorities and `actor-load-own-work`. All jobs pass. It is the fourth green run in a row since `actor-load-own-work`.

      | Soak of 2 h at 100 fps | Windows | Linux |
      |---|---|---|
      | p95 start → end (largest), limit 35 ms | 2.81 → 2.70 ms (3.42) | 2.12 → 2.19 ms (2.41) |
      | Pipeline drops, late camera frames | 0, 0 of 725,782 | 0, 0 of 725,730 |
      | `forward_overruns`, `limit_count` of the outbox | 0, 0 | 0, 0 |
      | Gaps of the two clients | 0 | 0 |
      | Longest wait of a frame for the vision thread | 15.7 ms | 2.1 ms |
      | Longest History write | 3.39 s | 14.0 ms |
      | Work of the actor after a change p50 / p95 (900 shots) | 0.22 / 0.34 ms | 0.20 / 0.22 ms |
      | Resident memory start → end | 46.1 → 73.9 MB | 78.5 → 110.6 MB |

      - The History write of 3.39 s on Windows did not delay the aim samples and caused no drop. This is the result that the outbox had to give.

    - Nightly run of the branch `session-scale-test` (2026-12-23, run 51242324999, commit `02d5866d`). All jobs pass.

      | Soak of 2 h at 100 fps | Windows | Linux |
      |---|---|---|
      | p95 start → end (largest), limit 35 ms | 3.15 → 2.97 ms (3.31) | 2.29 → 2.26 ms (2.31) |
      | Pipeline drops, late camera frames | 0, 0 of 726,253 | 0, 0 of 725,735 |
      | Gaps of the two clients | 0 | 0 |
      | Resident memory start → end | 47.1 → 72.5 MB | 78.1 → 113.3 MB |

      - The longest History write on Windows took 4.96 s. It was a light write. It delayed no aim sample and caused no drop.
      - One 5 min sample on Windows (6365 s) has no aim latency value (`NaN`), as in earlier runs.

    - The drift check failed twice with a change of less than 0.6 ms: Windows 2.77 → 3.29 ms and Linux 1.72 → 1.99 ms. The p95 of the 5 min samples moves between 2.77 and 3.47 ms in the same run, without a trend. The project owner decided about the drift check on 2026-12-22 (see the entry of 50880384274 above).

- Raspberry Pi 4 soak (`raspberry-pi-station` task 1.1, 2026-12-20, Raspberry Pi 4 Model B 4 GB with a fan, Raspberry Pi OS Lite 64-bit (trixie), release build of `main` on the Pi, `OOSST_SOAK_SECONDS=1800`, the station service stopped):

  | Rate | Drops | Late camera frames | p95 start → end (largest) | RSS start → end | Result |
  |---|---|---|---|---|---|
  | 60 fps, run 1 | 1 at 660 s | 311 at 660 s | 10.09 ms at 660 s | not measured | stopped at 660 s for the camera test |
  | 60 fps, run 2 | 2 (at about 840 s and 1020 s) | 879 of 111445 | 23.48 → 58.46 ms (92.56) | 71112 → 84376 kB | fails the drop check |
  | 100 fps | 2285 | 61825 of 185744 | 80.57 → 61.00 ms (131.18) | 63104 → 75560 kB | fails the drop check |

  - The simulated camera, not the pipeline, is the limit on the Raspberry Pi. At 100 fps the two `sim-render` threads used about 92 % CPU each, and the vision thread used 25 %. The late camera frames come with the drops, as on the Windows runner.
  - The drops of the 60 fps run come with short stalls of the stage "frame to vision" (p95 70 to 90 ms in one 30 s period).
  - The memory checks pass. The highest temperature was 75.0 °C, and the Raspberry Pi did not throttle (`get_throttled` 0x0).
  - So the soak cannot show NFR-PERF-010 on a Raspberry Pi 4 in its present form. The owner decides: (a) a soak source that costs less CPU on the Raspberry Pi, for example frames rendered once and played in a loop; (b) measure NFR-PERF-010 with a real camera and the camera performance diagnostics; (c) change NFR-PERF-010. Recommendation: (a) for the soak, and (b) as the acceptance test.
  - Decision (2026-12-20, project owner): (a) and (b). The change `soak-frame-loop` adds the frame loop, and `raspberry-pi-station` task 1.2 adds the real-camera soak.
  - Simulated soak with the frame loop (2026-12-20, `main` at 85880d3 with the frame loop and the real-camera soak applied, 1800 s, the station service stopped):

    | Source | Drops | Late camera frames | p95 start → end (largest) | RSS start → end | Result |
    |---|---|---|---|---|---|
    | MJPEG 60 fps, loop of 60 frames | 0 | 0 | 14.21 → 12.34 ms (16.39) | 71724 → 81944 kB | fails only the aim count: 57432 aim samples, the check needs more than 90000 |
    | MJPEG 100 fps, loop of 100 frames | about 1 each second (520 at 600 s) | not recorded | not recorded | not recorded | stopped at 600 s; NFR-PERF-010 asks for MJPEG at 60 fps only |
    | YUYV 100 fps, loop of 100 frames | 32 | 9 of 185737 | 10.89 → 10.65 ms (11.63) | 138304 → 152580 kB | fails the drop check |

    - With the loop, the `sim-render` threads used 1.9 s of CPU in 30 min, and `cam-vision` used 0.44 core at 60 fps. So the simulated camera is no longer the limit.
    - The aim count check `received > seconds × 50` needs a duty of 83 % at 60 fps, because the session has aim samples only while the simulated shooter aims. The owner decides if the check scales with the frame rate, for example `seconds × min(50, fps / 2)`. The value stays the same at 100 fps and more.
    - The YUYV drops at 100 fps fail NFR-PERF-010 (YUYV at 100 fps or more, 0 drops). The first 2 drops came in the first 90 s and 1 after the camera fault of the scenario at 120 s. The cause is not known; the second run (below) has no drops.
  - Simulated soak with the frame loop, second run (2026-12-24, stack #411 to #413, release build on the Raspberry Pi, 1800 s for each run, the station service stopped):

    | Source | Drops | Late camera frames | p95 start → end (largest) | RSS start → end | Result |
    |---|---|---|---|---|---|
    | MJPEG 60 fps, loop of 60 frames | 0 | 0 of 111390 | 8.98 → 8.78 ms (9.46) | 67492 → 78216 kB | fails only the aim count: 57431 aim samples, the check needs more than 90000 |
    | YUYV 100 fps, loop of 100 frames | 0 | 0 of 185635 | 5.73 → 4.12 ms (6.14) | 131832 → 147028 kB | passes all checks |

    - The YUYV run had 32 drops on 2026-12-20 and has none now. The changes `thread-priority` and `history-write-outbox` came between the two runs. The p95 is about half of the value of 2026-12-20.
    - The highest temperature was about 63 °C, and the Raspberry Pi did not throttle. `cam-vision` used 0.45 core at 60 fps.
    - The aim count check at 60 fps still waits for the decision of the owner (see above).
  - Simulated soak, third run (2026-12-25, stack #459 to #479, 1800 s for each run, the station service stopped, 0 drops in each run):

    | Source | Sensors | Late camera frames | p95 start → end (largest) | RSS start → end | Result |
    |---|---|---|---|---|---|
    | YUYV 100 fps | all simulated | 0 of 185641 | 4.11 → 2.85 ms (4.63) | 132624 → 143708 kB | passes all checks |
    | YUYV 100 fps | none | 0 of 185639 | 3.91 → 4.09 ms (4.55) | 128756 → 142656 kB | passes all checks |
    | MJPEG 60 fps | all simulated | 0 of 111396 | 6.47 → 7.70 ms (7.77) | 68964 → 80856 kB | fails the drift check (limit 7.47 ms) |
    | MJPEG 60 fps, fixed clock | all simulated | 0 of 111391 | 4.42 → 4.49 ms (5.66) | 69972 → 80848 kB | passes the drift check; fails only the aim count: 57431 aim samples, the check needs more than 90000 |

    - The failed drift check is not a growing latency. The p95 in the run was 6.47, 6.92, 4.70, 7.10 and 7.70 ms. The governor `ondemand` changes the clock at this low load. Four runs of 90 s at MJPEG 60 fps, in turn: p95 7.13 and 8.64 ms with `ondemand` (700 to 1500 MHz), and 4.50 and 4.50 ms with `performance` (always 1500 MHz). So a soak on a Raspberry Pi needs the governor `performance` (docs/19 §2.7).

  - Real-camera soak (2026-12-20): the first run stopped at the start, because a camera session needs a scale lock (409 "Lock the camera scale for this target in Settings first"). The soak now writes a scale lock into its own settings file. The camera of the Raspberry Pi sees no target now (`detection` `found: false`), and the soak needs the target card in view for the aim latency. The runs at MJPEG 60 fps and YUYV 120 fps are open.

- Windows 11 VM soak (`windows-soak` task 2.1, 2026-12-11, release build, 8 vCPU and 8 GB, system allocator, the code of `f444e84`, `OOSST_SOAK_SECONDS=2400`, `OOSST_SOAK_WARMUP_SECONDS=600`, `OOSST_SOAK_FPS=100`, 122 shots). The host was not idle (load average up to 16 from other work), so only the memory values are valid:

  | Value | At 60 s | After the 600 s warm-up | End (2400 s) | Growth after the warm-up |
  |---|---|---|---|---|
  | Working set | 53872 kB | 86432 kB | 92628 kB | 6.1 MiB |
  | Private bytes | 39780 kB | 72216 kB | 78500 kB | 6.1 MiB |

  - The memory check passes: 6.1 MiB in 1800 s (limit 50 MiB). The Linux Nightly soak at 100 fps had 34.5 MiB in 6600 s (run 48775195190). So the Windows system allocator shows no sign of more growth than glibc. The 2 h Nightly run decides.
  - The test failed on the drop check: 1943 pipeline drops and 31523 late camera frames of 247273. The aim latency p95 was 29.00 → 15.41 ms, with peaks up to 2215.93 ms in the periods with drops. The drops came in bursts with the late camera frames, which shows that the VM did not get CPU time from the host. VM timing is not valid for these checks (tools/vm/README.md).
  - Some diagnostics samples (at 331 s, 575 s and 636 s) had no `session.shots` value. The cause is not known; check it in the Nightly log.

- Soak with `input-view` (task 2.2, 2026-12-11, same host and settings as the allocator soaks below, glibc, the code of the top of the stack `swf-measure` to `live-metrics-stored`, 4 to 485 shots):

  | RSS start → end | Growth | p95 start → end | Largest p95 | `oosst-rt` CPU | Result |
  |---|---|---|---|---|---|
  | 96240 → 148096 kB | 50.6 MiB | 6.44 → 6.96 ms (1.08 ×) | 8.48 ms | 264 s | memory check fails (limit 50 MiB) |

  - 0 pipeline drops and 0 late camera frames. The p95 values each 5 min stay between 6.41 and 6.96 ms, with no trend. The actor stage stays at 1 µs to 2 µs.
  - The `oosst-rt` threads used 77 % less CPU than in the glibc soak below (264 s against 1149 s): the input loop no longer copies the whole snapshot each 20 ms.
  - The memory growth is almost the same as before (50.6 MiB against 62.2 MiB). So the snapshot copies were not the main cause of the growth.

- Actor load test (`shot-work-flat` task 4.1, 2026-12-11, release build, idle development host, the code of `swf-compact`, 3.8 not done). p50 in ms:

  | Step | 100 shots before | 900 shots before | 100 shots after | 900 shots after | 900 / 100 after |
  |---|---|---|---|---|---|
  | Shot | 1.75 | 28.74 | 0.23 | 0.56 | 2.4 |
  | Write after a change | 1.85 | 13.45 | 1.50 | 7.44 | 5.0 |
  | Periodic write | 0.65 | 0.96 | 0.67 | 1.11 | 1.7 |
  | `publish_state` | 0.18 | 1.10 | 0.04 | 0.08 | 2.0 |

  - The NFR-REL-002 scenario (each step at 900 shots at most 2 × its value at 100 shots) is not met for the write after a change and the shot. The camera sample (0.4 µs) and the tick (0.5 µs) do not matter.
  - The actor waits for the SQL work of the writer in a write after a change. `shot-work-flat` task 3.8 (D8) can remove that wait, but it changes when a shot is durable. It was not done: with the absolute limits of the owner (2026-12-19) the load test passes without it.
  - After the shot texts and the link update of `shot-work-write-flat` (2026-12-11, the host was not idle, median of 4 runs): the write after a change is 1.51 ms at 100 shots and 6.46 ms at 900 shots (4.3 ×; before 1.54 and 8.89 ms, 5.8 ×). The rest that grows is the `UPDATE` of `snapshot_json` (1.31 MB at 900 shots) and its WAL commit. Details are in the task notes of `shot-work-flat` (4.1), in git history since its archive on 2026-12-19.

- Allocator soaks (`actor-flush-load` task 5.1, 2026-12-09 to 2026-12-10, idle 22-core Linux host, Intel Core Ultra 7 155H, `balanced` platform profile, release build, the code of `ac70f89`; one 2 h soak after the other):

  | Allocator | RSS start → end | Growth | p95 start → end | Largest p95 | `oosst-rt` CPU | Result |
  |---|---|---|---|---|---|---|
  | glibc | 97668 → 161324 kB | 62.2 MiB | 6.75 → 10.88 ms (1.61 ×) | 12.55 ms | 1149 s | memory check fails |
  | jemalloc (`LD_PRELOAD`) | 95100 → 145416 kB | 49.1 MiB | 6.56 → 8.13 ms (1.24 ×) | 9.23 ms | 680 s | p95 drift check fails |
  | glibc, `MALLOC_ARENA_MAX=2` | 94348 → 135748 kB | 40.4 MiB | 6.97 → 11.02 ms (1.58 ×) | 11.79 ms | 1133 s | p95 drift check fails |

  - All three runs: 0 pipeline drops, 0 late camera frames, and the NFR-LAT-001 check passes. `cam-vision` used about 2000 s (0.28 core) in each run.
  - jemalloc used 41 % less CPU in the `oosst-rt` threads (680 s against 1149 s) and gave the smallest drift. So the allocator changes the speed of the runtime, not only the memory.
  - mimalloc (one 2 h run on 2026-12-08, before `actor-flush-load`): a start value of about twice the glibc value (207344 kB) and a growth of 68.4 MB. jemalloc does not build with MSVC, so Windows needs another choice.
- Memory growth has three parts:
  1. The hub rings fill to their limits. This ends in the 600 s warm-up.
  2. The session state grows with each shot. The kept samples (`shot_points`) were about 14 kB for each shot (12.6 MB at 900 shots); since `shot-work-flat` 3.5 they are 8.4 kB (7.6 MB at 900 shots); the `state` message is bounded since `state-recent-shots` and `state-bounded-lists` (49 kB at 900 shots).
  3. The allocator keeps freed memory. This is the largest part: a jemalloc heap profile on 2026-12-08 gave a live heap growth of only about 2.5 MB in 1000 s.
- p95 drift (cause found on 2026-12-10, fixed by `input-view`: the input loop asked the actor for the whole snapshot each 20 ms and waited for it). The drift was 1.24 × to 1.61 × with each allocator and each runtime worker count (2, 4 or one per core), so neither caused it. The actor work that grows with the session (`shot-work-flat`; `nfr_rel_002_actor_load_at_900_shots`, release build, after `actor-flush-load` and `state-bounded-lists`, p50):

  | Shots | Shot | Write after a change | Periodic write | `publish_state` |
  |---|---|---|---|---|
  | 100 | 1.85 ms | 2.19 ms | 0.75 ms | 0.18 ms |
  | 900 | 28.12 ms | 13.63 ms | 1.18 ms | 1.09 ms |

  `publish_state` still grows because `sync_snapshot` computes the core summary from all shots.
- Nightly runner: the GitHub `ubuntu-22.04` runner has 4 vCPU. The test load (`sim-render`, the simulated camera at 250 fps) uses about 1.5 of them. On the runner the soak gets pipeline drops (46 and 208 in runs 48235679817 and 48325367778) and late camera frames, and the p95 moves between runs by more than the drift limit, in both directions. So the Nightly soak cannot show if the drift is fixed, and its drop check fails from the test load. Owner decision (2026-12-11): the Nightly soak runs at 100 fps, and the 250 fps soak on the idle development host is the release reference (`ci-release-process` task 2.2).
- No decision of the project owner is open for the soak since 2026-12-22. The Nightly runs pass with glibc on the GitHub runners. The p95 drift is fixed on the idle development host (`input-view`). `shot-work-flat` (archived 2026-12-19) met NFR-REL-002: the actor load test and the 2 h soak at 250 fps pass on the idle development host, with glibc.
