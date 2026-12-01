# 05 — Non-Functional Requirements

> **Moved.** NFRs live in `openspec/specs/nfr-*/spec.md`. This table is a frozen snapshot from 2026-11-09. Do not edit it. Edit OpenSpec instead.

> **Archived (2026-12-01).** This file is in `docs/archive/` and is not maintained. `openspec/specs/` holds the normative requirements. `cargo xtask ci` checks that each FR and NFR id in this file has a requirement in `openspec/specs/` or in an open change.

**Priority:** **M** = Must (v1.0), **S** = Should, **C** = Could.

**Reference laptop:** 4-core x86-64 from 2018 or newer (for example Intel i5-8250U or Ryzen 5 3500U), 8 GB RAM, integrated GPU, Windows 11 or Ubuntu 24.04, Chromium-based browser.

**Reference camera:** any UVC global-shutter monochrome camera that delivers 640×480 at ≥ 100 fps (MJPEG or GREY), with manual exposure and gain controls. The project's own camera must be recorded in the release notes, with its USB id and its format list.

---

## 1. Performance

| ID | Requirement | Prio |
|---|---|---|
| NFR-PERF-001 | Sustain the camera's frame rate up to **250 fps at 640×480** in track mode, with **0 pipeline drops** over 10 minutes, on the reference laptop. | M |
| NFR-PERF-002 | Vision processing per frame (track mode, cascade): **p50 ≤ 1.5 ms, p95 ≤ 2.5 ms**, including MJPEG luma decode. | M |
| NFR-PERF-003 | Total station CPU ≤ **35 % of one core** at 100 fps (MJPEG 640×480, audio on, 2 connected clients, preview off). | S |
| NFR-PERF-004 | Station resident memory ≤ **300 MB** in steady state. Growth ≤ 50 MB over a 2-hour session. | M |
| NFR-PERF-005 | UI live-target rendering ≤ **4 ms per frame** at 60 Hz on the reference laptop; ≥ 30 fps on a 2019-class tablet. | M |
| NFR-PERF-006 | Station start to "ready" (UI reachable, devices opened) ≤ **5 s**, excluding slow camera firmware initialisation. | S |
| NFR-PERF-007 | Open a 90-minute session in Replay (summary, shots, first trace) ≤ **2 s**. | S |
| NFR-PERF-008 | WASM core bundle ≤ 1.5 MB (gzip). UI initial load ≤ 2 s on localhost. | S |

## 2. Latency and timing

| ID | Requirement | Prio |
|---|---|---|
| NFR-LAT-001 | Aim sample handed to client sockets: **p95 ≤ 10 ms after frame arrival** at the host, and **p95 ≤ 25 ms after the mid-exposure capture time** at 100 fps. The optional spike delay adds one frame period. | M |
| NFR-LAT-002 | Capture → rendered on the **local** display (measured by the protocol clock sync): **p95 ≤ 50 ms**. On a coach device over Wi-Fi: p95 ≤ 120 ms. | M |
| NFR-LAT-003 | Audio input buffering (device and adapter) ≤ 20 ms. | S |
| NFR-LAT-004 | Shot time t_shot → `shot.created` at the clients ≤ 100 ms (≤ 150 ms with motion confirmation G7), including the wait for the bracketing frame (`09` §5.2). | M |
| NFR-LAT-005 | Command (for example pause) → state visible on all clients ≤ 150 ms on the LAN. | M |
| NFR-LAT-006 | Signal cues (voice, beep, light) synchronised across clients within ±20 ms of their scheduled time. | S |

## 3. Accuracy

| ID | Requirement | Prio |
|---|---|---|
| NFR-ACC-001 | Shot-time error after A/V calibration: **p95 ≤ 3 ms** against ground truth (synthetic and golden datasets). | M |
| NFR-ACC-002 | Detection accuracy per `08-vision-pipeline.md` §10 (for example ≤ 0.03 px RMS for full circles). | M |
| NFR-ACC-003 | The system works over the setup range of 60–250 px black-circle diameter and warns outside it. | M |
| NFR-ACC-004 | Scoring is exactly equal to the test vectors (`07-targets-and-scoring.md`, Appendix B). | M |
| NFR-ACC-005 | Phase timers accurate to ±10 ms over 90 minutes. | M |
| NFR-ACC-006 | Shot detection, own shots (golden datasets, clean conditions): recall ≥ 99 %. Handling-noise false accepts ≤ 1 %. | M |
| NFR-ACC-007 | Neighbour-shot rejection (live .22 with G7 on): ≥ 95 %. (Air and dry fire with G4–G6: ≥ 80 %, best effort.) | S |

## 4. Reliability and robustness

| ID | Requirement | Prio |
|---|---|---|
| NFR-REL-001 | **No accepted shot is ever lost** on crash or power loss after `shot.created` is sent. Trace loss ≤ 1 s. | M |
| NFR-REL-002 | A 2-hour soak at 250 fps with 2 clients shows no degradation (`19-testing-and-quality.md` §2.7). | M |
| NFR-REL-003 | Camera and microphone disconnects are detected within 1 s. Recovery is automatic on reconnect, with controls re-applied. | M |
| NFR-REL-004 | A slow or disconnected client never affects the pipeline or other clients. Gaps are always explicit. | M |
| NFR-REL-005 | Corrupted or incompatible imports are rejected with a clear message, without partial writes (transactional import). | M |
| NFR-REL-006 | Automatic daily database backup (7 kept). Restore works through the UI. | S |

## 5. Portability and compatibility

| ID | Requirement | Prio |
|---|---|---|
| NFR-PORT-001 | Station runs on **Windows 10/11 x64** and **Linux x86-64** (Ubuntu 22.04+, Debian 12+, Fedora 39+; glibc ≥ 2.35). | M |
| NFR-PORT-002 | Station UI fully works in current **Chrome and Edge** (last 2 versions). Viewing (live, replay) works in current **Firefox** and **Safari** (iPadOS 17+). | M |
| NFR-PORT-003 | Any UVC camera with MJPEG, YUYV, GREY, NV12 or Y16 output works (`06-hardware-and-physical-setup.md`). | M |
| NFR-PORT-004 | Linux arm64 and macOS builds are *possible* (no platform assumptions in the core). Not release targets. | C |
| NFR-PORT-005 | Exported `.oosst` files open on any supported OS and, later, in browser-only analysis mode. | M |

## 6. Installability and operations

| ID | Requirement | Prio |
|---|---|---|
| NFR-INST-001 | One download per OS. **No admin rights** needed for the portable variant. No runtime dependencies other than a browser. | M |
| NFR-INST-002 | Starting the app opens the UI in the default browser automatically. A clear console or tray message shows the URL. | M |
| NFR-INST-003 | All data lives in one data directory (`16-data-model-and-storage.md` §2). Portable mode keeps everything next to the executable. | M |
| NFR-INST-004 | Updates are manual (download new version). DB migrations run automatically, with a backup taken first. | M |
| NFR-INST-005 | Linux: a clear diagnostic when camera or audio permissions are missing (`video`/`audio` groups). | S |

## 7. Usability and accessibility

| ID | Requirement | Prio |
|---|---|---|
| NFR-USA-001 | A first-time user completes hardware setup and calibration with the wizards in ≤ 20 minutes, without reading external documentation. | S |
| NFR-USA-002 | The Live view in Distance mode is readable at 3 m: score digits ≥ 72 px on a 15″ 1080p screen. | M |
| NFR-USA-003 | All main actions are reachable by keyboard. Shortcuts are configurable and listed in-app. | M |
| NFR-USA-004 | WCAG 2.1 AA contrast. A colour-blind-safe palette is available for every colour-coded visualisation. | S |
| NFR-USA-005 | Every error message says what happened and what to do next. No silent failures. | M |
| NFR-USA-006 | Touch-friendly coach UI (hit targets ≥ 44 px) on tablets. | M |

## 8. Maintainability and quality

| ID | Requirement | Prio |
|---|---|---|
| NFR-MAIN-001 | All domain logic lives in `oosst-core` (pure, deterministic, no `unsafe`). Adapters contain no domain rules. | M |
| NFR-MAIN-002 | Line coverage of `oosst-core` ≥ 85 %. Every FR covered by a test (`19-testing-and-quality.md` §5). | M |
| NFR-MAIN-003 | Defaults defined once (settings schema). No duplicated constants in UI code. | M |
| NFR-MAIN-004 | CI on Windows and Linux runs every gate on every pull request. | M |
| NFR-MAIN-005 | The spec in `/docs` is updated in the same pull request as the behaviour change. | M |
| NFR-MAIN-006 | Recomputation is deterministic: the same inputs and core version give identical derived data on all platforms (native and WASM), following the determinism rules in `14` §1, principle 8. | M |

## 9. Security and privacy

| ID | Requirement | Prio |
|---|---|---|
| NFR-SEC-001 | The station binds to localhost by default. LAN access is opt-in, with pairing and roles. | M |
| NFR-SEC-002 | No outbound network traffic: no telemetry, no update checks unless explicitly enabled. | M |
| NFR-SEC-003 | All API inputs are validated (schemas). No user-supplied file paths. Strict CSP. | M |
| NFR-SEC-004 | Client tokens are stored hashed and can be revoked. | M |
| NFR-SEC-005 | Dependency vulnerability and licence audit in CI. | M |
| NFR-SEC-006 | Physiological data (future) is excluded from exports unless the user opts in. | S |

## 10. Internationalisation

| ID | Requirement | Prio |
|---|---|---|
| NFR-I18N-001 | All user-visible strings are in a message catalogue (ICU MessageFormat). English is complete at v1.0. | M |
| NFR-I18N-002 | Locale-aware number and date formats. Units are always metric. | M |
| NFR-I18N-003 | Adding a language needs no code changes (catalogue file only). Slovenian is planned. | S |
| NFR-I18N-004 | Voice cues come as per-language clip sets, with speech synthesis as the fallback. | C |

## 11. Data and compatibility

| ID | Requirement | Prio |
|---|---|---|
| NFR-DATA-001 | Schema versioned (`user_version`). Forward-only migrations, each tested with fixture databases from every previous release. | M |
| NFR-DATA-002 | Within a major version, newer apps read older `.oosst` files. Older apps reject newer files with a clear message. | M |
| NFR-DATA-003 | Storage ≤ 50 MB per 90-minute session with default settings. | S |
