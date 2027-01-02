# 19 — Testing and Quality

Earlier prototypes regressed between versions because tests were missing or not built. This document defines the test strategy, the simulator, the golden datasets, the quality gates and the definition of done. **No milestone is complete until its tests pass in CI on Windows and Linux.**

---

## 1. Quality gates (every pull request)

| Gate | Tooling (recommended) | Threshold |
|---|---|---|
| Formatting | `rustfmt`, `prettier` | No diff |
| Lint | `clippy -D warnings`, `eslint` (TypeScript strict) | 0 warnings |
| Unit + property tests | `cargo test`, `vitest` | 100 % pass |
| Golden regression | `cargo xtask golden` | Within tolerances (§3) |
| E2E | Playwright against the station in simulator mode | 100 % pass |
| Dependency and licence audit | `cargo-deny`, `npm audit --omit=dev` | No critical advisories; licences on the allow-list |
| Docs | Spec updated when behaviour changes | Reviewer check |

Other rules:
- The benchmark budget gate does not run on pull requests. It runs in the Nightly workflow (§2.7).
- The CI workflow runs the gates in jobs at the same time (NFR-MAIN-004, change `ci-parallel-jobs`): `checks` (each Rust gate except the tests, the web gates, the audit and the coverage), `rust-tests`, and `e2e` with the station of the job `build`. The required checks `test (ubuntu-22.04)` and `test (windows-latest)` collect the results. They fail when a gate fails or does not run.
- `cargo xtask ci checks` and `cargo xtask ci tests` are the two parts of `cargo xtask ci`.
- The station tests and the browser tests write to `<temp>/oosst-<test>-<id>`. A test keeps its folder, so that the data of a failed test stays. `cargo xtask clean-temp` deletes the entries that did not change for 24 h, and `cargo xtask ci` runs it before the tests.
- Only `main` saves build caches. GitHub keeps 10 GB of caches for the repository, and a pull request can read only its own caches and the caches of its base branch and of `main`.
- The CI job `rust-arm64` runs the two parts of `cargo xtask ci` on a Linux arm64 runner (`ubuntu-24.04-arm`), with the golden replay (NFR-PORT-006, change `raspberry-pi-station`). It does not run the e2e suite.
- `oosst-core` must contain `#![forbid(unsafe_code)]`.
- The code scanning of GitHub (CodeQL, default setup) must have no open alert. Correct the code; do not dismiss an alert for code that can change. The model pack in `.github/codeql/extensions/oosst-rust` tells CodeQL which function checks a client value (`oosst_core::settings::validate::checked`). A parse of a client value without this check stays an alert (NFR-SEC-003, change `typed-request-bodies`).
- `unsafe` in adapters is allowed only in small modules that document their invariants.

## 2. Test pyramid

### 2.1 Unit tests (core)
- Every formula in `07`, `10`, `11` and `09` has a unit test with the **test vectors** from `appendix-b-test-vectors.md`.
- The test name carries the requirement id, for example `fr_sco_003_decimal_score_ar_vectors`.

### 2.2 Property-based tests (core)
| Area | Property |
|---|---|
| Scoring | Score is non-increasing as distance from the centre increases. `floor(decimal) == integer` for all d where both scores are ≥ 1 (and 10.x ↔ 10). Inner ten implies 10. |
| Transforms | orient → inverse-orient is the identity. Roll by φ then −φ is the identity. Zero offset is additive. |
| Interpolation | The position at a sample time equals that sample. Interpolation stays inside the segment. |
| Metrics | Percentages lie in [0, 100], speeds ≥ 0, path length ≥ displacement. Metrics do not change when samples are appended after the window. |
| Session state | For any random sequence of commands (shots, undo, restore, delete, pause, phase changes): totals = sum of valid shots; series numbering is consistent; no shot is accepted while paused. |
| Streams | encode → decode round-trips exactly (bitwise for integers; exact for f32). Chunk boundaries do not change the decoded data. |
| Calibration | Retroactive recalibration followed by its inverse restores the original scores exactly. |

### 2.3 Vision accuracy tests (synthetic images)
These implement the table in `08-vision-pipeline.md` §10.
- The generator renders discs with sub-pixel anti-aliasing (16×16 supersampling), ring lines, holes, noise, blur, gradients and MJPEG compression. The parameters are part of the test case.
- Every detector (D1–D3) and every fusion mode is tested.

### 2.4 Audio tests
- Synthetic clicks, thumps, neighbour shots and noise beds, at 44.1 and 48 kHz (`09-shot-detection-and-av-sync.md` §11).
- Recorded snippet corpus in `testdata/audio/`: dry-fire clicks, air pistol, .22, handling noise and neighbours. Each file has expected decisions. *Not built yet: `testdata/audio/` does not exist (`openspec/GAPS.md`).*

### 2.5 Golden-dataset regression (station level)
See §3.

### 2.6 End-to-end tests (UI + station)
These run Playwright against `oosst-station --simulate <scenario>` with a temporary data directory.

*(2026-12-03, project owner)* CI runs a failed end-to-end test one more time (`retries` in `web/playwright.config.ts`); local runs do not retry. A test that passes only on the retry is "flaky": the report shows it, and it gets an entry in `openspec/GAPS.md`, "Flaky tests". A retry does not change the 100 % pass rule of §1: a test that fails twice fails the gate.

*(2026-12-07, project owner)* The same rule applies to the Rust tests of `cargo xtask ci`: in CI (`CI` set), the failed tests run one more time, by exact name (`xtask/src/test_retry.rs`). `OOSST_TEST_RETRIES` sets another count; local runs do not retry. A test that passes only on the retry is "flaky": the run prints a warning, a GitHub annotation and a line in the job summary, and the test gets an entry in `openspec/GAPS.md`, "Flaky tests". There is no retry when more than 5 tests fail, when a doc test fails, or when the build fails. GitHub runners are slow and shared, so a test with real-time timing can miss its limit once. A retry never changes a limit of a test.

*(2027-01-01, `release-1-0-plan`)* `tools/ci/retries.py [runs] [workflow]` lists the tests that passed only on the retry in the last completed CI runs. It reads the logs with the GitHub CLI. The exit code is 1 when a test needed the retry, and 2 when a log is missing.

*(2026-12-11, `e2e-firefox-webkit`)* Browsers (NFR-PORT-002): the full suite runs on Chromium with the `Desktop Chrome` device (Ubuntu CI job) and on the installed Edge (`OOSST_E2E_CHANNEL=msedge`, Windows CI job). The viewing tests have the tag `@viewing` in their title: the Live view with a simulator session, the trace lifecycle, E2E-01, E2E-02, E2E-03, E2E-12, the Replay view, and the History shot navigation, overlays and trend chart. `OOSST_E2E_BROWSERS=firefox,webkit` replaces the Chromium projects with the projects `firefox-viewing` and `webkit-viewing`. They run only the `@viewing` tests, with the `Desktop Firefox` and `Desktop Safari` devices, one engine after the other. A CI job on Ubuntu runs them. Run them locally:

```
npx --prefix web playwright install firefox webkit
cd web && OOSST_E2E_BROWSERS=firefox,webkit npx playwright test
```

*(2026-12-25, `ci-parallel-jobs`)* `OOSST_E2E_PART` runs one part of the Chromium suite: `shared` is the project `shared-station`, and `alone` is each other project. CI runs the two parts at the same time, each with its own station. `OOSST_E2E_STATION` is the path of a built station; without it, Playwright starts the station with `cargo run`.

*(2026-12-25, `ci-parallel-jobs`)* Each Playwright worker has its own station on the ports from `OOSST_E2E_PORT`, with its own settings and library. The tests of one worker run one after the other and share its station. The number of workers is half of the processors, but at most 6. With a larger `--workers`, workers share stations.

*(2026-12-25, `ci-browser-install`)* `tools/ci/install-browsers.sh` installs the browsers in CI (NFR-MAIN-012). Chromium and Firefox use the libraries of the runner image. WebKit needs 161 MB of apt packages, which come from a cache that only `main` saves.

Playwright WebKit is the WebKit engine, not Safari on iPadOS. So the release checklist (§8) has a manual check on an iPad.

The end-to-end tests must cover:

| ID | Scenario |
|---|---|
| E2E-01 | New session → 10 simulated shots → shot table, scores and totals are correct |
| E2E-02 | **Two clients** (shooter + coach contexts) receive **identical** aim sample sets (same seqs, no gaps) for a 60 s session. This is the regression test for the destructive-drain defect. |
| E2E-03 | Client disconnects for 5 s and reconnects. The trace is complete after recovery (no missing segment). |
| E2E-04 | Undo, restore, delete and promote, with totals and the audit log updated |
| E2E-05 | Pause stops the timer and rejects sounds (reason `paused`) |
| E2E-06 | Calibration nudge, last-shot correction with "current series" scope, MPI zero. Scores are recomputed. |
| E2E-07 | **Every setting**: change it in the UI and verify its effect or its persisted value through the API (§6) |
| E2E-08 | Camera controls: the simulated camera exposes controls of every type. The UI renders them, and set and read-back work. |
| E2E-09 | Match preset: preparation → sighting → match → end; time limits; an out-of-window shot is flagged (`flag`) or counted as 0 (`zero`); 25 m full preset performs the target-swap break |
| E2E-10 | Export `.oosst`, delete the session, import it: identical data (Rust test `crates/oosst-station/tests/session_archive.rs`) |
| E2E-11 | Pairing a coach with a PIN; viewer role cannot run commands |
| E2E-12 | Replay of a shot: progressive trace, ghost, speed change, colour modes |
| E2E-13 | Camera disconnect fault injection: banner shown, auto-recovery, session continues |
| E2E-14 | Neighbour-shot and handling-noise scenario: only own shots accepted, reasons shown |
| E2E-15 | Preview mode: tracking runs and the trace is shown; simulated shots are rejected with reason `preview` |
| E2E-16 | Auto-replay after a shot starts after the configured pause, and is interrupted by a new aiming episode |
| E2E-17 | The trace colour preset "OOSST default" and a custom interval recolour the last second at the shot (visual regression). The "Trace colors" select offers only "OOSST default", the custom intervals and the colour modes (`21` Q-UX-2). |

### 2.7 Soak and performance
- **Soak:** a 2-hour simulated session at 250 fps with two clients connected. Resident memory growth < 50 MB, counted from the end of a 600 s warm-up (`OOSST_SOAK_WARMUP_SECONDS`), when the bounded replay rings of the hub are full (NFR-REL-002, *2026-12-07, project owner*). No dropped frames in track mode. No accumulating latency: p95 at the end ≤ the larger of 1.1 × p95 at 60 s and p95 at 60 s + 1 ms (*2026-12-22, project owner, `soak-drift-floor`*: at a p95 of 2 to 3 ms the samples move by 0.2 to 0.6 ms without a trend).
  - *Frame rate (2026-12-11, project owner, `ci-release-process` task 2.2):* the release reference is the soak at 250 fps on the idle development host (`RELEASING.md`). The Nightly workflow runs the soak at 100 fps (`OOSST_SOAK_FPS=100`), because its 4 vCPU runner cannot render the simulated camera at 250 fps: at 250 fps it had pipeline drops and late camera frames from the test load. The aim latency limit follows the frame rate: 25 ms plus one frame period (NFR-LAT-001).
  - *Windows (`windows-soak`, 2026-12-11):* the Nightly workflow runs the same soak at 100 fps also on `windows-latest` (job `soak-windows`), with the same limits. On Windows the resident memory is the working set (`K32GetProcessMemoryInfo`). The log also shows the private bytes, because memory that the allocator keeps can leave the working set. The station uses the system allocator on Windows (jemalloc does not build with MSVC). The soak stops when it cannot measure the memory or measures 0 kB (A10).
  - The soak needs an idle host. A build, a second soak or the use of the desktop during the run gives pipeline drops and latency peaks that do not come from the station. The soak writes a line at each 30 s sample with a new pipeline drop or late camera frame.
  - On Linux, the soak and the CPU test (`tests/cpu.rs`) print the CPU time and the thread count of each thread name (NFR-PERF-009, docs/14 §3), so a change that moves work between threads is visible.
  - The soak prints the aim latency p95 at the start, each 5 min and at the end, with its three stages (`session.aim_latency_stages_ms`, docs/17): frame time to the end of vision, end of vision to the session actor, and the work in the actor. A stage that grows shows where the latency accumulates.
  - *Frame loop (2026-12-20, project owner, `soak-frame-loop`):* the soak scenario sets `camera.frame_loop` to 1 s of frames (`OOSST_SOAK_FRAME_LOOP`; 0 renders each frame). `OOSST_SOAK_FORMAT` sets the pixel format of the simulated camera, for example `YUYV` for the 100 fps target of NFR-PERF-010; the default is MJPEG. Without the loop, the render workers of the simulated camera used about 2 cores of a Raspberry Pi 4, and the soak measured the simulator, not the station. The loop follows the phase of each shot (§4.4), so the tracker acquires the target before each shot and the session accepts each shot. The acceptance test of NFR-PERF-010 is the real-camera soak `nfr_perf_010_real_camera_soak_has_no_pipeline_drops`: with `OOSST_SOAK_CAMERA` (a device id) and `OOSST_SOAK_CAMERA_MODE` (for example `YUYV 640x480 120`) it runs the same checks with a USB camera and a target in view, and it also checks that the camera rate is not low (FR-CAP-012). Without `OOSST_SOAK_CAMERA` it prints that it did not run.
  - *Clock of the processor (2026-12-25):* on a Raspberry Pi, run the soak with a fixed clock (`scaling_governor` = `performance`), and set `ondemand` again after it. At 60 fps the station uses 0.4 core, so `ondemand` changes the clock between 700 and 1500 MHz. The aim latency follows the clock, and the drift check then compares two different clocks. No limit of the test changes.
  - *Speed of a board (2026-12-31, `board-check`):* `tools/rpi/board-check.py` measures on a new board, for example another Raspberry Pi, each frame rate with a target in view and without one. It needs only Python 3 and the installed OOSST program, and it uses its own data. The table shows the dropped frames, the time for each frame, the p95 of the aim latency, the used cores and the temperature. `--camera` does the same with a USB camera. It is a fast check before the soak and does not replace it: no client is connected, and each measurement takes 60 s.
  - *Sensors (2026-12-25, `sensor-streams`):* `OOSST_SOAK_SENSORS=1` runs the soak with all simulated sensors (§4.6, about 2 000 samples/s), and the first client also reads three sensor channels. The limits do not change, and no sensor queue drops a batch. Compare the aim latency p95 and the drops with a soak without sensors on the same host. It is a variable and not a second test, because the Nightly runs all ignored tests of the file at the same time.
  - *Added 2026-12-20 (`history-write-timing`):* each soak line also shows the largest History write (`history.write_us`) and the largest wait of the actor for a commit (`session.history_wait_us`), in the last 5 s and since start, with their kinds, and the bytes of the last `snapshot_json`. With `OOSST_TEST_STATION_LOG`, the station log goes to that file; the Nightly soak jobs upload it after a failure.
  - *Added 2026-12-21 (`windows-write-cost`):* each soak line also shows the largest value of each write phase in the last 5 s and since start (`history.write_phases_us`), the WAL checkpoints (`history.checkpoints`) and the sizes of the library file and the WAL file. The actor load test `nfr_rel_002_actor_load_at_900_shots` prints the same values at 100, 300, 600 and 900 shots, and the Nightly job `soak-windows` runs it before the soak.
  - *Added 2026-12-21 (`history-write-outbox`):* each soak line also shows the camera samples that were lost before the session actor (`camera.performance.forward_overruns`) and the state of the write outbox (`session.history_outbox`). The integration tests of `tests/slow_commit.rs` hold the write lock of the library from a second connection for 2 s: the aim samples must continue (NFR-LAT-001), and a kill during the commit must lose no published shot (NFR-REL-001).
- **Session day** (NFR-REL-002, *2027-01-01*): `tools/soak/session_day.py <station binary> <new folder> [hours] [port]` does what a user does in a day: 12 sessions one after the other, two targets, two camera rates, and one long pause. The soak has one long session, so it does not see a defect that grows from session to session. The program checks that each simulated own shot is in its session and no other shot is, that the stored session is equal to the live session, that no frame drops, that the memory grows by less than 50 MiB after the warm-up, and that the threads and open files do not grow. Use a release build and an idle host. The release plan asks for 8 hours; 0.1 hours test the program itself.
- **Page day** (NFR-REL-002, *2027-01-02*): `node tools/soak/page_day.mjs <station binary> <new folder> [minutes] [port] [sessions]` looks at the browser in the same way, because a tablet at the lane shows one page for hours. It opens the Live view, the coach view and the History, and runs 15 sessions with the simulated camera. After each session it reads the memory after a garbage collection, the DOM nodes and the event listeners of each page. They must not grow from session to session. First result (16 sessions of 30 s): the nodes and the listeners stay the same in Live and Coach, and the memory grows by 60 KiB for each session. A comparison of two memory pictures shows that this is compiled code and the network log of the test browser.
- **Actor load test** (`nfr_rel_002_actor_load_at_900_shots`, ignored, run it in release on an idle machine): it builds a session to 900 shots and prints the p50 and p95 of each actor step at 100, 300, 600 and 900 shots (camera sample, tick, shot, write after a change, periodic write, `publish_state`), the parts of these steps, and the bytes of the snapshot and of the kept samples. NFR-REL-002 (project owner, 2026-12-19): at 900 shots the p50 of a shot is at most 2 ms and the p50 of the actor work of a write after a change is at most 15 ms; the test asserts these two limits. The p50 of each other step is at most 2 × its p50 at 100 shots. The actor work of a write is its start step and its end step (ADR-025), each with its own clock. The wait for the History writer is not in it, because the actor takes camera samples during this wait (`actor-load-own-work`, project owner, 2026-12-22). The test prints the time of the whole write and of its phases, which include the disk sync, without a limit. The work that does not run in the actor (the metrics patch in the blocking pool) is printed separately.
- **Benchmarks** (criterion): luma extraction, D1, D2, D3, the full cascade, stream encoding, the sensor clock model, and scoring of 10⁶ shots. There is no audio onset benchmark.
  - `cargo bench -p oosst-core --bench vision` (luma extraction for every uncompressed format and MJPEG decode, D1, D2, D3, every fusion mode, tracker per frame) and `--bench scoring` (10⁶ shots, `aim.v1` chunk encode/decode). `--bench metrics` measures the metrics of one shot on a trace of 2 s and of 60 s, the live metrics of a trace of 60 s, the centre metrics and the statistics of a session of 1000 shots (NFR-PERF-014). `--bench sensor` measures one second of an IMU with 1000 samples/s in the clock model (FR-SEN-003). The vision inputs are rendered by `vision::synth` with fixed seeds at the `08` §9 resolution (640×480, base case r = 50 px) and are shared by all bench binaries (`benches/common`).
- **Budget gate** (`08` §9, NFR-PERF-002, `20` M2): `cargo xtask bench` runs `benches/budgets.rs` in release and fails if any stage is over budget.
  - **Stages**, timed per call with a monotonic clock: luma extraction (MJPEG q80 decode, and the uncompressed formats, against the luma budget); track-mode detection (default cascade D1 → D2 on the tracker's ROI with a prediction and a locked scale); acquire-mode detection (cascade on the full frame, and the D3-fallback path with D1 finding nothing, both against the acquire budget); gating + prediction + transform (`Tracker::process` with a stub detector); end-to-end per frame in track mode (MJPEG decode + `Tracker::process` with the cascade). Track-mode inputs are a 64-frame closed path at ≈ 3 px/frame, so the tracker stays locked; the run asserts that fewer than 5 % of its frames were acquires.
  - **Percentiles:** each stage collects ≥ 1000 samples (≥ 300 for the slowest) over 10 rounds after one discarded warm-up round; p50 and p95 are nearest-rank percentiles.
  - **Calibration factor:** a fixed CPU kernel, independent of the code under test (3×3 box filter, histogram and square-root sum over a fixed 640×480 LCG image), runs 20 times at the start of every round, interleaved with the stages; t_calib is its median. Budgets are multiplied by f = t_calib / T_ref, where T_ref is the kernel's time on the reference laptop (docs/21 A-PERF-1; currently an estimate). Because the kernel shares the machine's state with the stages, f also absorbs frequency scaling, core type and background load: on the development machine the stage/kernel ratios stayed within ±15 % while t_calib varied by 3×. The kernel must never change; if it does, T_ref must be measured again.
  - **Margin:** the p50 check allows 15 % above the scaled budget (`P50_MARGIN_PERCENT` in `xtask/src/bench.rs`); the p95 check allows no margin. The ratio of a stage to the kernel changes with the CPU type, not only with the speed: `track_detection` was 0.96 to 0.98 of its scaled budget on an AMD EPYC 7763 and 1.12 to 1.14 on an AMD EPYC 9V45. So a single factor cannot make the budgets exact on each CPU. The margin covers this spread; a slower stage still fails on each runner type.
  - **Options:** `OOSST_BENCH_FACTOR` (fixed factor), `OOSST_BENCH_REF_CALIB_US` (T_ref), `OOSST_BENCH_ROUNDS`, `OOSST_BENCH_CPU` (pin to one CPU with `taskset`; recommended on hybrid CPUs). The JSON report is written to `target/oosst-bench/budgets.json`.
  - **CI:** the gate is not part of `cargo xtask ci`, because per-call timing on shared runners is noisy. The Nightly workflow runs it. Run it also on demand and before a milestone closes, on an otherwise idle machine, pinned to one performance core.

### 2.8 Native-versus-WASM cross-check (NFR-MAIN-006, M2)
- The corpus `crates/oosst-wasm/src/crosscheck.rs` sends fixed, seeded inputs through the core. It covers luma extraction, the synthetic generator, D1, D2, D3, the fusion modes, the tracker, scoring on all bundled targets, the metrics, the session statistics and the `aim.v1` encoding.
- Each section hashes the exact output bits (FNV-1a, 64 bit).
- With the `crosscheck` feature, the `oosst-wasm` build script runs the corpus natively and stores the digests.
- `cargo xtask crosscheck` builds the release wasm32 package with `wasm-pack` and runs it under Node.js. The check fails when one section digest differs.
- `cargo xtask ci` runs the check when `wasm-pack` and `node` are installed. Otherwise it prints that it skipped the check.
- The check needs no stored golden digests, so a change of core behaviour does not need an approval step.

### 2.9 Random commands (NFR-REL-001, FR-SES-005, FR-SES-009)
- *Added 2026-12-31.* `crates/oosst-station/tests/random_commands.rs` sends random commands to a simulator station: shots, changes of shots, corrections, phases, discard and undo, and changes of an ended session. At some steps it kills the station and starts it again.
- After the commands, the totals must agree with the shots, and the library with the live state. After a kill, the library must have each change that the station confirmed. A recompute and a refused command must change nothing.
- `cargo test` runs one fixed seed for 10 s. The Nightly runs the ignored test for 5 min with a new seed each day.
- A failure prints the seed and the last commands. The time of a shot depends on the clock, so the same seed gives nearly the same commands, not the same ones. To look for the failure again: `OOSST_RANDOM_SEED=<seed> OOSST_RANDOM_SECONDS=60 cargo test -p oosst-station --test random_commands -- --ignored --nocapture`.
- *Added 2027-01-01 (NFR-REL-015, NFR-SEC-003).* `tools/random/run.mjs` sends random input to a release build: wrong requests, wrong live messages, session files with extreme numbers, clicks of one and of three browsers, clicks on the hub page, the tries of a viewer and a coach, a hub with three lanes that stop at random moments, and (*2027-01-02*) faults of the camera and of the microphone during sessions with a simulated shooter, and sessions in random scenes (target, size in the picture, light, noise, blur, camera mode, shooter, recoil and sound), and the calibration wizard with a random camera mount (rotation, mirror, roll, scale and video delay), random allowed values of the settings during sessions, and correct commands on the shots of live and of stored sessions with SIGKILL (the totals, the library and the History must agree). [`tools/random/README.md`](../../tools/random/README.md) tells the kinds, the defects and the folder of the logs. The Nightly job `random-tests` runs each kind for 5 min with the run number as the seed, on Ubuntu and (*2027-01-02*) on Windows. Windows does not run the kinds with a browser. There an answer may take 10 s, because the runner is slow and shared; a local run has a limit of 3 s. Run one kind: `node tools/random/run.mjs ui3 --seed 7 --seconds 60`.

### 2.10 Upgrade from each release (NFR-DATA-001, NFR-DATA-002)
`crates/oosst-station/tests/release_upgrade.rs` proves that a user of each published release can install the current version and keeps the data and the settings. *(2027-01-01, `release-upgrade-fixtures`)*

`testdata/releases/<version>/` has the files that the released program wrote: the library, the settings file and a session file. `expected.json` has the facts that the same program read from these files over the REST API. `tools/release-fixture/make_fixture.py <version>` makes the folder: it downloads the release, starts it with the simulator and empty folders, and makes the data of a user. The user has a shooter, two equipment profiles, a custom target, a custom preset, a zero, and two sessions with a note, a corrected, a deleted and an excluded shot. The script also changes each setting that is safe to change. A fixture of a release does not change after its commit.

For each release, the test starts the current station with a copy of the files and compares each fact:
- Each setting of the user has its value, also with a new name or a new unit, and each other setting has the current default. The test has a list of the retired settings, with the reason.
- The recorded data, the scores, the texts, the equipment and the calibration versions are equal. A recompute after an upgrade (FR-SCO-009) calculates a position again from the raw detection, so a position can differ by 0.00005 mm. It calculates the shot metrics with the current formulas, so the test checks only that each metric is there.
- A second start makes no migration and changes no file. The first change of a setting keeps all other settings.
- A new station imports the session file.

The test fails when a release of `CHANGELOG.md` has no folder. The newest version needs its folder as soon as `changelog.d/` has a fragment, so the pull request of a release passes without it.

In simulator mode, the station does not write the camera settings file. `station-settings.v1.json` is the answer of the released station to `GET /api/v1/settings`, which has the same format. A unit test loads it. The values of a real camera are not in a fixture.

## 3. Golden datasets

### 3.1 Format
```
testdata/golden/<name>/
  manifest.json      ← device info, format, fps, target, calibration, scenario notes, licence
  frames.raw.zst     ← zstd stream of little-endian records {i64 t_us, u64 seq, u32 w, u32 h, u8 fmt, u32 exposure_us, u32 len, u8[len] bytes}
                       fmt: 0 GREY8, 1 Y16, 2 YUYV, 3 UYVY, 4 NV12, 5 I420, 6 MJPEG (bytes as captured)
  audio.flac         ← mono, with sample-accurate start time t_us in the manifest
  expected.json      ← expected shots (t_shot, x, y, score_tenths, decisions of sound events), episode list,
                       summary metrics, plus tolerances
```

### 3.2 Creation
- `oosst-station record-raw --out <dir> --duration <s>` records raw frames and audio from real devices, together with all device and settings info. It refuses a folder that has a file of a dataset (*2026-12-31*, `record-raw-keeps-data`): nobody can record the same shots again.
- `oosst-station replay <dir> --emit expected.json` produces outputs. A human reviews them in the Replay UI, which can load raw datasets, and approves them. This is *approval testing*.
- Synthetic datasets are produced by the simulator with a fixed seed. Their expected values come from the scenario ground truth, not from the implementation.
- *Implementation (2026-11-24, FR-DATA-009):* `record-raw --out <dir> --duration <s> [--target <id>] [--simulate <scenario>]` starts a camera session and records through bounded taps of the vision and audio workers; `manifest.json` has `complete: false` when a tap dropped data or the audio input lost samples; silence takes the place of the lost samples (*added 2026-12-31*). With `--simulate` it also writes `truth.json` from the scenario ground truth and keeps the scenario in the manifest. `replay <dir> --emit <file>` plays the folder through the simulated devices in real time and writes the shots and the sound decisions on the dataset clock. `cargo xtask golden` replays each `testdata/golden/<name>` and compares with `expected.json` (`oosst_core::dataset::compare`); `cargo xtask ci` runs it. The recorder moves the frame times from the camera pipeline clock and the audio start from the audio service clock to the session clock, so a replay of a synthetic recording matches its ground truth within the §3.3 tolerances.
- *Replay determinism (2026-12-03, FR-DATA-009, change `replay-determinism`):* the result of a replay depends only on the dataset, not on the CPU load.
  - The replay is lossless. The dataset camera and the dataset microphone wait for space in the pipeline queues; live capture and the simulator keep drop-oldest (A4). A frame keeps its dataset time when the pipeline is late.
  - The timeouts run on the data clock: the newest processed frame time, never after the wall clock. This applies to the shot decision timeout (docs/09 §5.2), the session actor clock (episode stall, post-shot end, trace gate) and the stall check of the input loop. After the last frame of the dataset, the wall clock applies.
  - The frames wait for the audio (2026-12-23, change `replay-first-shot`): the dataset camera does not deliver a frame that is more than 1 s after the time up to which each sound has its decision. Without this limit, a late audio thread found no frames for its first shot, because the frame history holds 512 frames. The audio watchdog does not apply to the dataset microphone.
  - The end follows the data: the last frame is processed, the audio up to 2.5 s after it is handled, and no decision waits. A sound that the shot decider took waits until its decision is complete. A safety limit of 10 × the dataset duration plus 30 s fails the replay, and the error tells what is left.
  - The dataset camera starts with the first frame of the dataset (2026-12-26, change `replay-slow-disk`). The time that the station needs to start has no effect.
  - The session actor waits for each write to the library (A15). The interval of the periodic writes starts at the end of a write (2026-12-26, change `replay-slow-disk`). So the actor runs commands between two writes also when a write is longer than the interval.
  - The vision thread waits for the input loop (2026-12-31, change `replay-waits-for-input`). The input loop can wait for the session actor, and the session actor can wait for a slow disk. When 256 samples (half of the frame history) wait for the input loop of a session, the vision thread of a lossless source waits. So the history overwrites no sample that the input loop did not read. Live capture never waits (A4).
  - `replay` writes one line with the counts: skipped frames (frames of the dataset that the camera pipeline did not get, since 2026-12-26), dropped frames, dropped audio samples, dropped audio periods, cursor jumps (camera samples that the input loop did not forward) and timeout decisions. It exits with an error when one of the first five is not 0. Timeout decisions alone are not an error, because a real recording can have a gap.
  - The settings and the library of the user have no effect (2026-12-23, change `dataset-run-isolation`): a replay uses the default settings and a temporary library (docs/16 §2).
  - Test hook: `OOSST_REPLAY_VISION_DELAY_US=<µs>` makes the vision thread of a replay sleep for that time per frame. The station reads it once when `replay` starts. It is not a setting. `fr_data_009_replay_with_a_slow_pipeline_gives_the_same_decisions` replays with 30 ms per frame and compares with a replay without the delay.
  - Test hook: `OOSST_REPLAY_AUDIO_DELAY_US=<µs>` makes the dataset microphone wait once for that time at the start of the playback. `fr_data_009_replay_with_late_audio_gives_the_same_decisions` replays the golden dataset with 6 s.
- *Lossless simulated recording (2026-12-11, FR-DATA-009, change `lossless-record-simulator`):* the dataset of `record-raw --simulate` does not depend on the CPU load.
  - `record-raw --simulate` loads the scenario in record mode. A live session with the simulator and `replay` do not use the record mode.
  - In record mode the simulated camera does not skip a late frame. It delivers each frame of the scenario in order, and a late frame keeps its scenario time as the arrival time. The scenario faults (`camera.drop_probability`, jitter, disconnects) do not change.
  - The capture loop waits for space in the hand-off queue, and the simulated microphone waits for space in the sample ring, as for the dataset devices of a replay.
  - The simulated microphone is paced by the camera clock: it does not deliver a period that starts after the newest frame that the simulated camera delivered. So the audio does not run ahead of the frames when the vision thread is slow. When no camera runs, the microphone runs in real time. The audio watchdog does not apply to the simulated microphone in record mode.
  - The recorder taps wait for the writer in steps of 1 ms instead of dropping the oldest entry. They count the waits. The writer closes the taps when it stops, so a stop ends each wait.
  - The recording has one time window for the frames and the audio (2026-12-23, design D8): each stream starts with its first item at or after the start, which is after the first processed frame, and has the full duration. So a 15 s recording at 100 fps always has 1501 frames and 720 000 audio samples. The writer stops when both streams are complete.
  - A safety limit of 10 × the duration plus 30 s ends the recording with `complete: false` and `notes` `safety_limit` in the manifest. `record-raw` then exits with an error.
  - The console line of `record-raw` has the late frames of the simulated camera and the tap waits.
  - The test hook `OOSST_REPLAY_VISION_DELAY_US` also applies to `record-raw --simulate`. `fr_data_009_simulated_recording_with_a_slow_pipeline_loses_no_data` (`crates/oosst-station/tests/record_raw.rs`) records with 30 ms per frame and replays the dataset against `truth.json`.

- *Camera images of a user (2026-12-29, FR-DATA-011, change `camera-images`):* the owner records the images in the running station with **Diagnostics → Camera images**. A defect of the detection on a computer that the developer does not have needs these images.
  - The recording uses the same tap of the vision thread as `record-raw`. The tap drops the oldest frame and counts it when the disk is slow, so the pipeline does not wait (A4).
  - A recording has 10 s. It ends earlier when the frames have 256 MB, and `notes` of the manifest is then `size_limit`. This limit also limits the memory, because the queue holds only frames of the recording.
  - The file is a `tar` file with the dataset files and `diagnostics.json` (the diagnostics bundle with the settings). To use it: `mkdir data && tar -xf oosst-camera-images.tar -C data`, then `check-images data` or `replay data --emit out.json`.
  - It has no sound, because a microphone records speech. `audio.flac` has 0.1 s of silence, because `replay` needs the file. `licence` of the manifest is empty: the user gives the images for a defect, not for `testdata/golden`.
  - The file is in the folder `camera-images` beside the library. The station keeps one file and deletes it at its next start.

- *Check of the images (2026-12-29, FR-DATA-012, change `check-images`):* `oosst-station check-images <dir> [--out <dir>]` runs the decoder, the detectors and the tracker of the camera pipeline on the frames of a dataset.
  - It uses the settings and the scale of `diagnostics.json`. Without this file, it uses the default settings and the scale of the calibration in `manifest.json`. `replay` always uses the default settings and needs a scale, so it does not show why a camera without a calibration misses the target.
  - The report has the light of the image, the number of frames with the target, the radius, and each time without the target with its reasons: `no disc`, `wrong radius`, `low confidence`, `jump`, `spike` or `damaged`.
  - `--out` writes `frames.csv` with one row for each frame, and the first image of each time without the target as a `.pgm` file (20 at most).
  - The command starts no station and does not read or change the settings and the library of the user.

### 3.3 Tolerances (defaults)
| Quantity | Tolerance |
|---|---|
| Shot time | ±0.5 ms |
| Shot position | ±0.05 nominal mm (synthetic), ±0.1 mm (real data, regression only) |
| Decimal score | Exact (if the position is within tolerance and not on a 0.1 boundary) |
| Sound decisions | Exact |
| Per-shot metrics | ±1 % relative or ±0.1 absolute |

### 3.4 Minimum set before release 1.0
1. Synthetic: steady hold, 10 shots, AP target, 100 fps MJPEG. *Exists:* `synthetic_ap10_steady` (4 shots in 20 s, GREY without sensor noise, so that the file is small).
2. Synthetic: partial-circle edge cases and spikes. *Exists (2026-12-23):* `synthetic_ap10_edge` (4 shots in 24 s, YUYV 320×240). The lower part of the black is outside the frame at each shot (32 to 39 mm from the centre). 1 % of the frames are lost, and four frames are spikes, one of them the nearest frame to a shot.
3. Synthetic: neighbour shots and handling noise. *Exists (2026-12-23):* `synthetic_ap10_neighbour` (5 shots in 30 s, GREY 320×240). Two neighbour shots are rejected as `relative_level` and `not_aiming`, and three handling noises as `rise`, one of them while the shooter aims.
4. Real: dry-fire AP at 5 m with a scaled target, 20 shots, 100 fps.
5. Real: dry-fire AR, 20 shots.
6. Real: live air pistol, 10 shots.
7. Real: live .22 pistol at 25 m, 10 shots (recoil).
8. Real: poor lighting and auto-exposure-priority off, to check drops.

The scenarios of the synthetic datasets are `testdata/scenarios/golden_ap10_*.json`. The shots of `synthetic_ap10_edge` and `synthetic_ap10_neighbour` agree with the ground truth of the scenario within 0.1 ms and 0.02 mm, with the same score. Items 4 to 8 need real devices.

## 4. Simulator

The simulator is a station device, not a test-only mock. Developers, CI and demos all use it.

### 4.1 Scenario file (JSON)
```json
{
  "seed": 42, "duration_s": 300, "fps": 100, "format": "MJPEG", "resolution": [640, 480],
  "target_id": "issf_10m_air_pistol", "px_per_mm": 1.7, "orientation": {"rotate": 180},
  "lighting": {"paper": 200, "black": 25, "gradient": 20, "noise_sigma": 3},
  "exposure_us": 1500, "mjpeg_quality": 80,
  "shooter": {"skill": "national", "hold_sigma_mm": 4.0, "tremor_hz": 9.5, "tremor_mm": 0.15,
              "pulse_mm": 0.3, "breath_mm": 3.0, "flinch_mm": 0.8, "aim_time_s": [4, 9]},
  "shots": {"count": 20, "fire_mode": "air", "recoil": false},
  "audio": {"rate": 48000, "click_db": -12, "noise_db": -60, "av_offset_ms": 14.0},
  "events": [{"t_s": 35.2, "type": "neighbour_shot", "db": -30},
             {"t_s": 60.0, "type": "handling_noise"},
             {"t_s": 120.0, "type": "camera_disconnect", "duration_s": 3}]
}
```

### 4.2 Aim trajectory model
Each shot cycle consists of:
1. **Off-target** (reload, 3–8 s, target invisible).
2. **Approach** (1–2 s, from outside the frame to the centre, ease-out).
3. **Hold.** The position is the sum of these components:
   - Ornstein–Uhlenbeck drift: θ = 0.8 s⁻¹, with σ chosen so the stationary SD equals `hold_sigma_mm`.
   - Physiological tremor: `tremor_mm` × sin(2π·f·t + φ), f ∈ `tremor_hz` ± 1.
   - Pulse: `pulse_mm` along a fixed random direction, at the heart rate (60–90 bpm).
   - Breathing drift: vertical, at 0.25 Hz, decreasing during the breath hold.
   - Occasional corrections (step-like, 0.2 s).
4. **Shot** at a time drawn from `aim_time_s`. A flinch is a displacement over [−30, +30] ms around the shot, with magnitude `flinch_mm` in a random direction.
5. **Follow-through** for 1.5 s. In **recoil mode** the muzzle flips upward by 300–1500 nominal mm within 20–40 ms (10–40 m/s; the target usually leaves the frame), then returns over 300–600 ms. This stresses gating, G7 and re-acquisition realistically.

The ground truth (exact aim position at every µs and the exact shot time) is exported for tests.

Implementation details (`oosst_core::simulator::trajectory`, docs/21 Q-SIM-1):
- The OU drift is sampled at 20 Hz and interpolated with a Catmull–Rom cubic, so the drift is smooth at the frame scale.
- A correction pulls the drift half way back to the hold centre over 0.2 s. Corrections start in the hold at a mean rate `shooter.corrections_per_s`, and not in the last 300 ms before the shot.
- Breathing decays during the hold with τ = 1 s. The pulse rate is 60–90 bpm per cycle.
- The flinch is a raised-cosine step from 0 at −30 ms to `flinch_mm` at +30 ms, so the shot position contains half of it.
- At the start of the off-target time, the aim lifts to the park point in 0.6 s. The park point is outside the camera frame.

#### 4.2.1 Built-in live simulator (no scenario file)
Simulator sessions without a scenario file use a built-in deterministic shooter (`oosst_core::simulator`). The aim is a **pure function of session time** so manual shots, automatic shots and replays read the same trajectory, and every per-cycle variation is drawn from a ChaCha8 stream keyed by the cycle index (A15).
- **Cycle:** a fixed 11 s; session time 0 lies inside cycle 0's approach with the aim already on the canvas, so a manual shot right after start has a trace.
- **Parked:** directly above the target at 1.75 outer-ring radii, outside the trace canvas half extent (800/520 ≈ 1.54 outer radii) for every built-in target.
- **Approach:** 2.1–2.5 s, lowered from above onto a per-cycle hold centre with a fast-then-settling ease and a small lateral bow.
- **Hold:** wobble is a sum of five incommensurate sinusoids per axis (0.13–6.1 Hz, the slowest acting as drift) with per-cycle phases; its amplitude starts 1.8–2.6× higher and settles with τ = 0.5–0.9 s. A per-cycle skill factor (0.65–1.35) scales the hold-centre offset (σ = 0.6 w per axis) and the wobble (σ = 0.65 w per axis), where w is the ring width (10-ring to 9-ring radius step). The OU/pulse/breathing components above remain for the scenario-driven model.
- **Shot:** planned 1.4–2.8 s after the approach ends. The station fires the automatic shot at exactly that time if the trace gate accepts it; a refused attempt (manual shot already taken in that trace, or a re-arm time longer than the simulated exit) is skipped and counted, not retried.
- **Follow-through:** 1.6 s on target with a small upward recoil kick (0.4–0.8 w, peak after 0.1 s) that settles back.
- **Lift:** 1.8–2.2 s back to the park point; the aim stays continuously off the canvas for at least 2 s between shots, above the default `trace.outside_hold_ms` of 1.5 s.
- **Expected scores (10 m air pistol and air rifle):** mean ≈ 9.8 decimal, about 45 % tens with regular 10.5+, about 98 % 8–10 and rare 7s (test `fr_sim_001_shot_scores_look_like_a_trained_shooter`).

### 4.3 Frame and audio synthesis
- **Frames:** anti-aliased disc of the target's black area with white ring lines and numbers. Lighting gradient, Gaussian noise, motion blur integrated over the exposure, optional MJPEG compression, frame drops (probability) and timestamp jitter (σ).
- **Audio:** the shot click is a 0.5 ms impulse plus a band-limited decaying noise burst (τ = 8 ms). Handling noise is a low-frequency thump plus rustle. Neighbour shots are attenuated with a different spectral tilt. The background is pink noise. A/V offset injection is supported.
  - The dry-fire click (`fire_mode: dry`) is a 3 kHz tone burst with a 0.1 ms rise (`audio::synth::click`). Air and cartridge shots use the shot click above.
  - The own-shot sound starts at `t_shot − audio.av_offset_ms` (`09` §6.1). The delay of each fire kind is 0.
  - *Changed 2026-12-17 (change `simple-shot-trigger`):* `shots.fire_mode` selects the synthetic sound only. The station labels each candidate live or dry from the taught fingerprints (`09` §5.1b), and without a fingerprint each shot is `live` (`shot.untaught_fire_kind`). A test that needs dry shots teaches a dry fingerprint or sets `shot.untaught_fire_kind` to `dry`. The golden dataset is a dry scenario without a fingerprint, so its shots are live and use `shot.delay_us.live`; its result does not change.
  - Seeds (A15, FR-SIM-003). The noise of a neighbour shot and the rustle of handling noise use a seed from the scenario seed and a variant. A sound event of the scenario file uses its onset time in µs as the variant. An injected event (`POST /api/v1/simulator/events`) uses `0x5EED1A1E` XOR its ordinal. The ordinal is the 0-based position of the event in the injected events, and each injected event, also a fault, takes one. Thus the n-th injected sound has the same samples in each run, and the time of the request does not change it.

### 4.4 Scenario file reference (FR-SIM-001, FR-CAP-011)
The §4.1 fields are required, except where a default is given. Unknown fields are errors (A10). The fields below are extensions with defaults (docs/21 Q-SIM-1).

| Field | Default | Meaning |
|---|---|---|
| `name` | `""` | Informative name |
| `format` | — | `MJPEG`, `GREY`, `Y16`, `YUYV`, `UYVY`, `NV12` or `I420` |
| `orientation.rotate` | `0` | 0, 90, 180 or 270: the clockwise `orientation.rotate` setting that makes the frames upright (docs/10 §3, docs/21 Q-SIM-2) |
| `orientation.mirror_h`, `orientation.mirror_v` | `false` | The mirror settings that make the frames upright |
| `lighting.blur_sigma` | `1.0` | Optical blur, px |
| `camera.drop_probability` | `0` | Probability of a driver frame drop (the sequence number jumps) |
| `camera.jitter_us` | `0` | σ of the frame timestamp error, µs |
| `camera.ring_lines`, `camera.ring_line_mm` | `true`, `0.2` | White ring lines inside the black area |
| `camera.ring_numbers` | `true` | Draw the ring numbers when the target has `labels.numbers` (docs/07 §3): scores 1 to 8, in the middle of each ring band, on the four axes, with a height of half the band width. A number has the opposite colour of its background. |
| `camera.roll_deg` | `0` | Camera roll φ, degrees, counter-clockwise positive, in [−45, 45] (docs/10 §4.5). The ground truth exports it. |
| `camera.usb_speed_mbps` | `0` | USB link speed of the simulated camera, Mbit/s. 0: no bandwidth limit. With a speed, a mode above the USB budget does not start (FR-CAP-002, docs/21 Q-CAP-2) |
| `camera.frame_loop` | `0` | Frames of the frame loop of a load test, at most 1000 (`soak-frame-loop`). 0: no loop. With n frames, the camera plays the n frames from the hold start of the first shot in the hold and the follow-through of each shot, and frame 0 (no target in the frame) in the other phases. It renders each of these frames once, before its first frame, and keeps them in memory also when it opens again (`thread-priority` design D5), so use n below the hold time × fps. The ground truth does not describe these frames. |
| `camera.answer_ms` | `0` | Time of each answer of the device, ms, at most 60 000: the camera list, the modes, a read or a write of the controls, and a test frame. The frames of a running capture are not delayed. It shows that a slow camera does not stop the station (NFR-REL-008) |
| `camera.spikes` | `[]` | List of `{t_s, dx_mm, dy_mm}`: in the one frame nearest to `t_s`, the target is at the place of an aim that is `dx_mm`, `dy_mm` away. The frame before and the frame after it are correct. The ground truth keeps the true aim (`08` §6.2). |
| `camera.calibrated` | `true` | The station starts with the exact calibration of the scenario geometry for the simulated camera. `false`: the camera has no scale for the target, as on a new station (FR-CAL-007). |
| `shooter.off_target_s`, `shooter.approach_s` | `[3, 8]`, `[1, 2]` | Phase durations, s (§4.2) |
| `shooter.follow_through_s` | `1.5` | Follow-through, s |
| `shooter.mpi_mm` | `[0, 0]` | Hold centre, mm |
| `shooter.corrections_per_s` | `0.3` | Mean rate of step corrections |
| `shots.count`, `shots.fire_mode`, `shots.recoil` | `10`, `dry`, `false` | Planned shots. A shot after `duration_s` is not planned. `shots.fire_mode` selects the synthetic sound (§4.3), not the label of the shot. |
| `shots.holes`, `shots.hole_offset_mm` | `false`, `[0, 0]` | `true` draws a hole of the projectile diameter for each shot, from the shot time (FR-CAL-013). It is light in the black and dark on the paper. The offset is hole − true aim: the zero error of the simulated gun. |
| `audio.drift_ppm` | `0` | Sample-clock error against the host clock |
| `script` | none | A scripted path in place of the shooter model: `path` is a list of `{t_s, x_mm, y_mm}` waypoints of the true aim, with a raised-cosine ease between them. `shots` is a list of `{t_s, jolt_mm, jolt_delay_ms}`. A shot with `jolt_mm` is a tap: the aim moves by the offset at a constant speed in 10 ms and returns in 100 ms. The jolt starts `jolt_delay_ms` (default 0, range ±100) after the shot time; a tap scenario uses it for the jitter of the video delay. `shots.count` must equal the number of script shots. The aim is always in the hold phase. |

Event types (`t_s` and the listed fields):
- `neighbour_shot` (`db`): a neighbour shot with peak `db` dBFS.
- `handling_noise` (`db`, default −20): a thump plus rustle.
- `camera_disconnect` (`duration_s`): the camera delivers no frames and cannot be opened.
- `audio_dropout` (`duration_s`): the microphone samples are lost. A dropout longer than the microphone watchdog is a microphone loss (docs/21 Q-CAP-4).
- `microphone_disconnect` (`duration_s`): the open microphone input stops with an error, and the input cannot be opened until the window ends.
- `clock_jump` (`jump_ms`): the host timestamps of the audio periods jump.
- `sensor_disconnect` (`duration_s`, `sensor`), `sensor_drop` (`duration_s`, `sensor`) and `sensor_clock_jump` (`jump_ms`, `sensor`): the faults of the simulated sensors (§4.6). Without `sensor`, the fault acts on all sensors.

The bundled scenarios are in `testdata/scenarios/`: `basic_ap10.json` (§4.1 example), `accuracy_ap10.json` (ground-truth accuracy test), `e2e_disconnect.json` (E2E-13) and `e2e_devices.json` (E2E-08 and the device tests: 100 fps GREY 160×120 on a simulated USB 1.1 link). The calibration scenarios use a `script`: `cal_right_up.json` (orientation step: right, then up), `cal_scale_lock.json` (scale-lock step: steady aim at 2.0 px/mm), `cal_sweep_horizontal.json` and `cal_sweep_vertical.json` (roll step, 7° camera roll), `cal_taps.json` (tap test: 6 taps, sound 12 ms before the video), `cal_taps_8.json` (tap test with 8 taps) and `cal_shots.json` (MPI zero, AT-CAL-06 shots). Other scenarios: `e2e_neighbour_handling.json` (E2E-14), `golden_ap10_*.json` (the golden datasets, §3.4) and `sensors_ap10.json` (§4.6).

### 4.5 Simulator devices in the station
- `oosst-station --simulate <scenario.json>` replaces the real camera and microphone with the simulated devices. Only these two devices are listed. The station selects the simulated camera, sets the scenario mode and installs the exact calibration of the scenario geometry (scale `px_per_mm`, zero 0). It starts the simulated microphone. In this mode the camera settings are not saved (docs/21 Q-SIM-3).
- The devices deliver data at the capture boundary (docs/18 §2): the simulated camera implements the camera `FrameSource`, and the simulated microphone gives PCM periods to the same capture sink as the native callback. Frame decode, the detection cascade, the tracker, the calibration transform, the audio DSP and onset, the gates, the shot decision, the session actor, storage and the stream hub run unchanged.
- Clock: scenario time 0 is the instant when the station loads the scenario. A frame gets the instant of its mid-exposure time. An audio period gets the instant of its first sample.
- Frame rendering (2026-12-03, FR-CAP-011): 2 to 4 worker threads render and encode the frames of the next indices ahead of their time. The sensor thread keeps the frame clock, the faults and the skip rule of a late camera (more than 3 frames late). One thread needs about 6.7 ms for a 640×480 MJPEG frame, so without the workers the camera skipped 42 % of the frames at 250 fps. A frame is a pure function of the trajectory, the frame time and the index, so the bytes do not change; a new script origin or a new rate step clears the frames rendered ahead. Each worker thread keeps its render buffers (`RenderScratch`) from one frame to the next, so a frame does not allocate a new 640×480 plane of about 2.5 MB (NFR-REL-002).
- A scripted path (`script`) runs on session time. When a session starts, script time 0 moves to session time 0. The scripted shots and their sounds move with it, and the ground truth gives them on scenario time. Before the first session, script time is scenario time. A wizard start without a session creates the session, so the script starts with the wizard, and a slow station start does not change a test.
- Render cost (2027-01-01, `gap-simulator-load`, FR-SIM-001): the renderer needs about 1 ms of processor time for a 640×480 frame, before about 5 ms (mean of the first 24 s of `accuracy_ap10.json`, dev profile, busy development host). Under load the workers were the largest part of the processor time of a simulated session, and the camera skipped frames. The module `simulator::disk` finds the coverage of the disk from squared distances, and only for the lines near a pixel. The background and the blur go row by row, so the compiler can use vector instructions. The frames are bit-equal: `fr_sim_001_the_frames_are_the_frames_of_version_0_10_0` checks the hash of frames of the former renderer, and `fr_sim_001_the_disk_coverage_is_bit_equal_to_the_test_renderer` compares with `vision::synth`.
- A camera session with the simulated camera is a normal `camera` session. The `simulator` input mode (§4.2.1) stays available for UI work without the pipeline.
- `GET /api/v1/simulator`, `GET /api/v1/simulator/truth` and `POST /api/v1/simulator/events` give the status, the ground truth (`oosst.sim.truth.v1`) and run-time event injection (`17` §4.1).
- Dev-mode simulator controls (FR-SIM-003, 2026-11-19). Dev mode is a station with simulated devices (`--simulate`). The Diagnostics view then shows the section "Simulator controls" to a client that can send the `sim.*` commands (the `owner`, `17` §3.7). A viewer, a coach and a station with native devices see no controls. The section has one control for each event of §4.4: camera disconnect, microphone disconnect and audio dropout (duration in s), clock jump (jump in ms), neighbour shot and handling noise (peak in dBFS). Each control has a number field with a first value (3 s, 3 s, 0.5 s, 50 ms, −26 dBFS and −20 dBFS) and the button Inject. Inject posts the event with `t_s` 0.2 s to `POST /api/v1/simulator/events`. The section shows the scenario time of the stored event, or the station message of a refused event. The station validates the values with the core scenario rules; the UI does not repeat the ranges. The section also shows the state that the station reports: camera and microphone (connected, lost or dropout), the disconnect counts, the lost samples, the audio clock resyncs and the number of events. The banners of the live session show the device losses. The sound log and the rejected-trigger toast show the decision for a neighbour shot or handling noise. The trigger shot control is the Simulate shot button of the live view (`sim.shot`).
- Simulated camera modes and controls (E2E-08, FR-CAP-002, FR-CAP-005…007, FR-CAP-012):
  - Modes: the scenario format and resolution at the scenario rate divided by 1, 2 and 4.
  - Controls, one of every V4L2 type: `Brightness` (int), `Power Line Frequency` (menu), `Auto Exposure` (menu: Manual Mode, Aperture Priority Mode), `Exposure Time, Absolute` (int, inactive while Auto Exposure is not Manual Mode), `Exposure, Dynamic Framerate` (bool), `Link Frequency` (int menu), `Pixel Rate` (64-bit int, read-only), `Restore Defaults` (button), `Test Pattern Flags` (bitmask) and `Sensor Temperature` (int, read-only).
  - `Exposure, Dynamic Framerate` together with Aperture Priority Mode halves the delivered rate (auto-exposure priority, FR-CAP-012).
  - A `camera_disconnect` sets every control to its default (the device lost power). The station re-applies the stored values when it opens the camera again (FR-CAP-007).

### 4.6 Simulated sensors (FR-SEN-008)
*State 2026-12-25 (`sensor-streams`):* the core has the model (`oosst_core::simulator::sensor_model`), the faults and the ground truth. The station has one device for each sensor (`oosst_station::sim::sensors`).

The optional object `sensors` of a scenario has one key for each sensor: `hr`, `resp`, `imu` and `trigger_force`. A sensor without its key does not exist. `{}` as the value selects the defaults. A scenario without `sensors` has the same ground truth as before.

| Field of `sensors` | Default | Meaning |
|---|---|---|
| `hr.rr` | `true` | The sensor sends the beat intervals (`hr.rr.v1`) in addition to `hr.bpm.v1` |
| `resp.rate_hz`, `resp.amplitude`, `resp.noise` | `25`, `1`, `0.01` | `resp.v1`: rate, signal at the top of a full breath, σ of the noise |
| `imu.rate_hz`, `imu.acc_g`, `imu.gyro_dps` | `1000`, `4`, `250` | `imu.v1`: rate and ranges. A value outside the range is the end of the range |
| `imu.acc_noise_g`, `imu.gyro_noise_dps` | `0.002`, `0.05` | σ of the noise of one sample |
| `imu.distance_m` | `10` | Distance to the target: it changes mm of aim into an angle |
| `imu.cant_deg`, `imu.shock_g` | `0`, `0.5` | Roll of the gun (clockwise positive), and amplitude of the shock of the release |
| `trigger_force.rate_hz` | `1000` | Rate of `trigger.force.v1` |
| `trigger_force.first_stage_n`, `trigger_force.break_n`, `trigger_force.noise_n` | `3.5`, `5`, `0.02` | Force at the end of the first stage, force at the shot, σ of the noise |
| `latency_ms`, `latency_jitter_ms` | `2`, `8` | Shortest delay of a message, and largest additional delay |
| `drift_ppm` | `20` | Error of the device clocks against the host clock |

The sensors use the shooter model of §4.2. All values are pure functions of the seed and the scenario time:
- **Beats:** a beat is the moment when the pulse moves the aim from its centre. The heart rate value is the mean of the last 8 intervals. Between two shots the aim is off the target and the shooter model has no pulse. There the rate changes, so that a whole number of beats connects both shots.
- **Breath:** the chest signal has the phase and the depth of the breathing drift of the aim. The depth decreases in the hold and comes back in 2 s after the follow-through and the lift.
- **IMU:** the angular rate is the aim velocity divided by the distance, and gravity gives the acceleration. The axes are x to the target, y to the left and z up. The release adds a shock of 200 Hz with τ = 4 ms.
- **Trigger force:** a pull of 0.8 to 2 s has a first stage and then increases to `break_n` at the shot time. Then the force falls by 30 % in 5 ms, comes to the trigger stop, and goes to 0.
- **Script:** a scripted scenario has 72 beats/min, 15 breaths/min without a breath hold, and one pull for each shot.

**Devices of the station.** Each sensor is a device of the transport `simulator`. The user selects it as each other sensor (FR-SEN-002). It has a thread, a device clock with `drift_ppm`, and messages that arrive with the latency of the scenario.

| Id | Streams | Message | Clock |
|---|---|---|---|
| `oosst-sim-hr` | `hr.bpm.v1`, `hr.rr.v1` | each 1 s | arrival times (`coarse`) |
| `oosst-sim-resp` | `resp.v1`, `resp.rate.v1` | each 200 ms, the rate each 1 s | arrival times (`coarse`) |
| `oosst-sim-imu` | `imu.v1` | each 10 ms | one time request each second |
| `oosst-sim-trigger-force` | `trigger.force.v1` | each 10 ms | one time request each second |

- The content of a message is a function of the scenario and the number of the message. Its number comes from the scenario time, so the station gets the samples from the moment when it opens the device.
- The first two devices take the place of radio sensors: they give 80 % battery and 70 % signal, and they do not answer time requests.
- `sensor_disconnect` closes the device within 50 ms. The device cannot be opened until the window ends. `sensor_drop` loses complete messages, and the device tells the number of lost samples. `sensor_clock_jump` changes the device time from the next message on.
- `POST /api/v1/simulator/events` injects the same faults while the station runs (FR-SIM-003).
- Tests: `crates/oosst-station/tests/sensors.rs` and the unit tests of `sim::sensors`.

The ground truth has the object `sensors` only for such a scenario: `beats_us`, and for the samples of `path` the arrays `breath_phase`, `breath_depth` and `force_n`. The scenario `testdata/scenarios/sensors_ap10.json` has all four sensors and the seed 42.

## 5. Requirement traceability
- Every requirement in `openspec/specs/` must be covered by at least one automated test, or by a manual test in the release checklist (§8). A test names the requirement id that it covers (AGENTS.md, workflow rule 3). The frozen mapping of 2026-11-09 is in git history (`git show a411423:docs/archive/traceability.md`).
- `cargo xtask traceability --list` lists the requirement ids without a test (`xtask/src/traceability.rs`, NFR-MAIN-002). `cargo xtask ci` fails when the uncovered **Must** requirements are more than its `LIMIT`. A milestone cannot close while it has uncovered **Must** requirements.

## 6. Settings coverage rule
Every key in the settings schema must have:
1. A UI control, or an explicit `ui: hidden` annotation with a reason.
2. An end-to-end check that changing it through the UI changes the effective value: through the API for App, Equip, Calib and Session keys; through localStorage (`oosst.v1.view.*`) for Client keys.
3. For behavioural settings, a test showing the behaviour changes. Example: raising `audio.abs_threshold_db` above the click level makes the simulator's shots rejected.

A generated test iterates over the schema to guarantee (1) and (2).

*Implementation (2026-11-19, FR-SET-001):* the vitest `web/src/settingsCoverage.test.ts` guarantees (1).
- Each control that changes a setting has the attribute `data-setting-key` with its dotted key. A template literal gives a pattern, for example `shot.delay_us.${kind}`.
- A control made from a field list gives its keys through the list (`DYNAMIC_CONTROLS` in the test).
- The exemptions are one list in the test, `SETTING_EXEMPTIONS`, not a schema annotation. Each exemption has a kind (`flow` or `fixed`) and a reason. A key that no part of the product uses has no exemption: remove it from the schema (A10).
- The test fails for a schema key without a control or an exemption. It also fails for an exemption of a key that has a control, and for an attribute that names no schema key.
- The Playwright test `web/e2e/settings.spec.ts` checks that each `data-setting-key` of the Settings view names a key of the station settings.

*(2026-11-21, E2E-07)* The Playwright test `web/e2e/settingsEffect.spec.ts` generates part (2) for the generic settings forms: it changes each number, checkbox and select field of each form, applies it, checks the value of `GET /api/v1/settings/app`, and resets the form. The special panels (camera, detection, audio, display options) keep their own end-to-end tests; client keys are checked through `oosst.v1.view.*` in their tests.

*(2027-01-01, E2E-07)* Two vitest files make part (2) complete for all pages. They run each control with the schema and the core validator, without a station:
- `web/src/settingsEffect.test.tsx` renders each page with settings and changes each control that has `data-setting-key`. For a station key, it checks the route and the value of the request. For a client key, it checks the stored view setting, that no request goes to the station, and that a new start of the page shows the value.
- `web/src/viewSettingsEffect.test.tsx` does the same for the view settings that are not in the schema. The list of keys is the table of [`13`](13-ui-ux-specification.md) §1.1. A view setting of the source that is not in this table also fails the test.
- A key that another test proves is in the list `PROVED_ELSEWHERE` of these files, with the file and the name of its test. A new key without a test fails, and a name of a test that does not exist fails.
- These tests do not prove part (3).

## 7. Latency measurement
- **Pipeline latency** (station-internal): `t_emitted − t_capture_us` (capture latency) and `t_emitted − t_arrival_us` (arrival latency) per sample. Both are shown as p50/p95 in `perf`.
- **End-to-end latency** (capture → render):
  - The client estimates the clock offset to the station with `ping/pong` (four timestamps, NTP style, every 5 s; keep the best of the last 8 by round-trip time).
  - On every rendered aim batch, it computes `render_time − t_capture`. It reports p50/p95 back in a `client.perf` message, which the footer shows.
- **Glass-to-glass check (manual, release checklist):** the camera, on a tripod, looks at a screen. A dark disc on the screen jumps between two positions every 500 ms. A photodiode or a 240 fps phone video verifies the displayed trace transition time. Target: ≤ 60 ms on the local display.

## 8. Release checklist (manual, hardware in the loop)

*Implementation (2026-11-21, NFR-MAIN-009):* the release steps, the hardware matrix and the release-only checks (install, quick start, upgrade) are in [`RELEASING.md`](../../RELEASING.md); this list stays the hardware checklist.

*Changelog fragments (2026-12-22, NFR-MAIN-011, `changelog-fragments`):* each pull request writes its changelog entries in its own file `changelog.d/<change>.md`. Reason: all pull requests added a line at the same place of `CHANGELOG.md`, so each merge gave a merge conflict in each other open pull request. `cargo xtask version` moves the fragments to the release section.
- [ ] Windows 11 + reference mono camera: 100 fps sustained for 10 min, 0 pipeline drops, latency p95 ≤ 10 ms (arrival → socket), ≤ 25 ms (capture → socket) and ≤ 50 ms (end-to-end).
- [ ] Linux (Ubuntu LTS) with the same camera: same checks.
- [ ] Camera controls enumerate fully on both OSes. Exposure, gain and auto-priority are effective, and persisted after unplug and replug.
- [ ] The tap test gives MAD ≤ 3 ms. The offset is stable between runs (±2 ms).
- [ ] Safari on an iPad (iPadOS 17+) as a coach client: the Live view shows the trace and the shots, and History replays a shot (NFR-PORT-002). Open and close the camera preview 7 times: each preview shows a picture, and another page still loads (FR-COACH-002).
- [ ] 60-shot dry-fire session with a coach tablet connected: no missing trace segments; scores plausible against a visual check.
- [ ] Live .22 session: recoil confirmation works; a neighbour lane shooting simultaneously is rejected ≥ 95 % of the time.
- [ ] Export/import round-trip. Backup and restore.
- [ ] PDF report and target print verified at 100 % scale with a ruler.

## 9. Definition of done (per feature)
1. The requirement ids are implemented and the spec is updated if the behaviour was refined.
2. Unit, property and e2e tests are added and pass on Windows and Linux CI.
3. No new warnings. Benchmarks are within budget.
4. User-visible text is in the i18n catalogue (English).
5. The feature is usable from the UI. It is never "backend only" without a UI, unless it is marked as API-only in the spec.
