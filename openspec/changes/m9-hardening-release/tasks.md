# Tasks

## 1. Scope
- [ ] 1.1 Performance tuning; full 2 h soak; settings coverage test (E2E-07); the complete golden dataset set; accessibility pass.
- [x] 1.2 Packaging: Windows zip + MSI, Linux AppImage + deb. Linked changes: `windows-support`, `distribution-packaging`.
  - Result (2026-12-11): `distribution-packaging` (archived 2026-12-09) builds all four packages. A clean Ubuntu 22.04 VM installed the deb and ran the AppImage (task 2.1 there). The msi installed and uninstalled in the Windows 10 and Windows 11 VMs and kept the library (task 3.1 there). `windows-support` is archived (2026-12-10).
- [ ] 1.3 User documentation (in-app help and a quick start). Release checklist. Linked changes: `user-documentation`, `ci-release-process`.
  - Progress (2026-12-15): `user-documentation` is archived (2026-12-15). `ci-release-process` is open (task 2.2, the Nightly).
  - Release checklist of 0.8.5 (published 2026-12-13), the rows that an agent cannot do, as the project owner reports on 2026-12-15:
    - Windows msi on a clean Windows 10: done, passed.
    - First setup on a real machine with a camera and a microphone: done, passed. The report does not give the OS or the time.
    - Windows msi on a clean Windows 11: not done.
    - Windows LAN access with a real tablet: not done.
    - Windows privacy block: done in the Windows 11 VM on 2026-12-23 (`windows-native-texts` task 5.2), passed.
    - The 2 h soak at 250 fps on the idle host: not done (`shot-work-flat` task 4.2).
- [x] 1.4 Public-release readiness (added 2026-11-20 by the project owner): no commercial product names (`neutral-terminology`), one home per kind of project knowledge and the public layout (`spec-consolidation`).
  - Result (2026-12-01): `neutral-terminology` (2026-11-20) and `spec-consolidation` (2026-12-01) are archived; `cargo xtask names` runs in `cargo xtask ci`.
- [x] 1.5 Local test loop with few manual steps (added 2026-12-02 by the project owner). One documented command on the Linux host runs all native gates (`cargo xtask ci`, `cargo xtask web`, the e2e suite) and the same gates in the Windows 10 and Windows 11 VMs (`tools/vm/`). For each VM, the command starts the VM without a window, serves the repository, runs the gates through `vm.sh <os> ssh`, collects a summary per gate and stops the VM. An agent can run the command without help. Start after `windows-support` task 1.2. Verify: on a host with set-up VMs, one run of the command gives a pass or fail summary per gate and per platform, and an agent runs it without manual steps.
  - Inputs (2026-12-02): `vm.sh` has `ssh` and `setup-serve`, and `guest-setup.ps1` installs the OpenSSH server (commit 620c0f2). Manual today: the start of the VMs and the servers, `git pull` in the guest, the Windows 11 shared clipboard, and the reading of the results. Known hindrances: the e2e flakes in openspec/GAPS.md (one failure stops the dependent Playwright projects), the e2e suite needs `npm --prefix web run build` first, and a new LLVM needs `cargo clean -p om-fork-ep-miniaudio-sys`.
  - Progress (2026-12-03): `tools/windows-vm/` is now `tools/vm/`. It has an Ubuntu 22.04 VM (`vm.sh ubuntu create`: the official cloud image, checked against `SHA256SUMS` and its signature, a cloud-init NoCloud seed that `qemu-img` makes, user `test` with key login) and `guest-setup.sh` (the CI packages, Node 22, Rust, the cargo tools, the Playwright Chromium, the clone, `web/dist`). `tools/vm/test-all.sh` runs the gates on the host and in the VMs, with logs in `target/vm-gates/<run>/` and a summary per gate and per platform. `vm.sh` has `status`, `stop` (ACPI power button through QMP) and `wait-ssh`. Open: the first run on the host (it waits for the end of a soak run), the key login in the Windows VMs.
  - First run (2026-12-03, run `20261203-164754`, commit d0175f5, no manual step): the command started each VM without a window, waited for SSH, ran the gates, stopped the VMs and wrote the summary per gate and per platform. Native: build, ci, web pass; e2e failed (FR-PRO-001, fixed later in 2665a04). Ubuntu VM: `guest-setup.sh` (14 min, the disk was new), then build, ci (26 min), web pass; e2e 170 passed, 1 failed (NFR-LAT-002, near its limit). Windows 10 and Windows 11: no SSH answer in 600 s, so the gates did not run. Open: the owner runs `guest-setup.ps1` once in each Windows VM (README, "Set up the build tools in the Windows VMs"); then a second run must give the Windows results.
  - Result (2026-12-10, run `20261210-053320`, commit f26d53d, no manual step): `tools/vm/test-all.sh --native --vm all` ran the gates on the host and in the Windows 10, Windows 11 and Ubuntu VMs in 81 min. It started and stopped each VM and wrote one summary per gate and per platform. The agent ran it without help.
    - native: build, ci, web, e2e pass (177 passed, 1 skipped).
    - win10: update, build, ci, web pass; e2e 141 passed, 3 failed (FR-LIVE-002, FR-DET-005, E2E-12).
    - win11: update, build, ci, web pass; e2e 143 passed, 1 failed (E2E-12).
    - ubuntu: update, build, ci, web, e2e pass (177 passed, 1 skipped).
    - The e2e failures are in openspec/GAPS.md ("Flaky tests"). The replay fix of FR-REP-002 removes the E2E-12 and FR-LIVE-002 failures in the Windows 11 VM (20 of 20 runs passed; 4 of 20 failed before).
    - Earlier runs on 2026-12-10 (`20261210-030742`, `20261210-044324`) also gave the full summary. One win10 `cargo xtask ci` failed on the golden replay flake (FR-DATA-009, openspec/GAPS.md).

- Progress (2026-11-21): the soak test exists (`tests/soak.rs`, nightly 2 h). Packaging (Linux), user documentation with offline help, and the release process are in their changes; Windows is not started. `web/e2e/accessibility.spec.ts` checks that every visible control of the six views has an accessible name (with a self-check of the detector); the text contrast of both themes is checked (WCAG 4.5:1 for the body, muted, soft, paper and accent text tokens; the light accents were darkened); a keyboard review is still open. E2E-07 part (2) is generated for the generic settings forms (`web/e2e/settingsEffect.spec.ts`).
- Settings coverage test (2027-01-01, E2E-07): part (2) is complete for each key of the settings schema and each view setting of the browser (`web/src/settingsEffect.test.tsx`, `web/src/viewSettingsEffect.test.tsx`). A new key without a test fails. The settings coverage part of 1.1 is complete.
- Accessibility pass, keyboard (2026-12-11, change `keyboard-accessibility`): a keyboard-only Playwright run of the six views, the seven Settings groups, both themes and the dialogs. Fixed: a skip link; the arrow keys, Home and End in five tab lists; the focus of the dialogs (into the dialog, kept in a modal dialog, Escape, back to the opener); the focus ring of scroll areas, date fields and the New session fields. Tests: `web/e2e/keyboard.spec.ts`, `web/src/keyboard.test.ts`, the focus ring contrast in `web/src/themeTokens.test.ts`. Open: the focus of a button that is disabled while its request runs (`docs/design/21` A-A11Y-1). The accessibility part of 1.1 is complete when the owner decides A-A11Y-1.

## 2. Work order (2026-11-20)

*Status 2026-12-03:* the M8 slices, `neutral-terminology` and `spec-consolidation` are archived. The open items are the M9 changes of the last line.

- Finish the open M8 slice `m8-history-progress`.
- `neutral-terminology` next, so new work does not add more names.
- `spec-consolidation` phase 1 (rules) next; phase 2 runs inside later changes; phases 3 and 4 before the release candidate.
- The remaining M8 slices: `m8-session-compare` (FR-HIST-005), exports, `.oosst` archive, PDF report, settings and display, target editor; the owner decides on the deferred items (FR-DET-004, FR-SHOT-014, FR-PAR-020, FR-CAL-008). *2026-12-01:* FR-PAR-013 is removed (`remove-velocity-lead`); the open priority C requirements, with FR-NET-007 of this change, are in `could-requirements-backlog`.
- M9: `windows-support`, `ci-release-process`, `distribution-packaging`, `user-documentation`, hardening (1.1), then the release candidate.

## 3. Release 1.0.0 (plan of 2027-01-01)

State on 2027-01-01: 0 of 239 Must requirements and 0 of 132 Should requirements are without a test. The last 6 Nightlies passed. But 103 commits of this day on `main` are corrections, so the code is not stable yet. Each group below gives one part of the proof that it is stable.

### 3.1 Conditions for 1.0.0 (proposal; the project owner accepts or changes them)

- [ ] 3.1.1 The owner accepts these conditions:
  - Freeze: from `1.0.0-rc.1`, `main` gets only corrections, tests and texts. New functions wait for 1.1.
  - Release candidate time: 14 days of use and of tests with the same candidate. A defect of class A makes a new candidate, and the 14 days start again. Class A: lost or changed data, a missed or wrong shot, a wrong score, a break in the trace, a station that stops, or a security defect.
  - 14 Nightlies in sequence pass, with the soak on Linux and on Windows and with the random tests.
  - No test of the last 100 CI runs passed only on the retry, or `openspec/GAPS.md` names its cause and the cause is not in the product.
  - Groups 3.2 and 3.3 are complete.

### 3.2 Work without special hardware

- [x] 3.2.1 Update from each published release (`release-upgrade-fixtures`): libraries, settings and session files that the binaries of 0.8.0 to 0.10.0 made. Verify: a CI test opens them with the current station, and all data and settings are the same. The test fails when a release has no data set.
- [x] 3.2.2 Random tests in the repository and in the Nightly (`nightly-random-tests`): REST, live messages, session files, hub with 3 lanes and sudden ends, clicks with 1 and 3 browsers, roles. Verify: each kind runs each night with a new seed, and an injected fault makes it fail. Done on 2027-01-02: each kind failed with an injected fault (`tools/random/README.md`). The tests found 9 causes of defects, and each one is corrected. The first Nightly with these jobs found one more defect on 2027-01-02: an import of a settings file repeated renamed profiles (`settings-import-copies`, corrected). Each other kind passed.
- [ ] 3.2.3 Report of the retries: `tools/ci/retries.py` (done on 2027-01-01) lists each test that passed only on the retry in the last CI runs. Verify: the list for the last 100 runs is in the release notes of the candidate.
- [x] 3.2.4 Missed shot under load: `fr_coach_008_mpi_zero_command_stores_an_mpi_version` sometimes missed a shot. Cause: a pause of the camera of 100 ms at the shot rejected it (`shot-in-missing-frames`, FR-SHOT-017). Verified on 2027-01-01 with one recording of 4 shots: with such a pause the former station stored 0 shots, and the corrected station stored 4.
- [ ] 3.2.5 Long run (`tools/soak/session_day.py`): a session day on the development host and on the Raspberry Pi 4, 8 hours with 10 or more sessions, a pause of 1 hour, and a change of the target and of the camera mode. Verify: no lost frame, no growth of the memory after the first hour above 50 MiB, and the library agrees with the live state. The open pages have a check of their own (`tools/soak/page_day.mjs`): no growth of the memory, the nodes and the listeners from session to session.
  - Raspberry Pi 4, 2027-01-02 (simulated camera at 50 and 100 fps, two targets in turn, pause of 47 minutes after session 5): 12 sessions in 6.3 h passed. 1325 of 1325 shots, no lost frame, no late frame, memory 106 MiB after the first session and 125 MiB at the end, no throttling. Open: the 8 h run on the idle development host with a release build.
- [x] 3.2.6 Compatibility rule for 1.x in `docs/design/16` §7.1 and `docs/design/17` §5: which files, settings and routes stay readable, and what a major version can change. `testdata/compatibility/v1.txt` has the routes, commands, messages, error codes, setting keys and CSV columns (NFR-DATA-004). Verify: the rule names each format, each format has a test with an older file, and a test fails when a name goes away. At `1.0.0-rc.1`, the list is complete and no later change removes a line.
- [ ] 3.2.7 Library update on 2027-01-05 or later, then no update except for security until 1.0.0. Verify: all gates pass, and `cargo deny` and `npm audit` report nothing.
- [ ] 3.2.8 Documents for 1.0: README, install pages, user guide and the texts "pre-release" and "experimental". Verify: a reader check against the candidate, each step done on a clean machine or VM.
  - "Pre-release" (change it for 1.0.0): `README.md` (the release badge and the section on the state), `RELEASING.md` step 9.
  - "Experimental" for Windows (3.4.1 decides): `README.md` (badge, install step 1, state), `docs/user/index.md`, `docs/user/install/windows.md` (title and first paragraph), `packaging/windows/README.txt`, `RELEASING.md` (table of the manual checks).
  - "Tested only in a virtual machine" for the Raspberry Pi image (3.3.5 decides): `README.md`, `docs/user/install/raspberry-pi.md`.
  - The experimental metric "Release quality" keeps its name.
- [ ] 3.2.9 Release candidate `1.0.0-rc.1`. Verify: the release workflow makes all packages, and the update from 0.10.0 passes in the Ubuntu, Windows 10 and Windows 11 VMs. Prepared on 2027-01-02 (`package-update-test`): the release workflow updates the `.deb` and the msi of the last release and compares the data. The same scripts passed in the Ubuntu VM and in the Windows 10 VM with the packages of 0.9.0 and 0.10.0.

### 3.3 Work with real devices (project owner)

- [ ] 3.3.1 Golden datasets 4 to 8 (`docs/design/19` §3.4): `oosst-station record-raw` at dry fire (air pistol, air rifle), live air pistol, live .22 and poor light. Success criterion 3 of 1.0 (99 % of the own shots, no reloading noise) has no other proof.
- [ ] 3.3.2 The tables "At home", "At the range" and "With Raspberry Pi stations" in `openspec/GAPS.md`.
- [ ] 3.3.3 The hardware checklist of `docs/design/19` §8 on Linux and on a real Windows 11 computer: 100 fps for 10 minutes, tap test, camera controls after an unplug, 60-shot session with a coach tablet.
- [ ] 3.3.4 NFR-USA-001: a person who does not know OOSST does the first setup in 20 minutes or less.
- [ ] 3.3.5 The ready image on a real Raspberry Pi 4, and the lost frames of the first session with the real camera. The camera image recording of Diagnostics gives the data.

### 3.4 Decisions of the project owner that change 1.0

- [ ] 3.4.1 Windows in 1.0: the same level as Linux, or still experimental (Q-PLAT-2, ADR-021, ADR-022).
- [ ] 3.4.2 Q-SHOT-14: a shot shows after the disk has it (today), or at once.
- [ ] 3.4.3 Q-CAL-4, Q-CAL-5, Q-PRO-1, Q-MOD-14, A-RDY-6, A-A11Y-1. Each has a built default. After 1.0, a change of a default needs a note for the user.
- [ ] 3.4.4 The settings `camera.device_id` and `camera.controls` without an effect leave the schema before 1.0.

### 3.5 Not in 1.0

Sensors with real hardware (M11, M13), hole detection (M10), offline analysis (M12), browser capture (M14), more languages (M15), and the public comparison of results (issue 604). They need new functions, so they start after the freeze.
