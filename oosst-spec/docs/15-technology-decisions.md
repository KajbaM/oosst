# 15 — Technology Decisions (ADRs), including the WASM vs Native Analysis

Each decision is recorded as an Architecture Decision Record (ADR): context, options, decision, consequences. These decisions are **recommendations made before implementation**. They can be revisited, but changing one requires a new ADR that supersedes the old one.

---

## ADR-001 — Runtime architecture: native station + web UI, with a shared core compiled to native and WASM

### Context
- Previous prototypes used a native C++/OpenCV engine with a browser UI served over HTTP. The user prefers a **portable, web-based UI** and asked whether **WebAssembly** (running everything in the browser) makes more sense.
- Hard requirements that affect the decision:
  1. 100 fps (up to 250) capture from a **monochrome global-shutter UVC camera**. Such cameras often expose GREY/Y8 formats, sometimes only those.
  2. **Dynamic, complete camera controls** (a user "keep" item): exposure, **gain**, **exposure auto priority**, everything the driver offers.
  3. Audio/video alignment to ±5 ms or better.
  4. A coach view on a second LAN device in v1.
  5. Windows and Linux laptops.
  6. Future BLE and serial sensors.
  7. Easy installation.

### Options

| | A. Browser-only (PWA + WASM) | B. Native C++/OpenCV + web UI (previous approach) | **C. Hybrid: Rust core → native station + WASM in the UI** | D. Desktop shell (Electron/Tauri) + WASM or native core |
|---|---|---|---|---|
| 100 fps capture | Possible in Chrome/Edge; Chromium has no fps cap. The Windows mode matcher favours resolution over fps, so values must be pinned to exact. | Yes | Yes | Electron: as A. Tauri on Linux uses WebKitGTK, with known media and getUserMedia defects. |
| **Mono GREY/Y8 cameras** | ✗ **Chromium supports no 8-bit GREY/Y800 format on Windows or Linux.** Only Y16, YUY2, MJPEG, NV12… A GREY-only camera shows **zero** usable formats. | ✓ | ✓ (native V4L2/MF, all formats) | As A (browser engine) or native |
| **Camera controls** | Partial: exposure time and mode, brightness, contrast, focus, WB, zoom. **No gain** (on Windows "exposureCompensation" is really gain), **no exposure-auto-priority**, **no enumeration of all UVC controls** (WebUSB cannot claim UVC interfaces). | ✓ Full (V4L2 / DirectShow-KS) | ✓ Full | Native only |
| Timing | VideoFrame timestamps use the capture clock. Audio uses the AudioContext clock. Mapping goes through `getOutputTimestamp` and rVFC `captureTime`. Input latency is not reliably exposed. ±5 ms is *plausible but unproven*. | Good, if driver timestamps are used | **Best**: driver and ADC timestamps on one monotonic clock | As A or C |
| Frame-access support | Chrome/Edge (MediaStreamTrackProcessor since v94), Safari 18; **not Firefox** (2026) | n/a | n/a | — |
| Coach view on LAN | Needs a relay or WebRTC signalling. A LAN HTTP origin is not a secure context, so several APIs are blocked there. | ✓ Simple (served by the engine) | ✓ Simple | Needs an embedded server anyway |
| Future sensors | Web Bluetooth: Windows OK; **Linux behind a flag**; secure context required | Native BLE / serial | Native BLE / serial (+ optional browser bridge) | Mixed |
| Install | Zero install (best) | Build or packaging pain (OpenCV on Windows) | One executable per OS, no runtime dependencies | Large installers (Electron) or WebKitGTK gaps (Tauri) |
| Memory and thread safety | JS/WASM sandbox | ✗ Data races were a recurring defect | ✓ Rust ownership and Send/Sync | — |
| One algorithm implementation everywhere | ✓ | ✗ (C++ engine + JS UI duplicated metrics) | ✓ The **same core** runs in the station and the UI via WASM | Possible |
| Offline analysis without the station | ✓ | ✗ | ✓ (PWA + core-wasm + sqlite-wasm), later | ✓ |

### Decision
**Option C.**
- **`oosst-core`** is written in **Rust** as a pure library and compiled to **native code** and to **WASM**.
- **`oosst-station`** is a native Rust executable. It owns all devices, real-time processing and storage. It serves the **web UI** over HTTP and WebSocket to the local browser and to LAN clients.
- **`oosst-web`** is a TypeScript UI that uses **core-wasm** for client-side computation: replay recomputation, what-if analysis, and offline analysis of exported sessions.
- **Browser-only capture** (topology E in `14-system-architecture.md` §7) is kept as an **experimental later milestone** for zero-install trials, documented with its limitations: no GREY-only cameras, limited controls, Chromium-only.

### Consequences
- Users download one executable (Windows `.exe`/zip, Linux AppImage/deb). The UI is "just a web page" on any device, which satisfies "portable and web-based".
- Native adapters must be written for Linux V4L2 and Windows Media Foundation/KS. This is the main engineering cost; mitigate it with a thin camera-adapter trait and the simulator.
- WASM gives value immediately: one scoring and metrics implementation, and offline analysis later. It also keeps the path to a pure-web future open.
- **Re-evaluate** this decision if Chromium adds GREY support and camera-control coverage (gain, auto-priority), *and* Linux Web Bluetooth ships by default.

---

## ADR-002 — Implementation language: Rust (core + station)

### Context
The previous C++ attempts suffered from data races, unsafe shared state, a painful OpenCV build on Windows, and no shared code with the UI. The core must compile to WASM.

### Options
- **C++20 + Emscripten.** Mature computer-vision ecosystem (OpenCV). Emscripten is fine. Thread safety is manual; Windows packaging is harder.
- **Rust.** Memory and thread safety at compile time. First-class `wasm32` targets (`wasm-bindgen`). Mature crates: `cpal` (audio, WASAPI/ALSA), `axum`/`tokio` (HTTP/WS), `rusqlite` (SQLite), `serde`/`schemars` (settings schema), `btleplug` (BLE, later), `v4l`/`v4l2-sys` (Linux camera), `windows` (Media Foundation/KS), `zstd`, `criterion`, `proptest`.
- **Go / C# / Python.** Weaker WASM or real-time story, or packaging issues.

### Decision
**Rust** (stable toolchain; edition 2021 or newer) for `oosst-core`, `oosst-wasm` and `oosst-station`.

### Consequences
- The computer-vision needs are narrow: threshold, morphology, connected components, moments, radial edge sampling, circle fitting, gradient Hough and NCC. They are **implemented in the core** without OpenCV (ADR-006).
- Developers and AI agents must follow Rust idioms: no `unsafe` in the core; ownership-based concurrency with channels; no shared mutable state.

---

## ADR-003 — UI stack: TypeScript + React + Vite, Canvas rendering, uPlot charts

### Context
The UI must be maintainable by AI coding agents and must render traces at 60 Hz with exact geometry. The previous UI was hand-written vanilla JS pages with duplicated logic.

### Decision
- **TypeScript (strict)** + **React** (function components and hooks) + **Vite**. React is chosen for its very large ecosystem and its familiarity to AI coding agents.
- **State:** a small store (for example Zustand) for live session state. A typed protocol client (generated types from JSON Schema and Rust structs, for example `ts-rs` or `typeshare`).
- **Rendering:** framework-agnostic **renderer modules** in plain TypeScript on Canvas 2D (target, trace, shots) with layered canvases and incremental drawing. WebGL is optional later if needed. React only hosts the canvases.
- **Charts:** **uPlot** for time-series lanes (fast, small). Scatter/correlation charts use custom Canvas or uPlot.
- **UI primitives:** a headless component library (for example Radix UI) styled with project design tokens (CSS custom properties), to avoid a generic look.
- **i18n:** an ICU MessageFormat library (for example FormatJS / `react-intl`).
- **PWA:** a service worker for offline analysis mode (later).

### Consequences
- The renderers can be unit-tested and reused in the PDF and print pipeline (SVG output).
- Bundle size is about 300–500 kB gzipped plus core-wasm (target ≤ 1.5 MB).

---

## ADR-004 — Storage: SQLite library + `.oosst` session files

### Decision
A single **SQLite** database in WAL mode (`rusqlite`, bundled SQLite) holds everything. High-rate data is stored in chunked binary BLOBs (`16-data-model-and-storage.md`). A session export is a standalone SQLite file using the same schema.

### Rationale
- Transactional and crash-safe. One file.
- Readable everywhere: Rust, browser (sqlite-wasm), Python and pandas.
- Supports history queries across sessions.
- Avoids the custom-file sprawl and the data-loss bugs of the previous trace files.

---

## ADR-005 — Client transport: WebSocket (binary + JSON) + REST

### Decision
- One WebSocket per client for live channels and commands, with sequence-numbered per-channel streams and replay buffers (`17-api-and-protocol.md`).
- REST for resources and bulk data.
- Preview frames travel as **binary WebSocket messages, only while subscribed**.
- **No SSE and no MJPEG.**

### Rationale
- SSE is one-way, and the earlier ring-buffer implementation was buggy. MJPEG over HTTP holds server threads and has no backpressure.
- WebSocket provides bidirectional, binary, per-client backpressure and works in every browser.

---

## ADR-006 — Computer vision implemented in the core (no OpenCV runtime dependency)

### Decision
Detectors D1–D4, morphology, connected components, moments, circle fits and Hough are implemented in Rust in `oosst-core::vision`, with SIMD-friendly loops (auto-vectorisation and `wasm32` SIMD).

### Rationale
- Small, deterministic, identical on native and WASM. No 10 MB `opencv.js`. No OpenCV build pain on Windows.
- Accuracy can be controlled precisely (sub-pixel weighted moments, radial edge fit).

### Consequences
- More code to write and test. Mitigated by the synthetic-image test-suite (`19-testing-and-quality.md` §2.3).
- Developers may use OpenCV in **offline tools or notebooks** for comparison, but never in the product.

---

## ADR-007 — Packaging: single executable with embedded UI; system browser

### Decision
- The station embeds the built web UI. Launching it opens the default browser at `http://localhost:<port>/`.
- Installers: Windows zip (portable) + MSI; Linux AppImage + deb.
- No Electron or Tauri in v1.

### Rationale
- Smallest footprint, simplest LAN story, full engine-version control on the station side.
- A Chromium-based browser is recommended for the local UI, but **any modern browser** works for viewing. The UI uses no special browser APIs in station mode.

---

## ADR-008 — Licence

**Decision (2026-11-11):** OOSST is licensed under the **GNU Affero General Public License v3.0 or later** (SPDX `AGPL-3.0-or-later`). The full text is in `LICENSE` at the repository root. The Cargo workspace and `web/package.json` declare this identifier.

**Reason:** the licence keeps derivatives open. The station serves its UI over the network, and the AGPL makes sure that modified versions offered over a network also share their source.

**Consequences:**
- Dependencies must stay compatible with AGPL-3.0-or-later. The `cargo deny` allow list contains only permissive licences (MIT, Apache-2.0, BSD, ISC, Zlib, Unicode, CC0, BSL-1.0, and IJG for `jpeg-encoder`), and all of them are compatible. Do not add source-available, non-OSI licences (for example BUSL-licensed BLE libraries).
- AGPL §13: a station that users reach over a network must offer them the corresponding source. The About page (FR-SET-010) must show the licence and a link to the source of the running version before the first release.

## ADR-009 - Experimental native threshold audio adapter

**Decision (2026-11-02):** use the MIT-licensed `om-fork-miniaudio` 0.12 binding for the first native threshold capture adapter. It bundles its C backend and builds without the ALSA development package absent on the implementation machine. The older `miniaudio` binding conflicted with V4L2's clang bindings; the maintained fork compiles alongside it.

The adapter requests mono float samples at 48 kHz and a 256-frame period. The callback only timestamps and enqueues into a bounded lock-free sample queue and updates counters. A worker runs the pure-core absolute-threshold/hysteresis/refractory detector. Only the session actor accepts and scores a trigger, using a bounded camera observation history and bracketing interpolation. Capture and pending-candidate cancellation are explicit.

**Limits:** callback-estimated period times, not calibrated ADC timestamps; camera arrival times, not normalized mid-exposure; enumeration-scoped input IDs; in-memory settings and decisions. No claim is made for OS processing disablement, the audio clock model, high-pass/adaptive floor, refined onset, fingerprints, snippets, or full G1-G7/latency acceptance. These remain required by docs 09 and 19. The adapter can be replaced without changing the pure detector or session rules.

## ADR-010 - First durable session library and recorded-shot replay

**Decision (2026-11-03):** use bundled SQLite through `rusqlite`, a single dedicated writer, WAL, `synchronous=FULL`, versioned initial migration and UUID-v7 session identities. History read APIs use separate read-only connections. The actor records accepted/published trace points with stable episode origins, forces a commit for shots/lifecycle changes before publishing, and flushes other samples at least every second in normal operation. Failed writes pause the session and do not publish an uncommitted shot; startup labels interrupted sessions recovered.

The first implementation stores version-1 `session`, `shot` and `aim_sample` rows, with version-stamped JSON metadata and target snapshots, rather than claiming the full normative schema in doc 16 is implemented. Incompatible/unrelated databases are rejected before migration. Future schema expansion must migrate this library, not recreate it. The library uses doc 16's path, with `OOSST_HISTORY_PATH` for tests/isolated use.

Shared-core group analysis and explicitly raw/time-weighted per-shot measurements feed a read-only History UI. The existing WASM trace renderer loads recorded samples for progressive replay, colors, ghost and zoom. This does not complete profiles, audit, rejected raw streams, binary stream chunks, backups, export/import, the complete SCATT metric registry or historical comparison tools. Older memory-only sessions cannot be retroactively recovered.
