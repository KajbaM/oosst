# 20 — Roadmap and Milestones

> **Tracking moved.** Milestone work is tracked as OpenSpec changes in `openspec/changes/`. The M7 and M8 changes are archived; the open milestone changes are `m9-hardening-release`, `raspberry-pi-station` (M9.1) and the sensor changes of M11 and M13 (`sensor-streams`, `ble-heart-rate`, `respiration`, `gun-imu`, `trigger-pressure`, `garmin-watch-app`). The changes of M9.2 and M10 are archived (2026-12-30), but these milestones are not complete: their tests with real devices are open (`openspec/GAPS.md`, "Tests of the project owner"). This file stays the milestone narrative. Known gaps: `openspec/GAPS.md`.

The project is built in **milestones**. Each milestone ends in a working, tested increment. Milestones are ordered so that everything can be developed and verified **without hardware**, using the simulator, until real devices are added in M6. Each milestone lists its scope, its requirement areas (the requirements are in `openspec/specs/`) and **acceptance criteria**. A milestone is done only when all its criteria pass in CI on Windows and Linux (`19-testing-and-quality.md` §9). **Exception (Q-PLAT-2, decided 2026-11-05):** Windows support is deferred; M0–M6 close on Linux only, and the Windows adapters, Windows CI and Windows packaging are completed before 1.0 (change `windows-support`, archived 2026-12-10; the checks on real hardware are open).

Requirement area prefixes:
- Devices and processing: FR-CAP capture, FR-DET detection, FR-TRK tracking, FR-SHOT shot detection, FR-CAL calibration, FR-SCO scoring, FR-MET metrics.
- Sessions: FR-SES sessions, FR-MOD modes.
- UI: FR-UI general, FR-LIVE, FR-COACH, FR-REP replay/analysis, FR-HIST history, FR-SET settings.
- Platform: FR-PRO profiles, FR-NET network, FR-DATA data, FR-TOOL tools, FR-SIM simulator, FR-EXT extensibility.

---

## M0 — Foundations
**Scope:**
- Monorepo layout (`14-system-architecture.md` §12). Cargo workspace (`oosst-core`, `oosst-wasm`, `oosst-station`) and `web/` (Vite + React + TS).
- CI matrix (Windows and Linux) with all quality gates wired, even where empty.
- Settings schema skeleton with JSON Schema generation. Logging. Station "hello world" serving the embedded UI.
- The spec copied into `/docs`. `AGENTS.md` at the root.

**Acceptance:**
- `cargo test`, `npm test` and Playwright smoke tests pass on both OSes.
- The station binary opens the browser to a placeholder page served from the embedded assets.
- The WASM package builds and is imported by the web app (a smoke function call).

## M1 — Core domain (pure)
**Scope:**
- Targets and scoring (`07`): target JSON loading and validation, integer/decimal/X, totals.
- Geometry and calibration math (`10`).
- Stream encodings (`16` §5).
- Metric analyzer framework, with the first metrics (`11`): T, 10.0, 10a0, S1, S2, DA, L, group stats.
- Session state machine and preset/phase engine as pure functions of events and time (`12`).

**Areas:** FR-SCO, FR-CAL (math), FR-MET (core), FR-SES/FR-MOD (logic), FR-EXT (registries).

**Acceptance:**
- All scoring test vectors pass. Property tests from `19` §2.2 pass.
- Preset JSON files from `data/presets` load and simulate correctly in a pure time-stepped test, including phase transitions, windows and the out-of-window policies.
- `oosst-core` coverage ≥ 85 %.

## M2 — Vision core
**Scope:**
- Luma extraction for all formats.
- Detectors D1, D2 and D3, fusion modes, gating, spike filter, gap handling.
- Kalman predictor, ROI tracking, aiming state machine, episodes (`08`).
- The synthetic image generator.

**Areas:** FR-DET, FR-TRK.

**Acceptance:**
- The accuracy table in `08` §10 passes.
- Benchmarks meet the `08` §9 budgets on CI hardware, scaled by a calibration factor.
- The same inputs give identical outputs in native and WASM builds (cross-check test).

## M3 — Audio core
**Scope:** clock model, high-pass, envelope, onset, features, gates G1–G6, fingerprint, decision timing, snippet extraction (`09`).

**Areas:** FR-SHOT.

**Acceptance:** `09` §11 tests AT-SHOT-01…05 and 07 pass. Synthetic corpora pass.

## M4 — Station runtime with simulator
**Scope:**
- Threads and queues (`14` §3), session actor, stream hub with per-client sequence buffers.
- SQLite storage (schema v1, migrations framework, WAL, crash recovery).
- REST and WebSocket protocol (`17`).
- Simulator camera and microphone devices with scenario files (`19` §4).
- G7 motion confirmation. `shot.created`/`updated` flow. Episodes persisted.

**Areas:** FR-SIM, FR-NET (protocol), FR-DATA (storage), FR-SHOT (G7), FR-SES (runtime).

**Acceptance:**
- Protocol integration tests: two simulated clients receive identical aim sequences (the E2E-02 equivalent at protocol level); reconnect replay; gap handling.
- Crash test: kill the station mid-session, restart. The session is `recovered`; all shots are present; ≤ 1 s of trace is lost.
- Soak test (2 h in the Nightly; the default of a local run is 30 min) passes.

## M5 — Web UI v1 (against the simulator)
**Scope:**
- App shell, top bar, footer.
- Live view: target renderer, incremental trace renderer, colour modes, gaps and dashes, shot markers, last-shot card, shot table, series strip, session controls.
- New session dialog.
- Replay basics: shot replay with ghost, transport, distance lane.
- Classic live features: **auto-replay after shot** (FR-PAR-001), **colour-interval model** with the "OOSST default" preset and custom intervals (FR-PAR-002), **preview mode** (FR-PAR-008), zoom-to-ring shortcuts (FR-PAR-003).
- Per-client view settings. i18n scaffolding (English catalogue).

**Areas:** FR-UI, FR-LIVE, FR-REP (basic), FR-SES (UI), FR-PAR-001/002/003/008.

**Acceptance:** E2E-01, 02, 03, 04, 05, 12, 15, 16 and 17 pass. Rendering performance meets NFR-PERF-005.

> **Hardware is a required release dependency.** Simulator success does not satisfy M6 or the release checklist: camera and microphone adapters, calibration, and the reference-device tests must be completed on real equipment.

## M6 — Real devices and calibration
**Scope:**
- Linux V4L2 adapter: modes, full control enumeration and setting, timestamps, hot-plug, control re-apply.
- Windows Media Foundation adapter with KS camera controls.
- Audio adapter (WASAPI/ALSA via miniaudio, ADR-009) with capture timestamps.
- Device manager UI with dynamically generated camera controls (`13` §7.1). Microphone settings with meter and event log.
- Calibration wizard: orientation, image quality, scale lock, roll, tap test, zeroing.
- Calibration profiles and versions. Retroactive recalibration.
- `record-raw` and `replay` tools. First real golden datasets.

**Areas:** FR-CAP, FR-CAL, FR-SET (devices), FR-PRO (equipment).

**Acceptance:**
- Release-checklist items for camera, controls and tap test pass on both OSes with the reference camera.
- Golden datasets 4 and 5 (`19` §3.4) recorded and passing.
- E2E-06, 08 and 13 pass.

## M7 — Modes, coach and network
**Scope:**
- All presets (`12` §5), with timers, windows, signals (voice, beep, light), out-of-window policies and target-swap breaks. Preset editor.
- Coach view (configurable panels), notes and tags, sound event log with promote/reject.
- LAN access, pairing (PIN and QR), roles, mDNS. Signal synchronisation across clients.

**Areas:** FR-MOD, FR-COACH, FR-NET.

**Acceptance:** E2E-09, E2E-11 and E2E-14 pass. A manual tablet test: the coach on Wi-Fi sees a glitch-free live trace with p95 latency ≤ 120 ms.

## M8 — Analytics, history, exports and tools
**Scope:**
- The full metric set (`11`), group statistics, correlation charts, timeline lanes, brush selection, multi-shot overlay, non-shot episode analysis.
- **scope graphs** (Distance, Coordination, Shift, Speed, Intervals, Probability), **All traces**, **Compare with model**, the **session info panel** and PDF report sections (FR-PAR-004/005/006/007/015).
- History/progress view.
- Exports (CSV, JSON, `.oosst`, PDF report, PNG/SVG) and import.
- Tools: target print (PDF/SVG + ruler + plain-black-disc style), height, distance and lens calculators.

**Areas:** FR-MET, FR-REP, FR-HIST, FR-DATA (export/import), FR-TOOL, FR-PAR-004…015.

**Acceptance:**
- E2E-10 passes.
- PDF and print verified at 100 % scale with a ruler.
- Metric values match the reference computations (Appendix B metric vectors).
- The `03` parity checklist is complete for every v1 item.

## M9 — Hardening and release 1.0
**Scope:**
- Performance tuning; full 2 h soak; settings coverage test (E2E-07); the complete golden dataset set; accessibility pass.
- Packaging: Windows zip + MSI, Linux AppImage + deb.
- User documentation (in-app help and a quick start). Release checklist.
- *Added 2026-11-20 (project owner):* Windows support before 1.0 (Q-PLAT-2), release CI and the release workflow, no commercial product names in the repository, and one home per kind of project knowledge with the public layout. OpenSpec changes: `windows-support`, `ci-release-process`, `distribution-packaging`, `user-documentation`, `neutral-terminology`, `spec-consolidation`.

**Acceptance:** all Must requirements are covered and passing. Release checklist (`19` §8) complete.

*Plan (2027-01-01):* the tasks, the conditions for the release candidate and the decisions of the project owner are in the change `m9-hardening-release`, section 3.

---

## Post-1.0 milestones (designed for now, built later)

| Milestone | Scope | Key references |
|---|---|---|
| **M9.1 — Raspberry Pi station** | *Added 2026-12-19 (project owner): before the multi-station hub and before M10.* The station on a Raspberry Pi 4 with a USB UVC camera: an arm64 `.deb`, a ready Raspberry Pi image and a CI job for arm64. OpenSpec change `raspberry-pi-station`. | `06`, NFR-INST-009, NFR-INST-010, NFR-PORT-006 |
| **M9.2 — Multi-station hub** | *Added 2026-12-19 (project owner): after the Raspberry Pi station and before M10.* A hub mode of the station (`--hub`, no camera) finds the lane stations with mDNS, pairs as a coach and relays their streams: a live grid of the lanes, range commands to all lanes, a results board and the collection of `.oosst` files. Each lane station stays the single writer of its session. The code is built (change `multi-station-hub`, archived 2026-12-30). Open: the range test with 3 Raspberry Pi stations. | `14` §7, `17`, FR-HUB |
| **M10 — Hole detection** | Optional live-fire hole detection with automatic calibration feedback (toggle). Uses steady before/after frames and a hole detector in the black and white areas. Live-fire A/V drift monitor that suggests a new tap test. | `10` §6.6 (FR-CAL-013, FR-CAL-018), `09` §6.4 (FR-SHOT-014) |
| **M11 — Sensors phase 1** | Source adapter for BLE Heart Rate Service (Garmin Venu 4 broadcast BPM; chest straps BPM + RR). Device UI, live widget, timeline lane, analyzers `hr.bpm_at_shot`, `hr.delta_10s`, `hr.cardiac_phase_pct` (RR only). | `18` |
| **M12 — Offline analysis** | PWA that opens `.oosst` files with sqlite-wasm and core-wasm. The multi-station dashboard moved to M9.2 (2026-12-19). | `14` §7 |
| **M13 — Sensors phase 2** | Polar PMD (ECG, accelerometer), FIT import, DIY gun IMU and trigger force (BLE or serial), analyzers (tremor, sway, cant, trigger profile). Browser bridge. | `18` |
| **M14 — Browser-only capture (experimental)** | getUserMedia + MediaStreamTrackProcessor + core-wasm in a Worker, AudioWorklet onset, local storage with OPFS/sqlite-wasm. Documented limitations. | ADR-001 |
| **M15 — Languages** | Slovenian catalogue, voice clips | NFR-I18N |

The common base of M11 and M13 (`sensor-streams`) started before the acceptance of M9 and M10, with simulated sensors only (`21` Q-SEN-2, 2026-12-25).

## Suggested work-breakdown style for AI agents
The work rules (small pull requests with requirement ids, test first) are in the root `AGENTS.md` §2. Examples of one coherent slice: "D2 radial edge fit + accuracy tests", "WS aim channel + replay buffer + gap message".
