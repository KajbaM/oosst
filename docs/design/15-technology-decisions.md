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
- **Rust.** Memory and thread safety at compile time. First-class `wasm32` targets (`wasm-bindgen`). Mature crates: `cpal` (audio, WASAPI/ALSA; ADR-009 selected miniaudio), `axum`/`tokio` (HTTP/WS), `rusqlite` (SQLite), `serde`/`schemars` (settings schema), `btleplug` (BLE, later), `v4l`/`v4l2-sys` (Linux camera), `windows` (Media Foundation/KS), `zstd`, `criterion`, `proptest`.
- **Go / C# / Python.** Weaker WASM or real-time story, or packaging issues.

### Decision
**Rust** (stable toolchain; edition 2021 or newer) for `oosst-core`, `oosst-wasm` and `oosst-station`.

### Consequences
- The computer-vision needs are narrow: threshold, morphology, connected components, moments, radial edge sampling, circle fitting, gradient Hough and NCC (NCC is not in the product, `21` §12). They are **implemented in the core** without OpenCV (ADR-006).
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

*Implementation (checked 2027-01-01):* the production dependencies are React, uPlot and `lucide-react`. The stores are own modules with `useSyncExternalStore`, the primitives are own components, and `web/src/i18n.ts` is the message catalogue. The settings schema is generated; the protocol types in `web/src/types.ts` are written by hand. There is no service worker.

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
Detectors D1–D3, morphology, connected components, moments, circle fits and Hough are implemented in Rust in `oosst-core::vision`, with SIMD-friendly loops (auto-vectorisation and `wasm32` SIMD).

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

**Limits at the time of this decision (later changes removed most of them; `09` has the current state):** callback-estimated period times, not calibrated ADC timestamps; camera arrival times, not normalized mid-exposure; enumeration-scoped input IDs; in-memory settings and decisions. No claim is made for OS processing disablement, the audio clock model, high-pass/adaptive floor, refined onset, fingerprints, snippets, or full G1-G7/latency acceptance. These remain required by docs 09 and 19. The adapter can be replaced without changing the pure detector or session rules.

## ADR-010 - First durable session library and recorded-shot replay

**Decision (2026-11-03):** use bundled SQLite through `rusqlite`, a single dedicated writer, WAL, `synchronous=FULL`, versioned initial migration and UUID-v7 session identities. History read APIs use separate read-only connections. The actor records accepted/published trace points with stable episode origins, forces a commit for shots/lifecycle changes before publishing, and flushes other samples at least every second in normal operation. Failed writes pause the session and do not publish an uncommitted shot; startup labels interrupted sessions recovered.

The current schema is in `16`; this paragraph and the next one tell the state of 2026-11-03. The first implementation stores version-1 `session`, `shot` and `aim_sample` rows, with version-stamped JSON metadata and target snapshots, rather than claiming the full normative schema in doc 16 is implemented. Incompatible/unrelated databases are rejected before migration. Future schema expansion must migrate this library, not recreate it. The library uses doc 16's path, with `OOSST_HISTORY_PATH` for tests/isolated use.

Shared-core group analysis and explicitly raw/time-weighted per-shot measurements feed a read-only History UI. The existing WASM trace renderer loads recorded samples for progressive replay, colors, ghost and zoom. This does not complete profiles, audit, rejected raw streams, binary stream chunks, backups, export/import, the complete classic metric registry or historical comparison tools. Older memory-only sessions cannot be retroactively recovered.

## ADR-011 - Status tray indicator: `ksni` (StatusNotifierItem over D-Bus)

**Decision (2026-11-12):** the station shows its tray icon (NFR-INST-002) with the `ksni` crate on Linux (0.3 at the decision, 0.4 since 2026-12-26). `ksni` is a pure-Rust StatusNotifierItem and `com.canonical.dbusmenu` service over D-Bus (`zbus`). It needs no GTK and no C library. It runs as a task on the station's tokio runtime. The dependency is Linux-only (`[target.'cfg(target_os = "linux")'.dependencies]`).

**Options that we examined:**

| Option | Linux mechanism | System libraries | Licence | Result |
|---|---|---|---|---|
| `ksni` 0.3.7 | StatusNotifierItem over D-Bus (`zbus`) | none | Unlicense | **Selected** |
| `tray-icon` 0.26 | libappindicator or libayatana-appindicator through GTK 3 | GTK 3 and an appindicator library at build and run time; a GTK main loop thread | MIT OR Apache-2.0 | Rejected: GTK build and run dependency (not installed on the reference machine), larger package, own event loop |
| `tray-item` 0.10 | `ksni` or libappindicator | depends on the backend | MIT | Rejected: an extra layer over `ksni` with fewer controls |
| Own StatusNotifierItem service on `zbus` 6 | D-Bus | none | MIT | Rejected for now: about 400 more lines to write and test |

**Reason:**
- KDE Plasma, COSMIC, GNOME (with the AppIndicator extension), Xfce and most other Linux desktops show StatusNotifierItem icons. The legacy XEmbed tray is not supported.
- No GTK: the AppImage and `.deb` packages (ADR-007) need no extra system libraries. The build needs no `-dev` packages.
- The tray runs on the existing tokio runtime, so no new thread or event loop is necessary.

**Licence and `cargo deny`:**
- `ksni` uses the Unlicense, a public-domain dedication. The FSF lists it as compatible with the GPL, so it is compatible with AGPL-3.0-or-later (ADR-008). `deny.toml` allows the Unlicense only for the `ksni` crate.
- The tray adds 27 crates to `Cargo.lock` (`zbus`, `zvariant` and helpers; `uds_windows` is for Windows only and is not built). All of them, except `ksni`, use MIT or Apache-2.0.
- RustSec marks `zvariant`, `zvariant_derive` and `zbus_names` 5.x as unmaintained (RUSTSEC-2026-0370, -0371, -0372), because `zbus` 6 merged them. No security advisory applies. `deny.toml` ignores these three IDs with a reason. Remove the entries when `ksni` uses `zbus` 6. If that does not occur, replace `ksni` with an own service on `zbus` 6.
- *Refined 2026-12-26.* The station uses `ksni` 0.4 with `zbus` 6. The three `zvariant` and `zbus_names` crates are not in `Cargo.lock` any more, and `deny.toml` ignores no advisory. `NFR-REL-019` and `NFR-PERF-011` use the same `zbus`.

**Binary size:** the release station binary increases from 18.7 MB to 23.7 MB (text segment +3.5 MB, without LTO). Most of this is `zbus` generic code.

**Behaviour:**
- The icon shows one of four states: Ready (no session runs), Session runs, Session paused, and Camera lost (the selected camera is lost; this state has priority and asks for attention). The tray task reads the session status from the latest `state` message of the stream hub and the camera link status once per second. It never sends to the session actor (A4, A5).
- The menu shows the state, Open UI and Quit. A click on the icon also opens the UI. Open UI uses the same browser call as the start (ADR-007).
- Quit and Ctrl-C stop the station in the same way: the session actor commits the open session data, checkpoints the WAL, closes the history library and stops. A session that was open shows as `recovered` at the next start (docs/12 §2). The stop requests of the operating system do the same (NFR-REL-012).
- `--no-tray` or `OOSST_NO_TRAY=1` disables the tray. Tests and the Playwright stations use this. When no D-Bus session bus or no StatusNotifierWatcher is available, the station logs one warning and continues without a tray.

**Consequences:**
- Windows has its tray from ADR-021 (Win32 notification area icon through the `windows` crate; `tray-icon` was rejected there). macOS has no tray (docs/21 Q-PLAT-1). The pure tray model in `oosst-station/src/tray.rs` is the same for each platform.
- Tray texts are English only. They are not in the UI i18n catalogue.

## ADR-012 - LAN access, roles and pairing

**Decision (2026-11-13):** the station grants roles from the socket peer address and from client tokens. It checks each command and each REST route against one permission table. Pairing uses a PIN or a QR code that the owner starts. The product has no HTTPS (docs/21 Q-NET-1). Change `m7-network-pairing` implements this ADR in steps. `docs/17` §2 tells what the station does now.

**Roles:**
- A client without a token is `owner` only when its socket peer address is loopback and the `Origin` and `Host` checks pass (docs/14 §9). The station does not read `X-Forwarded-For`, `Forwarded` or other headers for this decision. A reverse proxy on the same host therefore makes each client `owner`. Do not put the station behind a proxy.
- A non-loopback peer needs a valid client token. Its role is the role stored with the token: `coach` or `viewer`. *Refined 2026-12-20 (docs/21 Q-PI-4):* on a station with `--headless`, the owner claim gives one remote client a token with the role `owner`. No other remote client gets `owner`.
- A non-loopback peer without a token gets only the UI files, `GET /api/v1/info` and the pairing endpoints. Each other route gives 401 `unauthorized`.

**Permission table:**
- One static table in the station gives the allowed roles of each command name (docs/17 §3.7) and of each REST route.
- A REST route has one of four classes: `public` (no role necessary), `read` (each role), `coach` (owner and coach) and `owner` (owner only).
- The station refuses a command or a route that has no table entry, unless the client is `owner`. Thus a new route or command is owner-only until somebody adds it to the table.
- The WebSocket `cmd` and `POST /api/v1/session/action` use the same check in `session_api::command`. A refused `cmd` gets `ack` with `error.code` `not_allowed`. A refused REST request gets 403 `not_allowed`.
- A coach can change settings, except the keys `network.*` and `station.*`, and except the Data endpoints (M8).
- `welcome.data.permissions` lists the command names that the client can send. The UI uses the list to hide controls. The UI is never the enforcement.

**Pairing:**
- The owner starts a pairing and chooses the role. The station makes a 6-digit PIN and a one-time token. Both are valid for `network.pairing_ttl_s` (default 300 s).
- The remote client cannot choose its role. A pairing request that names a role gets 400 `invalid_args`.
- 5 wrong PINs end the pairing. The station accepts 1 PIN attempt per second per IP address. An attempt within 1 s of the last attempt from the same address gets 429 without a PIN check.
- The station keeps the open pairings in memory, in a module with an injected clock and random source. PINs and tokens come from the OS random source.

**Client tokens:**
- A client token is a 128-bit random value. The station stores only its SHA-256 hash in the table `paired_client` (docs/16 §4.5). A slow password hash is not necessary, because the token has 128 random bits. The comparison is constant time.
- The client keeps the token in localStorage (`oosst.v1.client_token`). It sends the token in `hello.data.token` and in the `Authorization: Bearer` header.
- An `<img>` or `<audio>` element cannot send an `Authorization` header. Pairing completion therefore also sets the cookie `oosst_token_<port>` (`HttpOnly`, `SameSite=Strict`, `Path=/api/v1`). The station accepts the cookie for GET requests only. A state-changing request needs the `Bearer` header and must pass the `Origin` check. *Refined 2026-11-15:* the cookie has `Max-Age` 1 year, so it stays after a browser restart. Revoke refuses it at once. *Refined 2026-12-29:* the name has the port of the station (FR-NET-015).
- The owner can revoke a client. Revoke deletes the row and closes the open sockets of that client with `error` `revoked`.

**Options that we examined:**

| Option | Result |
|---|---|
| Owner from the peer address plus the `Origin`/`Host` checks | **Selected.** A remote client cannot make a loopback socket. |
| Owner from a header (`X-Forwarded-For`) or from a client claim | Rejected: a remote client can send each header. |
| A test flag that treats loopback as remote | Rejected: a flag like this can weaken the owner rule in a release build. Tests that need another role use a test-only seam that exists only in the test build. |
| User accounts with passwords | Rejected: out of scope for v1 (docs/00). |
| Tokens stored in clear text | Rejected: a copy of the library would give access. |
| Mandatory HTTPS | Rejected for v1 (Q-NET-1). The optional HTTPS of FR-NET-007 was removed on 2026-12-15 (docs/21 §12). |

**Consequences:**
- The UI hides controls from `welcome.data.permissions`. The station refuses the command also when a client sends it without the UI.
- An older OOSST refuses a library with a newer schema version (docs/16 §1). For a downgrade, the user restores the backup that the migration made.
- Existing installations keep `network.lan_enabled` false. Nothing changes until the owner turns LAN access on.

## ADR-013 - mDNS, QR code and network-interface libraries

**Decision (2026-11-13):** for LAN access (ADR-012, FR-NET-001, FR-NET-003, FR-NET-004) the station uses these crates. The station adds each crate with the task that first uses it. `cargo deny check` must pass at that time.

| Crate | Use | Licence (crates.io, 2026-11-13) |
|---|---|---|
| `mdns-sd` 0.21 | Pure-Rust mDNS/DNS-SD responder for `_oosst._tcp` | Apache-2.0 OR MIT |
| `qrcode` 0.14 | QR code as SVG, made on the station (`qr_svg`, docs/17 §4.8) | MIT OR Apache-2.0 |
| `if-addrs` 0.15 | List of the network interfaces and their addresses | MIT OR BSD-3-Clause |
| `sha2` | SHA-256 of the client tokens | MIT OR Apache-2.0 |

The versions are those of the decision; `Cargo.toml` has the current versions. A hub also uses `mdns-sd` to find the stations (ADR-023).

**Reason:**
- All four licences are on the `deny.toml` allow list and are compatible with AGPL-3.0-or-later (ADR-008).
- All four are pure Rust. They need no system library and no `-dev` package.
- The station makes the QR SVG, so the web UI needs no QR library.
- `sha2` is already in `Cargo.lock` as a dependency of other crates.

**mDNS and A14:**
- The station sends mDNS packets only while `network.lan_enabled` and `network.mdns` are both true.
- mDNS sends link-local multicast to `224.0.0.251` and `ff02::fb`, port 5353. A router does not forward these packets. The station does not connect to a remote host.
- Thus mDNS is not an outbound network connection in the sense of A14 and NFR-SEC-002. The owner turns LAN access on explicitly.

**Interface list:**
- A background task reads the interface list every 10 s and replaces the `Host` and `Origin` allow-lists atomically. A DHCP change thus works without a restart.

**Station (2026-11-15):**
- `mdns-sd` 0.21.7 is used without its default features, with the feature `logging` only. The station uses the blocking API, so the `async` feature is not necessary. The crate adds `flume`, `socket-pktinfo`, `spin`, `lock_api` and `scopeguard` (MIT, or MIT OR Apache-2.0). `cargo deny check` passes.
- The responder announces IPv4 addresses only, without loopback. It updates the addresses itself (`enable_addr_auto`) and checks the interfaces every 10 s.

**Options that we examined:**

| Option | Result |
|---|---|
| `mdns-sd` | **Selected**: pure Rust, responder and browser, maintained |
| Avahi over D-Bus | Rejected: Linux only, needs the Avahi daemon |
| QR code drawn in the web UI | Rejected: a second library in the web bundle, and the QR payload must leave the station anyway |
| `local-ip-address` | Not selected: `if-addrs` gives each interface with its addresses and netmask, which is sufficient |

## ADR-014 - Held runs in the core trace and in the aim stream

**Decision (2026-11-16):** after the post-shot window, the trace is held until the re-arm rule of docs/08 §7 releases it. While the trace is held, the core `LiveTrace` keeps the aim samples inside the canvas as **held runs**. The station records them in the `aim.v1` stream. Each aim sample of a camera session is thus in the stream, also while the trace is held.

**Reason:**
- The run boundaries are domain logic (A1, A2). A gap longer than `trace.trace_gap_ms` starts a new held run. The WASM trace of the client gets the same rule.
- A shot that the user promotes while the trace is held needs its own samples (FR-TRK-002, docs/09 §5.3). Before this decision, the station dropped these samples, and the promoted shot showed the trace of the shot before it.
- The session actor stays the single writer (A5). It keeps the time span of each run and the recorded samples of the last 120 s in memory. A promote does not read the database.

**Consequences:**
- The `aim.v1` stream has more samples. At 100 fps a sample is 28 bytes, about 2.8 KB/s while the trace is held.
- The live display does not change. The held runs are not drawn.
- There is no schema change. A held run is a stream segment with its own `episode_start_us`.
- Sessions recorded before this decision have no held runs. Their promoted shots are not repaired.

**Options that we examined:**

| Option | Result |
|---|---|
| Held runs in the core trace | **Selected**: one rule for the station and the client (A1) |
| The station keeps the dropped samples | Rejected: the run boundaries are domain logic |
| Read the samples of a promoted shot from the database | Rejected: the actor must not wait for storage (A5) |

## ADR-015 - Browser signal output

**Status:** accepted (2026-11-19). Proposed on 2026-11-17 (FR-MOD-004, change `m7-modes-presets`). The manual test of task 10.3 passed on 2026-11-19.

**Decision:** each client plays the signals of a session itself. The station never plays a signal. The client schedules each `signal.cue` at its cue time, converted to the client clock with the ping/pong offset (`17` §3.8). Beeps use the Web Audio API. Voice cues use the Web Speech API (speech synthesis). The light frame is a frame on the live view. The product ships no recorded voice clips in M7.

**Rules:**
- The client converts `t_us` to its clock as `t_us + session_offset_us − offset` (`17` §3.9). When a new clock sample changes this time by more than 2 ms before the cue time, the client schedules the cue again.
- A beep starts on the Web Audio clock. The client maps its clock to the audio clock with `AudioContext.getOutputTimestamp()`, so the output latency of the audio device is included. The beep patterns are in `12` §3.3.
- The ±20 ms rule of FR-MOD-004 applies to the scheduled start of a beep and of a light frame. Speech synthesis has a start delay that the client cannot control. Voice cues therefore have a lower accuracy.
- **Autoplay rule.** A browser starts audio only after a user gesture on the page. Until the first gesture, the client shows the button "Turn on sound". The first click, touch or key press on the page turns the sound on.
- The client counts each cue that it cannot play, with a reason, and shows the count (A10). Examples: the sound is not on yet, the browser has no Web Audio, the cue came too late.

**Options that we examined:**

| Option | Result |
|---|---|
| The client schedules the cue with the clock offset | **Selected**: the network delay does not go into the ±20 ms budget |
| The station sends the cue at its time, and the client plays it at once | Rejected: the network jitter goes straight into the ±20 ms budget |
| The station plays the signals on the station computer | Rejected: the station has no audio output, and a remote client needs its own signals |
| `<audio>` elements with recorded beep files | Rejected: an `<audio>` element has no exact start time |
| Recorded voice clips | Not in M7: speech synthesis is the documented fallback (`12` §3.3). A later change can add clips |

**Consequences:**
- Two clients on one station play a cue within the clock-offset error of each client.
- A client that has no gesture yet plays no beep. It shows the light frame and counts the beep.
- E2E tests do not listen to audio. They compare the scheduled times of two clients.

## ADR-016 - Rank order of the LAN addresses and the QR code host

**Decision (2026-11-19, FR-NET-003, FR-SET-008, change `qr-address-selection`):** the station puts its LAN addresses in a rank order. The QR codes use the address that the owner selects in `network.qr_host`, else the first address of the rank order.

**Problem:** the station sorted the LAN host names as text. On a laptop with Docker, the QR code used `172.17.0.1` (`docker0`). A phone on Wi-Fi could not open that address.

**Rank order:** the sort key is the kind, the route metric, the interface name and the address.

| Rank | Kind | Rule |
|---|---|---|
| 0 | `default_route` | The interface has an IPv4 default route in `/proc/net/route` (destination and mask `00000000`, flag `RTF_UP`). A lower metric comes first. |
| 1 | `lan` | Another IPv4 address that is not loopback. |
| 2 | `virtual` | The interface name starts with `docker`, `br-`, `veth`, `virbr`, `vmnet`, `vboxnet`, `lxcbr`, `lxdbr`, `podman`, `cni`, `flannel` or `cali`, or the address is link-local (`169.254.0.0/16`). |
| 3 | `mdns` | `<first label of the host name>.local`. |
| 4 | `host_name` | The host name. |

- The refresh task of ADR-013 reads the route table with the interface list, every 10 s. The request path does no system call.
- One address on two interfaces is listed once, with its best rank.
- When the station cannot read `/proc/net/route`, no address gets rank 0, and the station logs a warning. Only Linux has this file (Q-PLAT-2).

**QR code host:**
- `network.qr_host` holds an IPv4 address or a host name, without the port. `null` is "Automatic". It applies live.
- When the station has the selected host now, both QR codes use it. Else they use the first address of the rank order. A missing host does not stop a pairing.
- The station does not refuse a host that it does not have now, because DHCP can change the addresses.

**Options that we examined:**

| Option | Result |
|---|---|
| Default route first, then a prefix list, plus an owner choice | **Selected**: correct for unknown interface names, and the owner can correct it |
| A prefix list only | Rejected: an unknown virtual interface name still sorts as text |
| A test connection from a remote device to each address | Rejected: the station has no remote peer, and A14 forbids outbound connections |
| A `host` field on `POST /api/v1/pairing/start` only | Rejected: the URL QR code also needs it, and the owner must select it again after each reload |
| Store the interface name | Rejected: the owner sees URLs, and `<host>.local` has no interface |

**Consequences:**
- The order of `urls` in `GET /api/v1/network` changes. Clients must not depend on the order (`17` §5).
- A VPN interface such as `wg0` gets rank 1. The owner can select another address.
- A station build before this change refuses a settings file with `network.qr_host` (appendix A).

## ADR-017 - Linux release packages and third-party notices

**Status:** Accepted (2026-11-21, `distribution-packaging`, NFR-INST-007).

**Context:** OOSST 1.0 needs packages that a non-technical user installs and starts. The station is already one executable with the web UI embedded (ADR-007). The release needs the third-party licences and a software bill of materials (SBOM).

**Decision:**
- `cargo xtask package linux` makes three artifacts from one release build on Ubuntu 22.04 (glibc 2.35): `oosst-<version>-linux-x86_64.tar.gz`, `oosst_<version>_amd64.deb` (built with `dpkg-deb` from a staged tree with a desktop file and an icon from `packaging/linux/`), and `oosst-<version>-x86_64.AppImage` (built with `appimagetool` from an AppDir). `SHA256SUMS` lists them.
- *Added 2026-12-19 (change `raspberry-pi-station`, NFR-INST-009):* on an arm64 host the same command makes `oosst-<version>-linux-aarch64.tar.gz` and `oosst_<version>_arm64.deb`, and no AppImage. The release workflow builds them on `ubuntu-22.04-arm` (glibc 2.35), so the binary runs on Raspberry Pi OS 12 (glibc 2.36). Their lines go into the one `SHA256SUMS` of the release. A failed arm64 build does not stop the x86-64 release.
- The deb depends on `libc6 (>= 2.35)` only and recommends `libasound2`; the audio library loads ALSA at run time. No udev rule is installed; the Diagnostics view tells the user which device group (`video`, `audio`) is missing, with the command.
- `cargo xtask licenses` writes `THIRD_PARTY_LICENSES.txt` and `cargo xtask sbom` writes a CycloneDX 1.5 SBOM, both offline: the Rust crates are the normal-dependency closure of `oosst-station` and `oosst-wasm` from `cargo metadata`; the web packages are the production entries of `web/package-lock.json`.

**Options that we examined:**

| Option | Result |
|---|---|
| `dpkg-deb` and `appimagetool` driven by xtask | **Selected**: two standard tools, no extra Rust tool to install, full control of the desktop file |
| `cargo-deb` | Rejected for now: one more tool to install in CI for a small staged tree |
| A general release tool | Rejected: no AppImage, and no desktop file or group notes |
| `cargo about` and `cargo cyclonedx` | Rejected for now: they need installs and network access; the xtask reads the same data offline |

**Consequences:**
- The licence list has the SPDX expression of each component, not the full licence texts. A later release can add the texts.
- From release 0.8.0 (owner decision 2026-12-04), the release workflow also builds an experimental Windows zip (`cargo xtask package windows`). The zip has the camera adapter of ADR-019 since the change `windows-support`. ADR-022 has the msi. A smoke test (`packaging/windows/smoke-test.ps1`) starts the packaged station, starts a session and waits for 100 processed simulator frames. A failed Windows build does not stop the Linux release.

## ADR-018 - JPEG encoding in its own optimised crate

**Status:** Accepted (2026-11-28, CI repair, FR-CAP-011, A4).

**Context:** The dev profile builds third-party crates and `oosst-core` at `opt-level` 3 and the other workspace crates at `opt-level` 0, for debugging. The encoder of `jpeg-encoder` is generic over its writer, so Rust compiles it in the crate that names the writer type. In `oosst-station` at `opt-level` 0, one 640×480 grey frame took about 6 ms instead of about 1.3 ms. The simulated 100 fps MJPEG camera then fell behind on the CI runners: the flicker, record-raw and archive tests saw 45 to 74 fps.

**Decision:** The crate `oosst-codec` has non-generic JPEG functions (`encode_luma`). The station calls them for the preview frames and the simulated camera. The workspace `Cargo.toml` builds `oosst-codec` at `opt-level` 3 in dev builds. The other workspace crates stay at `opt-level` 0.

**Options that we examined:**

| Option | Result |
|---|---|
| A small crate with non-generic wrappers, optimised in dev builds | **Selected**: the station stays at `opt-level` 0 for debugging |
| `opt-level` 1 for `oosst-station` in dev builds | Rejected: worse debugging for all station code |
| JPEG encoding in `oosst-core` | Rejected: a new dependency in the pure core (A1) |

**Consequences:**
- New generic codec code that runs per frame goes into `oosst-codec`.
- Debug assertions and overflow checks stay on in `oosst-codec`.

## ADR-019 - Windows camera adapter: Media Foundation through the `windows` crate

**Status:** Accepted (2026-12-04, project owner; proposed 2026-12-01, `windows-support`, NFR-PORT-001, Q-PLAT-2).

**Context:** On Windows, the station has no native camera adapter. The capture boundary (`FrameSource`, docs/18 §2) needs the native frame bytes, a driver timestamp on a clock that the station can read (A7), and the KS camera controls (docs/14 §8.2). The microphone already uses miniaudio, which has a WASAPI backend.

**Decision:** The Windows camera adapter uses Media Foundation (`IMFSourceReader`; the capture thread waits for each sample of the asynchronous reader) and the KS interfaces `IAMCameraControl` and `IAMVideoProcAmp`, through the `windows` crate. The station enables only the needed crate features. The pure mapping code (formats, USB identity, exposure units, time units, control table) is in a module that compiles on every platform, so the Linux CI tests it. Audio stays on miniaudio (WASAPI shared mode).

**Options that we examined:**

| Option | Result |
|---|---|
| Media Foundation with the `windows` crate | **Selected**: native frames, the device timestamp (QPC), all KS controls |
| `nokhwa` | Rejected: it hides the sample time and the device timestamp, and has no full KS control model |
| `windows-sys` only | Rejected: no COM interface wrappers; each `IMF*` call needs hand-written vtables |
| DirectShow capture | Rejected: older API; Media Foundation is the current capture API of Windows 10 and 11 |
| A new WASAPI adapter for audio | Rejected: miniaudio already uses WASAPI; one audio code path for both OSes |

**Consequences:**
- `windows` (MIT or Apache-2.0) is a Windows-only dependency. `cargo deny check` must pass when the station adds it.
- Release builds use the MSVC toolchain. The `x86_64-pc-windows-gnu` target is for local checks on Linux only.
- The adapter supports Windows 10 22H2 and Windows 11 (NFR-PORT-001). It uses no API that only Windows 11 has.
- Timing results in a virtual machine are not valid for NFR-LAT or NFR-PERF; the release checklist runs on real PCs with Windows 10 and Windows 11.
- Change of 2026-12-04 (`windows-support` task 2.1): the reader is asynchronous, not synchronous. A synchronous `ReadSample` has no timeout, and in the Windows 10 VM no call from another thread ended a blocked `ReadSample`. The callback sends each sample through a bounded channel, and the capture thread waits with the loss timeout (docs/21 Q-CAP-3, `windows-support` design 3).

## ADR-020 - Station async runtime: a fixed number of worker threads

**Status:** Accepted (2026-12-08, project owner, with 4 workers; proposed 2026-12-08, `runtime-threads`, NFR-PERF-009).

**Context:** `#[tokio::main]` starts one runtime worker thread for each processor core. On a 22-core development host, the station had 37 threads; 14 runtime workers had no CPU time after 36 minutes, and the runtime work was about 0.14 of one core (`git show c1978cbe:openspec/GAPS.md`, "Soak", 2026-12-08). Each thread that allocates gets its own glibc arena, so more threads keep more free memory. The structure of the station also changed with the host.

**Decision:** `main` builds a multi-thread runtime with 4 worker threads (`RUNTIME_WORKERS`) and the thread name `oosst-rt`. The value is a constant, not a setting. The diagnostics show the value that the runtime uses (`station.runtime_workers`).

**Options that we examined:**

| Option | Result |
|---|---|
| 4 worker threads | **Selected**: the session actor, the input loop and two client senders can run at the same time; the same structure on each host |
| One worker for each core (`#[tokio::main]`) | Rejected: many idle threads and arenas on large hosts; behaviour changes with the host |
| A current-thread runtime | Rejected: a slow handler, for example a large JSON reply, delays the actor and the aim latency |
| `min(cores, 4)` | Rejected: the structure again changes with the host; 4 waiting threads on 2 cores cost nothing |
| `MALLOC_ARENA_MAX` | Not part of this decision: an allocator setting on Linux only; the allocator decision is separate |

**Consequences:**
- A blocking call on a runtime worker (A4, A5) has a larger effect with 4 workers. The soak aim latency p95 and the multi-client e2e tests show such a call.
- Blocking work stays on the blocking pool (`spawn_blocking`) with its default size.
- If 2 workers give the same aim latency and CPU time in the soak, the constant can go down (`docs/21` Q-PERF-2).

## ADR-021 - Windows tray: a notification area icon through the `windows` crate

**Status:** Proposed (2026-12-08, `windows-tray`, NFR-INST-002).

**Context:** ADR-011 gives the Linux tray (`ksni`). On Windows the station showed only a console window. ADR-011 named `tray-icon` as the first candidate for Windows. The station already depends on the `windows` crate for the Media Foundation camera (ADR-019).

**Decision:** on Windows the station shows a notification area icon with `Shell_NotifyIconW` and the window and menu functions of `user32`, through the `windows` crate (`oosst-station/src/tray/win32.rs`). The thread `oosst-tray` makes a hidden top-level window and runs the Win32 message loop. The tray task on the async runtime reads the state once per second, as on Linux, and posts a changed state to the window. The window sends menu actions to the task through a bounded channel with `try_send`. The station draws one icon for each state from pixels (`tray/icon.rs`): a green ring (Ready), a red circle (Session runs), two amber bars (Session paused), an orange warning triangle (Camera lost).

**Options that we examined:**

| Option | Result |
|---|---|
| `windows` crate, own window (selected) | No new crate: four more API features of a dependency that the station has. About 300 lines. |
| `tray-icon` 0.26 | Rejected: it adds `muda`, `png`, `crossbeam-channel` and other crates. It also needs a Win32 message loop on the calling thread, so the thread model is the same. |
| Icon files in the executable resources | Not now: a resource needs a build script and `.ico` files. The msi (`distribution-packaging` 3.1) can add an application icon later. |

**Consequences:**
- A left click opens the UI, and the right-click menu has the state line, Open UI and Quit, from the same model as Linux. Quit stops the station as Ctrl-C does.
- The window is a top-level window, not a message-only window, because only a top-level window gets the `TaskbarCreated` broadcast. After a restart of Explorer the station adds the icon again.
- When the station stops, the window deletes the icon, so no old icon stays in the notification area.
- The Win32 part has no automatic test. The icon pixels, the model and the id mapping have tests; the Windows VMs check the icon by hand (`windows-tray` task 2.1).

## ADR-022 - Windows installer: a per-user msi built with WiX 5

**Status:** Proposed (2026-12-08, `distribution-packaging` task 3.1, NFR-INST-001).

**Context:** docs/14 §13 lists a portable zip and an optional MSI installer for Windows. The release workflow builds the zip since release 0.8.0. The station needs no administrator rights (NFR-INST-001), and the user data stays in `%LOCALAPPDATA%\OOSST` and `%APPDATA%\OOSST` (docs/16 §2).

**Decision:** `cargo xtask package windows` also builds `oosst-<version>-windows-x86_64.msi` with WiX 5.0.2 (`wix build`, `packaging/windows/oosst.wxs`) from the folder of the zip contents.

- Per-user install (`Scope="perUser"`): no administrator rights and no UAC prompt. The program goes to `%LOCALAPPDATA%\Programs\OOSST`. The start menu of the user gets "OOSST" and "OOSST simulator".
- Each component has a registry value under `HKCU\Software\OOSST\Installer` as its key path, as Windows Installer needs for a per-user install.
- A fixed upgrade code and `MajorUpgrade`: a new msi replaces the installed version. The msi version is `major.minor.patch` without the pre-release part, and the same version can replace itself, so a release can replace its release candidate.
- The msi has no dialogs other than the progress of Windows Installer. The application icon (`packaging/windows/oosst.ico`, from `packaging/linux/oosst.svg`) shows in the start menu and in Settings → Apps.
- The release workflow installs WiX with `dotnet tool install --global wix --version 5.0.2`, then runs `packaging/windows/msi-test.ps1`: the msi installs without a dialog, the installed station starts and makes its library, and the uninstall removes the program and keeps the library. Since 2027-01-02 the test first installs the msi of the last published release and updates it (NFR-INST-008).

**Options that we examined:**

| Option | Result |
|---|---|
| WiX 5 (selected) | Free tool (MS-RL), a `dotnet` global tool on the `windows-latest` runner. |
| WiX 6 or later | Not now: these versions come with the Open Source Maintenance Fee agreement, which the project owner has not reviewed. |
| WiX 3 (`cargo-wix`) | Rejected: old schema and tools; not installed on new runner images. |
| A per-machine msi | Rejected: it needs administrator rights, and NFR-INST-001 asks for an install without them. |
| An installer program (NSIS, Inno Setup) | Rejected: an msi is the format that administrators know; the zip covers the portable use. |

**Consequences:**
- The msi and the files in it have no code signature. Windows SmartScreen shows a warning until the project has a certificate (`distribution-packaging` design, owner decision before 1.0).
- The executable has no icon resource; only the shortcuts and the Apps list show the icon.
- Two Windows users on one computer each install OOSST for themselves.

## ADR-023 - Hub connections to the lane stations

**Status:** Accepted (2026-12-20, project owner: "local stations only"; proposed 2026-12-20, `multi-station-hub`, FR-HUB-002 to FR-HUB-007, NFR-SEC-002).

**Context:** A14 and NFR-SEC-002 say that the product opens no outbound network connection, and the workspace links no HTTP client crate for the product. The hub (`oosst-station --hub`, FR-HUB-001) must find the stations, pair with them, relay their streams and collect their sessions (design decisions 2 to 5 of `multi-station-hub`). Each of these needs a connection from the hub to a station on the local network. ADR-013 gives the reason why mDNS on the link is not an outbound connection; a TCP connection from the hub to a station is one.

**Decision:**
- NFR-SEC-002 keeps "no internet, no telemetry, no update check" for the whole product, and "no outbound connection" for a station.
- A hub opens connections only to the stations that it found with mDNS (`_oosst._tcp`) or that the user added. Each address must be a loopback, private (RFC 1918, `fc00::/7`) or link-local (`169.254.0.0/16`, `fe80::/10`) address. The hub refuses any other address with `invalid_args`, counts the refusal and logs it (A10). A host name is resolved once, and each resolved address must pass the same check.
- The hub uses `tokio-tungstenite` (now a dev-dependency) for the station WebSocket and an HTTP/1.1 client on `hyper` (already in the dependency tree through `axum`) for the REST calls. No new crate family.
- Only the hub module uses the client code. A station without `--hub` starts no hub task, so it opens no client connection.

**Options that we examined:**

| Option | Result |
|---|---|
| Hub connects to local stations only (selected) | Keeps the goal of A14 (no data leaves the range network) and makes the hub possible. |
| Browser connects to each station directly | Rejected in the design of `multi-station-hub` (decision 2): a browser cannot browse mDNS, needs a token for each station, and each station must accept the hub origin. |
| No address check | Rejected: a typed or forged address could send the hub token or the session data to the internet. |
| A separate hub binary | Rejected in the design (decision 1): it duplicates the server, the library and the pairing. The rule "client code only in hub mode" gives the same limit. |

**Consequences:**
- A14 in AGENTS.md names the hub connections of ADR-023 as the only exception.
- A security review of the hub client (token storage, address check, redirect handling: the hub follows no redirect) is part of task 2.1.
- A station on a public address cannot join a hub. A range network uses private addresses.

**Implementation (2026-12-20, task 1.2, FR-HUB-002):**
- `hub_discovery::is_local_address` is the one address check. It also checks the IPv4-mapped IPv6 form.
- `hub_client` reads `GET /api/v1/info` with `hyper` (features `client` and `http1`), `hyper-util` (feature `tokio`) and `http-body-util`. The `client` feature of `hyper` adds `want` and `try-lock` (both MIT) to `Cargo.lock`. They are small crates of the `hyper` project, so this is not a new crate family. `cargo deny check` passes.
- The hub does not advertise `_oosst._tcp` (docs/17 §1).

## ADR-024 - One stored copy of each shot record

**Status:** Accepted (2026-12-21, project owner: "accept version 13 … it is completely fine to not be forwards compatible"; OpenSpec change `session-shots-from-rows`, NFR-REL-002, FR-DATA-001).

**Context:** Up to schema version 12, each full write of the History stored the whole session snapshot in `session.snapshot_json`. The shot records were in this text and also in `shot.snapshot_json`. At 900 shots the text is 1.3 MB, so the WAL volume of each full write grew with the session. The measurement of `windows-write-cost` showed that the WAL checkpoints then come more often (333 in the actor load test at 900 shots), and that on Windows one checkpoint can take more than 2 s. The actor waits for the commit, so the camera samples wait too.

**Decision:**
- `session.snapshot_json` keeps the JSON form of the snapshot with an empty shot list. `shot.snapshot_json` is the only stored copy of each shot record.
- One read function (`history/stored.rs`) gives the whole snapshot: the session text plus the shot rows, by `t_us` and then by `number`. All readers and History jobs use it.
- When the shots of a snapshot are not in this order, the session text keeps its shot list. The read accepts both forms, so no write loses the order of the shots.
- Schema version 13 moves the stored sessions to the new form (docs/16 §4.7a).

**Options that we examined:**

| Option | Result |
|---|---|
| Empty shot list in the same column (selected) | The JSON paths (`$.status`) and the session id rewrite of the import do not change. |
| A new column or table for the snapshot without the shots | Rejected: each SQL path and the archive code must change, and the old column stays for old files. |
| A write outbox, so the actor does not wait for the commit | Not selected now: it does not make the write smaller. A later change can add it if a slow commit still delays the camera samples (ADR-025). |
| Keep version 12 | Rejected: the WAL volume grows with the session, and the Windows Nightly soak fails the latency check because of slow commits. |

**Consequences:**
- A station of version 0.8.x or older refuses a library or a `.oosst` file of version 13 ("Install a newer station", NFR-DATA-002). A downgrade needs the pre-migration backup `backups/pre-migration-v12.db`.
- A read of a stored session parses the shot rows. At 900 shots it takes about 6 ms more on the Linux host (20 ms, before 14 ms).
- The episodes and the sound events stay in the session text (about 14 % of the snapshot JSON at 900 shots).

## ADR-025 - The session actor does not wait for a History commit

**Status:** Accepted (2026-12-21, project owner: "yes, approve the weaker trace-loss limit, apply it"; OpenSpec change `history-write-outbox`, NFR-LAT-001, NFR-REL-001, FR-DATA-002).

**Context:** The session actor waited for each History commit. During the wait it took no camera sample. On Windows, the sync of one commit can take more than 2 s (`git show c1978cbe:openspec/GAPS.md`, "Soak"). The Windows Nightly run 50762056922 had an aim latency p95 of 309 ms (limit 35 ms) from commit waits up to 715 ms. A commit of 3 s at 250 fps also lost 220 camera samples, because the ring between the vision thread and the input loop holds 512 samples. ADR-024 makes the writes smaller, but it cannot make a slow sync of the disk fast.

**Decision:**
- The actor starts a write and continues. At most one write is in progress. All later changes go into one next write.
- During a write, only aim messages go to the clients. All other messages and the command answers wait for the commit that contains them, so "commit before publish" does not change.
- The inputs of live aiming run at once. All other commands wait in order until no write is in progress.
- After a failed write, the actor goes back to the last full write, as before. It also discards the changes that came during the write.
- The outbox has a limit (10 s, 64 waiting commands). At the limit the actor waits, as before. *Refined 2027-01-02 (NFR-REL-023):* the limit is 120 s, because a disk can stop for longer than 10 s and the samples of this time need little memory (`14` §5.2).

**Options that we examined:**

| Option | Result |
|---|---|
| One write in progress, one next write (selected) | At most two copies of the snapshot. A slow disk gets less work, not more. |
| A queue of writes | Rejected: each write has a full snapshot, and a failure must cancel all later writes. |
| Only the periodic writes do not wait | Rejected: most of the slow writes in the Nightly run were full writes after a change. |
| A larger ring and a larger command queue | Rejected: no sample is lost, but the live trace still stops. |
| The WAL checkpoint on a second connection | Not selected: the sync of a commit also takes more than 2 s without a checkpoint. |
| `synchronous=NORMAL` | Rejected: a power cut can lose a published shot (NFR-REL-001), and the checkpoints stay slow. |

**Consequences:**
- The clients see aim samples that are not stored yet for longer. A crash during a slow commit can lose 1 s of trace plus the time of the last two commits (NFR-REL-001).
- A shot during a write is published after the end of this write and of the next one.
- A command other than a shot can wait up to the time of two commits. Before, it waited for one commit.
- The pipeline drops of the Windows soak do not come from the actor wait, so this decision does not change them.

## ADR-026 - Sensor links: Bluetooth Low Energy and USB serial libraries

**Status:** Proposed (2026-12-24, corrected with measurements on 2026-12-25; OpenSpec changes `sensor-streams`, `ble-heart-rate` and `garmin-watch-app`; `21` Q-SEN-3). No product code uses it before the project owner accepts it.

**Context:** The project owner asked for sensors on the gun and on the body (`18`). A heart rate sensor uses Bluetooth Low Energy (BLE). A microcontroller sensor uses USB serial. A Garmin watch app can only be a BLE central, so the station must also be a BLE peripheral for it. The workspace has no BLE and no serial library. A14 permits no outbound network call.

**Decision (proposed):**
- BLE central role: `btleplug` on Linux (BlueZ) and Windows.
- USB serial: `serialport` **without its default features**. The default feature `libudev` links `libudev.so.1`, and then the `.deb` needs more than `libc6`. Without the feature, the crate reads the USB vendor id, product id and serial number from `/sys/class/tty`. The licence MPL-2.0 needs an exception in `deny.toml`. MPL-2.0 permits the combination with the AGPL.
- BLE peripheral role: **not a part of this decision.** Only the watch app needs it. The choice between `bluer` and own code on `zbus` waits for the test on the watch (`garmin-watch-app` group 1). On Windows, `GattServiceProvider` of the `windows` crate is the candidate.
- The build links the C library `libdbus` statically (feature `vendored` of the crate `dbus`), so the `.deb` depends only on `libc6`, as now. A new test must read the list of dynamic libraries of the release binary. The existing test (`xtask/src/package.rs`) reads only the text of the control file.
- The station uses `libdbus` under the GPL-2.0-or-later option of its licence. The third-party notices name it by hand, because `cargo deny` and `cargo xtask licenses` see only the licence of the crate.
- The adapter runs behind an own trait. Thus the library can change without a change of the core, the storage or the UI.
- A BLE link to a sensor that the user selected is a local device link, as a USB cable. It has no IP address, so A14 and NFR-SEC-002 do not forbid it. The radio stays off until the user turns the sensors on.

**Options that we examined** (crates.io, 2026-12-24):

| Option | Result |
|---|---|
| `btleplug` 0.13.7 (MIT, Apache-2.0, BSD-3-Clause; 2026-12-20) | Selected for the central role: Linux and Windows, active, many users. It has no peripheral role. |
| `bluer` 0.17.4 (BSD-2-Clause; 2025-06-06) for both roles | Linux only. A candidate for the peripheral role only. |
| `bluest` 0.7.0 (BSD-2-Clause or Apache-2.0; 2026-12-01) | Second choice. It uses `bluer` on Linux, so one library is sufficient there. It has fewer users. |
| `ble-peripheral-rust` 0.2.0 (MIT; 2024-12-28) | Not selected: no release for two years. |
| SimpleBLE binding | Rejected: the licence is not an OSI licence. |
| Own code on `zbus` and `windows` | Not selected now, but it is the fallback. On Linux, `zbus` is already in the station (`ksni`, ADR-011), so this option adds no C library and no second D-Bus library. We must maintain the BlueZ and Windows code. |
| Web Bluetooth and Web Serial in the browser | Rejected as the primary path: a secure context is necessary, Firefox and Safari do not have it, and a second clock comes between the sensor and the station (`18` §6). |
| ANT+ | Rejected: it needs a USB stick, and the certification program ended on 2025-06-30. |

**Measured on 2026-12-25** (prototypes outside the repository):

| Question | Result |
|---|---|
| Crates that `btleplug` with the static `libdbus` adds to the station | Linux (x86-64 and arm64): 17 (236 to 253). Windows: 23 (209 to 232) |
| Size of the release binary on Linux x86-64 with the scan, connect and reconnect code | 32.0 MB to 35.0 MB (+2.9 MB). Without symbols: 24.0 MB to 25.9 MB (+1.9 MB) |
| Dynamic libraries of that binary | No change: `libc`, `libm`, `libgcc_s` and the loader. No `libdbus-1.so` |
| `cargo deny check` with `deny.toml` | Passes without a change (`btleplug` only; `serialport` needs its exception) |
| Build | The prototype with all its crates needs 52 s (debug, loaded computer). A C compiler is sufficient; `libdbus-1-dev` is not necessary |
| Ubuntu 22.04 | The prototype builds and runs |
| arm64 | A cross build works. The prototype started as the user `oosst` on the Raspberry Pi 4 and read the adapter state from BlueZ 5.82 |
| Windows | `cargo check` for `x86_64-pc-windows-gnu` passes. A run on Windows is **not verified** |
| Function on Linux | Scan, connect, notifications, loss, reconnect and "adapter off" work with emulated controllers (`18` §9). A real sensor is **not verified** |

**Limits of `btleplug` that the adapter must handle** (source code of 0.13.7 and `bluez-async` 0.9.1):
- BlueZ joins the scan filters of all programs. The adapter must check the service 0x180D again for each device.
- A notification has no time stamp. The adapter takes the time when it receives the notification, in its own thread.
- The queue between the D-Bus connection and the adapter has no limit. The adapter must always read it and must put the data into the bounded queue of FR-SEN-001.
- The library does not report the loss of the D-Bus connection as an event. After an error, the adapter makes a new `Manager`.
- It has no function for a pairing.
- One connection attempt can take 30 s before it fails, for example when the sensor disappears during the attempt. The adapter must set its own shorter limit (proposal: 10 s) and try again.
- It shows only "on" or "off" for the adapter. The property `PowerState` of BlueZ (`off-blocked`) or `/sys/class/rfkill` shows that Bluetooth is blocked.
- An error name alone is not sufficient for the message to the user. `org.freedesktop.DBus.Error.Failed` comes from a missing bus and also from a failed connection.

**Consequences:**
- The Windows tree gets a second version of the `windows` crate (0.62 from `btleplug`), which makes the Windows build slower. `deny.toml` permits more than one version.
- The binary on Linux contains `libdbus` 1.14.4 (2022-10-05). The file `NEWS` of dbus (from the Ubuntu 24.04 package) up to 1.14.10 (2023-09-01) has two denial-of-service corrections after it. They are in the server part, which the station does not use. It also has a correction of a data race in the library (1.14.6). We did not examine later versions. A security update of the system does not update this copy, so each release must check it.
- The files that the build compiles (47 files) have the licence "Academic Free License 2.1 or GNU GPL version 2 or later". One of them (`dbus-hash.c`) has an extra permissive notice, which the third-party notices must keep. The GPL version 3 permits the combination with the AGPL version 3 (section 13). This text is not legal advice.
- The peripheral role depends on the Bluetooth adapter. The UI must show when an adapter does not have it.
