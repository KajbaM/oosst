# 14 — System Architecture

This document describes the system's components, runtime structure, data flows, threading, clocks, deployment topologies and repository layout. The technology choice and its rationale (including the WASM analysis) are recorded in `15-technology-decisions.md`.

---

## 1. Architectural principles

1. **Pure core, thin adapters (hexagonal architecture).** All domain logic lives in one pure, deterministic library, **`oosst-core`**: detection, tracking, shot classification, timing, scoring, metrics, session rules and stream encoding. The core does no I/O, uses no OS threads and never reads the clock. It compiles to **native code** and to **WebAssembly**. Devices, storage and network are **adapters** around it.
2. **One implementation of every rule.** Scoring, metrics and calibration math exist only in the core. The UI calls the same code through WASM when it needs client-side computation (replay recompute, what-if analysis, offline analysis). This removes the "bugs between versions/components" class of defect.
3. **The real-time path never waits on anything slow.** Capture, vision and audio threads never block on the network, storage, encoding or locks held by slow code. Bounded lock-free queues sit between stages. When a stage falls behind, data is dropped *visibly* (counted) rather than queued, so lag cannot build up. A replay of a recorded dataset is not a real-time path: its sources wait for the pipeline, so a replay drops no data (FR-DATA-009, docs/19 §3.2). A recording of the simulated devices (`record-raw --simulate`) is not a real-time path either: its simulated devices and its recorder taps wait for the pipeline and the writer, so the recording drops no data (FR-DATA-009, docs/19 §3.2). A live session with the simulator and a recording with a real camera keep drop-oldest.
4. **Single writer for session state.** One **session actor** owns all mutable session state and applies events in order. Everything else communicates with it through messages. This eliminates the data races seen in the prototypes.
5. **Per-client, sequence-numbered streaming.** Live data is published to an append-only hub. Each client reads it with its own cursor (`17-api-and-protocol.md`).
6. **Record raw, derive everything.** Raw detections and events are persisted; derived values can be recomputed (`16-data-model-and-storage.md`).
7. **Simulation is first-class.** A simulator device (camera + microphone) is built in, for development, demos and end-to-end tests without hardware (`19-testing-and-quality.md`).
8. **Determinism.** Core results must be identical on every platform (native x86-64 and WASM) for the same inputs and core version:
   - IEEE-754 `f64` for computation.
   - All transcendental functions (`sin`, `cos`, `atan2`, `exp`, `ln`, `log10`, `sqrt` is exact) come from the pure-Rust **`libm`** crate. Inherent `f64` methods for them are banned with clippy `disallowed_methods`.
   - No fused-multiply-add (FMA) intrinsics.
   - Randomness (RANSAC, Monte-Carlo, random preset durations, simulator) uses **`ChaCha8Rng`**, seeded from `(session_id, purpose, index)`. RANSAC is seeded with the frame `seq`.
   - Iteration order is deterministic (no hash-map order in outputs).

## 2. Components

```
┌──────────────────────────────── oosst-station (native executable) ────────────────────────────────┐
│                                                                                                    │
│  Device adapters                 Pipeline runtime                     Services                     │
│  ┌──────────────┐  frames  ┌────────────────┐  AimSample  ┌──────────────────┐  events ┌──────────┐ │
│  │ Camera (V4L2 │────────▶│ Vision worker  │────────────▶│                  │───────▶│ Stream   │ │
│  │ / MediaFdn / │          │ (core::vision) │             │  Session actor   │        │ hub      │─┼─▶ WS clients
│  │  Simulator)  │          └────────────────┘             │ (core::session,  │        └──────────┘ │
│  ├──────────────┤ samples  ┌────────────────┐ SoundEvent  │  core::metrics,  │ persist ┌──────────┐ │
│  │ Audio (native│────────▶│ Audio DSP      │────────────▶│  score_shot)     │───────▶│ Storage  │ │
│  │ / Simulator) │          │ (core::audio)  │             │                  │        │ (SQLite) │ │
│  ├──────────────┤          └────────────────┘   commands  └──────────────────┘        └──────────┘ │
│  │ Sensors (BLE │──── future streams ──────────────────────────▲   ▲ timers                         │
│  │  /Serial)    │                                              │   │                                │
│  └──────────────┘    ┌────────────────────┐   REST/WS (axum)   │   │      ┌──────────────────────┐   │
│                      │ HTTP/WS server     │────────────────────┘   └──────│ Clock & timer service │   │
│                      │ + static web UI    │                               └──────────────────────┘   │
│                      └────────────────────┘   Preview encoder (on demand) ◀── latest luma frame     │
└────────────────────────────────────────────────────────────────────────────────────────────────────┘

┌───────────── oosst-web (browser SPA, served by the station) ───────────────────────────────┐
│ Views (Live/Coach/History/Settings/Tools/Diagnostics, Hub) · Renderers (Canvas2D)          │
│ Protocol client (WS + REST) · View-settings store (localStorage) · oosst-core.wasm         │
└────────────────────────────────────────────────────────────────────────────────────────────┘
```

| Component | Responsibility | Notes |
|---|---|---|
| **oosst-core** | Domain logic. The main modules are `targets` (the scoring function is `score_shot` in `lib.rs`), `geometry` (transforms), `vision` (D1–D3, fusion, gating, Kalman, aiming state machine), `audio` (filters, onset, clock model, features, fingerprint, gates, A/V drift), `sensor` (sensor clock model, wire protocol), `trace`, `wizard` (calibration wizard), `correction`, `metrics`, `group` and `session_stats` (statistics), `session` (state machine, modes, timers as pure functions of time), `stream` (registry, encoders and decoders), `simulator` (synthetic generators), `settings` (schema and defaults) | No I/O, no threads, no global state. Deterministic, using f64 math and stable iteration order. Compiles for native and `wasm32-unknown-unknown`. |
| **oosst-wasm** | wasm-bindgen wrapper exposing selected core APIs to TypeScript | Built as an npm-style package consumed by oosst-web |
| **oosst-station** | Native app: adapters, pipeline threads, session actor host, storage, server, discovery, CLI | One executable with the web UI embedded |
| **oosst-codec** | Non-generic JPEG code for the station: the encoder (preview frames, simulated MJPEG camera), the luma decoder of the MJPEG camera frames, and the check for lost image data | Built optimised in dev builds (ADR-018) |
| **oosst-web** | User interface | TypeScript, React, Vite (see ADR) |
| **Tools** | `oosst-station replay` (runs recorded raw data through the pipeline), `oosst-station record-raw` (records raw data), `oosst-station --simulate` (simulator) | Subcommands and a flag of the station binary. `cargo bench` runs the benchmarks |

## 3. Station runtime: threads, queues and priorities

| Thread | Priority | Work | Input → output |
|---|---|---|---|
| **T1 camera** | High | Dequeue a driver buffer, stamp the time (mid-exposure), extract luma (or hand over MJPEG bytes), re-queue the buffer | Driver → `FrameQueue` (SPSC, capacity `camera.buffer_count` + 2, **drop-oldest**, counts drops) |
| **T2 vision** | High | MJPEG luma decode if needed (large frames: with the threads `cam-decode-N`), then `core::vision::process(frame)`: detection, fusion, gating. The samples keep their raw pixels | `FrameQueue` → sample history (512 entries, drop-oldest, counted in `forward_overruns`) → T5a; latest luma → preview slot |
| **T3 audio callback** | Real-time (OS audio thread) | Copy samples plus the period timestamp into a lock-free ring buffer. **No allocation, no locks, no logging.** | Device → `AudioRing` (5 s) |
| **T4 audio DSP** | High | Clock model, high-pass, envelope, onset, features, then the candidate | `AudioRing` → `SoundCandidate` (queue of 256) → T5a |
| **T5a input loop** | Normal (task of the Tokio pool) | `inputs.rs`. Each new frame wakes it, and it also runs each 5 ms. It transforms the samples with the current calibration version (an immutable map, replaced in one atomic step; `camera/aim.rs`) and sends them with the version id. It decides the shots (`shot_decision.rs`): it waits for the samples after the shot, applies the gates G1 to G7 and interpolates the position. | Sample history + `SoundCandidate` → `SessionInbox` |
| **T5 session actor** | Normal (task of the Tokio pool) | Single writer. Applies the samples, the shot decisions, the commands and the 33 ms timer tick to the session state. Checks each accepted shot with the engine and the re-arm rule (`12` §8); scores; computes metrics; manages episodes, phases and timers; emits events. | `SessionInbox` (MPSC, bounded 128) → `Hub` events + `StorageQueue` ops |
| **T6 storage** | Normal | SQLite transactions: shots and changes of the session state **immediately** (then an acknowledgement to the actor); samples and stream chunks every `storage.stream_flush_ms` (default 1000 ms) | `StorageQueue` → SQLite (WAL) |
| **T7 preview** | Low | Only while subscribed: downscale + JPEG-encode the latest luma at `preview.max_fps` or less (default 25 fps) | Preview slot → `Hub.preview` |
| **Tokio pool** | Normal | 4 worker threads (ADR-020) and a blocking pool. HTTP, WebSocket and per-client sender tasks; each History query opens its own read-only SQLite connection | `Hub` → clients; client commands → `SessionInbox` |

Thread names (NFR-PERF-009). Each thread that the station starts has a name of at most 15 bytes, so a tool and the soak can show the CPU time of each part. A `std::thread::spawn` without a name fails clippy (`clippy.toml`).

| Name | Thread |
|---|---|
| `oosst-station` | Main thread; runs the station in `block_on` |
| `oosst-rt` | Runtime worker threads (4) and the blocking pool |
| `cam-capture` | Camera capture (T1) of a session or of a preview. The blocking pool thread (`oosst-rt`) of the preview client only waits for it |
| `cam-vision` | Vision (T2) |
| `cam-decode-N` | MJPEG decode for T2, at most 3 threads. They start when T2 needs more than 80 % of the frame period for a frame and at least 2 frames wait (NFR-PERF-018, `08` §9) |
| `cam-preview` | Preview and debug output (T7) |
| `camera-exposure` | Exposure control (V4L2 and Media Foundation) |
| `audio-worker` | Audio DSP (T4) |
| `history-writer` | SQLite writer (T6) |
| `sensor-N` | One selected external sensor (FR-SEN-001): open, read, new try after a loss. No thread runs while `sensors.enabled` is false |
| `keep-awake` | Request to the operating system to stay awake (Windows, §10) |
| `log-output` | Writer of the log on the standard output (§11) |
| `log-writer` | Writer of the log files (§11) |
| `mdns-events` | mDNS events |
| `hub-mdns-browse` | Search for stations (hub) |
| `oosst-tray` | Notification area icon (Windows) |
| `sim-camera`, `sim-render-N` | Simulated camera |
| `sim-mic`, `sim-mic-play` | Simulated microphone |

The audio callback thread (T3) and the threads of other libraries have the names that their library gives.

Rules:
- The SessionInbox is bounded, and nothing in it is dropped: when it is full, its senders wait. T1 to T4 do not send to it, so they never wait for the actor (A4). When the input loop is late, the vision thread overwrites the oldest samples of the sample history, and `forward_overruns` counts them (A10).
- Thread priorities:
  - Windows: `SetThreadPriority` (TIME_CRITICAL for T1 and T4, HIGHEST for T2; T3 is managed by WASAPI/MMCSS).
  - Linux: `SCHED_FIFO` if permitted, otherwise nice −10. Failure to raise the priority is a warning, not an error. The capture of a preview without a session has the raised priority too, because a session can join it at any time (`preview-capture-thread`, 2026-12-25). The pool thread of the client keeps its priority. `performance.vision_priority_raised` shows the result (NFR-PERF-011, `thread-priority`).
  - *2026-12-26 (`desktop-thread-priority`):* a user of a Linux desktop has neither right; only the service of the Raspberry Pi has it (`LimitRTPRIO`). Then the station asks RealtimeKit on the D-Bus system bus for nice −10 (`realtime_kit.rs`). It does not ask for a real-time policy: with that policy, the kernel stops a program whose thread computes longer than 200 ms. The thread does not wait for the answer (A4). The station sends at most 10 requests in 20 s, because RealtimeKit answers only 25 for all programs of the user. With `--simulate` the station does not ask.
  - *2026-12-31 (`audio-thread-priority`):* on Linux the audio library gives T3 no priority. The device buffer holds only 16 ms, so a camera or vision thread at the raised priority can delay T3 until sound is lost. The first callback stores its thread id, without a wait (A4). T4 then raises T3 to the priority of T4 (`audio/callback_thread.rs`). Measured on a Raspberry Pi 4 with 8 busy programs, 3 times 60 s each: at the normal priority 3 overruns, which lost about 0.6 s of sound, and 43 restarts of the clock fit; at the raised priority none of the two.
  - *2026-12-22 (`thread-start-priority`):* on Windows the thread that starts a real-time thread raises its priority through the thread handle at once. Reason: a new thread starts at the normal priority, and under full CPU load it waits about 100 ms for its first time slice on the Windows Server runner.
  - Also at the raised priority, a new thread can start up to 100 ms late under full CPU load. So the capture loop reads its first frame only when the vision thread runs (at most 1 s wait), and the simulated camera starts its frame clock at this first read (`thread-start-priority` D4, D5).
- Allocation in steady state is avoided on T1–T4. Buffers are pooled.
- Data enters through source adapters (`18-extensibility-and-future-sensors.md` §2): camera frames go to T2, audio to T3/T4, sensor samples to T5. *2026-12-25 (`sensor-streams`):* each sensor stream has a bounded queue of 256 batches of its own (drop-oldest, with a counter). T5 empties the queues on its 33 ms tick, so a sensor uses no capacity of the `SessionInbox`. Camera frames and audio samples never reach the session actor; it gets only derived samples and events.

## 4. Clocks and time

- **Session clock:** the host monotonic clock, `CLOCK_MONOTONIC` on Linux and QPC on Windows, expressed as int64 µs relative to the session start (`t_us`). Between sessions, the station clock counts from station start.
- **Adapters convert source timestamps to the host monotonic clock:**
  - V4L2 buffer timestamps (check `V4L2_BUF_FLAG_TIMESTAMP_MONOTONIC` and the SOE/EOF flags).
  - Media Foundation sample times (QPC-based 100 ns units).
  - Audio clock model (`09-shot-detection-and-av-sync.md` §2.1).
  - For future sensors, a per-stream clock model (`18-extensibility-and-future-sensors.md`).
- **Timers** (match time, drill windows) are pure functions of `t_us` evaluated by the session actor. A 33 ms tick drives them. The engine calculates the exact deadline of each change, so the tick does not move a time. A cue goes to the clients 300 ms before its time. Clients render countdowns from `timer` messages (server time + local interpolation).
- Wall-clock (UTC) time is used only for record metadata (`started_utc`).

## 5. Key data flows

### 5.1 Live aiming
```
T1 frame(t) → T2 detect (u, v, r) → T5a transform → AimSample(t, x, y, flags) → T5 (episode state, metrics windows) → Hub.aim (seq++)
→ per-client sender batches ≤16 ms → browser renderer draws segments by sample time
```

### 5.2 Shot
```
T4 onset t_on → SoundCandidate(features) → T5a:
   t_shot = t_on + av_offset + delay
   wait until an aim sample with t ≥ t_shot (+ confirm_window_ms if G7) has arrived,
        or timeout at t_shot + max(interp_max_ms, confirm_window_ms if G7) + 50 ms   (09 §5.2)
   gates G1..G7 → accepted?
     yes → interpolate position → T5: engine and re-arm check → score → immediate metrics
           → Storage(commit) → ack → Shot(created) → Hub.shot       (commit before publish: NFR-REL-001)
           → after post_shot_ms: follow-through metrics → Shot(updated)
     no  → SoundEvent(rejected, reason) → Storage + Hub.sound
```

**Write outbox** (NFR-LAT-001, ADR-025, OpenSpec change `history-write-outbox`). The session actor does not wait for a History commit. At most one write is in progress, and all later changes go into the next write.

- During a write, the actor takes the camera samples, the audio inputs and the shots. It sends the aim messages at once.
- It holds all other messages, and the answers of the commands, until the write that contains them is committed.
- All other commands (for example pause, end, a correction and `GET /api/v1/session`) wait in order until no write is in progress. They run before the next write starts, so one write contains their changes.
- After a failed write, the actor discards the held messages, answers the held commands with "History write failed", goes back to the last full write and pauses the session.
- The input loop does not wait for the answer of a shot decision. The actor gives its verdict on a shot at once, and the input loop then makes the next decision. The clients get the decision after the commit.
- When a write takes longer than 120 s, or 64 commands wait, the actor takes no more input until the write ends. The station logs and counts this (`session.history_outbox.limit_count`, A10). Reads of the session do not count. With 64 commands in front of it, a read gets 503.
- When a write takes longer than 3 s, the clients get one message: the recording continues, and new shots show when the disk answers.
- *Refined 2027-01-02 (NFR-REL-023, `slow-disk-keeps-shots`).* The former limit was 10 s, and the input loop waited for the commit of each shot before its next decision. A disk that did not answer for 30 s lost 5 of 16 shots, because the camera samples of these shots were gone at the time of the decision. Now it loses none. The samples of 2 minutes at 250 fps take less than 10 MB. A write also waits 60 s, and not 5 s, while another program locks the library.
- `replay` and `record-raw --simulate` wait for each write and for each shot answer, so their results do not depend on the commit time (A15, FR-DATA-009).

### 5.3 Command
```
Client → WS cmd → server task (role check) → SessionInbox → T5 apply → events → Hub (all clients) → ack to requester
```

## 6. Settings architecture

- **One schema.** Settings are Rust structs (serde + JSON Schema generation) in `oosst-core::settings`. **Defaults are defined only there.**
- The JSON Schema is served at `/api/v1/settings/schema`. The UI uses it for validation, ranges, units and help text, so a UI control can never disagree with the backend.
- **Layering**, where later layers override earlier ones:
  1. Built-in defaults.
  2. App settings.
  3. Equipment profile.
  4. Calibration profile.
  5. Session overrides.

  The effective value and its source layer are visible in the UI.
  *Implementation (2026-11-20, FR-SET-012):* the core computes the source of each leaf key (`Settings::leaf_sources`): `equipment` when the current equipment profile sets the key, else `app` when the app settings value differs from the default, else the default. The calibration profile and session override layers hold no settings keys yet.
- Every setting is either **live** (applied immediately) or **restart-scoped** (camera mode changes reopen the device; the UI says so). No setting may be silently ignored. An end-to-end test covers every setting (`19-testing-and-quality.md` §6).

## 7. Deployment topologies

| Topology | Description | v1 |
|---|---|---|
| **A. Single laptop** | Camera and mic on the laptop. Station plus browser on the same machine (`localhost`). | Yes (primary) |
| **B. Laptop + coach device** | As A, plus a tablet or phone or second laptop on the LAN. The coach pairs via QR code or PIN (`17-api-and-protocol.md` §2). | Yes |
| **C. Multi-station dashboard** | Several lanes (each a laptop with a camera). A coach dashboard discovers stations via mDNS and shows a grid of live targets. *2026-12-20 (FR-HUB-002):* the hub (`--hub`) browses `_oosst._tcp`, lists the stations by station id and lane, and adds a station by its address (`17` §1, §4.9). *2026-12-20 (FR-HUB-003 to FR-HUB-007):* the hub pairs with each station by PIN and is a client of the station with a station token. It relays the station stream of each lane to its browser clients without a change (A6), sends the range commands over the REST API of each station, shows a results board from the core summary of each lane, and imports the `.oosst` export of each finished session. Each lane station stays the single writer of its session (A5). The hub view is `13` §5.4. | Yes (M9.2, change `multi-station-hub`) |
| **D. Offline analysis** | The web UI as a PWA, without a station. It opens `.oosst` files with sqlite-wasm and runs core-wasm for analysis and replay. | Later (M12) |
| **E. Browser-only capture** | The UI captures camera and mic itself, using getUserMedia, MediaStreamTrackProcessor and AudioWorklet, with core-wasm in a Worker. For zero-install trials. Limited camera control. | Experimental, later (see ADR) |

## 8. Platform adapters

### 8.1 Camera, Linux (V4L2)
- **Enumerate:**
  - Formats, sizes and intervals: `VIDIOC_ENUM_FMT`, `VIDIOC_ENUM_FRAMESIZES`, `VIDIOC_ENUM_FRAMEINTERVALS`.
  - Controls: `VIDIOC_QUERY_EXT_CTRL` with `V4L2_CTRL_FLAG_NEXT_CTRL | NEXT_COMPOUND`, and `VIDIOC_QUERYMENU`. All classes are included (user, camera and others).
- **Set controls:** `VIDIOC_S_EXT_CTRLS`, then read back with `G_EXT_CTRLS`. Handle `EBUSY` and inactive flags. Auto modes are applied before manual values.
- **Stream:** mmap with `camera.buffer_count` buffers (default 4). The timestamp comes from `v4l2_buffer.timestamp`.
- **Hot-plug:** the station looks for the device node each 500 ms. On reopen, all stored controls are re-applied (`16-data-model-and-storage.md` §4.7).
  - *Implementation (2026-12-23, FR-CAP-008):* a panic of a thread of the camera pipeline ends the capture as a lost camera with the reason "The camera pipeline stopped after an internal error", so the recovery is the same.
  - *Changed 2026-12-25 (FR-CAP-008):* the page shows no loss while the station opens the camera of a session. The banner "no frames" needs three answers of the diagnostics in the same running session without a new frame.
  - *Implementation (2026-12-23, FR-CAP-008):* the open of the session camera runs in its own task (`camera_opener.rs`). The input loop never waits for it, because the loop also decides the shots (A4).
  - *Implementation (2026-12-24, NFR-REL-008):* each call of the camera driver from an API request runs on a blocking thread (`camera_call` in `camera_api.rs`): the camera list, the selection, the modes, the controls, the target check, the scale lock and the manual camera shot. A camera can need some seconds for an answer. On one of the 4 workers of the async runtime, some of these calls stopped the live streams of all clients. A request that changes something runs in its own task (`change_task` in `router.rs`, `17` §4), so the station also stores the change when the client leaves early.
  - *Implementation (FR-CAP-001, FR-CAP-008):* a watcher checks every 500 ms that the node of the selected camera is present (sysfs and `/dev`, without an open). The capture waits at most 4 frame periods (300–800 ms) for a frame. The camera id is the by-id alias or a USB identity id; the station finds a renumbered camera again by its stored USB identity (docs/21 Q-CAP-1, Q-CAP-3). The nodes of the image and video processors of a board (Raspberry Pi: `bcm2835-isp`, `bcm2835-codec`, `pispbe`, `rpi-hevc-dec`) are not in the camera list. A node that cannot give pictures, for example the metadata node that the UVC driver makes beside each camera, is also not in the list.
  - *Bandwidth (FR-CAP-002):* the mode list has a bandwidth estimate per mode against the USB link speed from sysfs. `ENOSPC` at stream start gives an error that names a lower mode (docs/21 Q-CAP-2).

### 8.2 Camera, Windows (Media Foundation)
*Status (2026-12-10):* built (archived change `windows-support`, ADR-019). The camera section of the UI names the back end from `platform.camera_backend` of `GET /api/v1/info` (`17` §4.1), so it shows "Media Foundation" on Windows and "V4L2" on Linux (`windows-native-texts`, 2026-12-11). A camera that the Windows privacy settings block gives "Windows blocks access to the camera …"; a blocked microphone gives "Windows blocks access to the microphone …".

- **Capture:** Source Reader in asynchronous mode. Native media types are enumerated for format, size and frame rate. Sample times are QPC-based.
- **Controls:** `IAMCameraControl` and `IAMVideoProcAmp` obtained from the media source (KS property sets). They cover exposure, gain, brightness, contrast, gamma, sharpness, white balance, focus, zoom, backlight compensation and power-line frequency. Each has range, step, default and auto/manual flags.
- **Exposure units:** Windows reports exposure in log2 seconds (for example −7 ≈ 7.8 ms). The adapter shows both the native value and the derived µs.
- The control model exposed to the UI is the same as on Linux: key, name, type, min, max, step, default, current, flags, unit and display conversion.

### 8.3 Audio
- A cross-platform audio library (miniaudio, ADR-009; the first design named cpal): WASAPI on Windows (shared mode) and ALSA/PipeWire on Linux.
- Requirements: ≤ 5.4 ms periods where the device allows it, and a host time for each period (`09` §2).
- *Implementation:* miniaudio (ALSA/PulseAudio on Linux, WASAPI on Windows). An access error names the setting that blocks the input: the privacy settings on Windows, the `audio` group on Linux (`windows-native-texts`). Stable input ids, the camera microphone preference and the fallback rules are in docs/21 Q-AUD-1. A stop callback or 500 ms without audio is a loss; the station opens the input again every 1 s while capture is wanted (docs/21 Q-CAP-4).
- *Implementation (2026-12-24, FR-CAP-008):* on Linux without a sound server, miniaudio reads ALSA directly. Its read loop tries `-ENODEV` of a removed device again without an end, and the close of the input waits for the loop. `audio/alsa_read.rs` puts a function in front of `snd_pcm_readi` that reports such an error as an overrun. The recovery of miniaudio then fails, and the loop ends.

### 8.4 Simulator devices
- **Simulated camera:** renders the configured target's black circle with sub-pixel anti-aliasing, noise and blur, moving along a synthetic aim trajectory, at a chosen fps and format.
- **Simulated microphone:** produces shot clicks, handling noise and neighbour shots per a scenario script.
- Selected with `--simulate <scenario.json>`. The devices deliver raw frames and raw PCM at the capture boundary, so the rest of the pipeline is unchanged (`19` §4.5).

## 9. Security and privacy
- By default the station binds to `127.0.0.1`. LAN access is opt-in, with pairing and roles (`17-api-and-protocol.md` §2).
- Security headers: strict Content-Security-Policy (self only, `wasm-unsafe-eval` for WASM), `X-Content-Type-Options`, same-origin CORS only.
- **Origin and Host checks.** CORS does not protect WebSockets.
  - The station rejects WebSocket upgrades and state-changing HTTP requests whose `Origin` is not the station's own origin.
  - It validates the `Host` header (localhost, 127.0.0.1, the station's LAN IPs, its mDNS name, configured names) to block DNS-rebinding attacks.
  - The localhost `owner` role is granted only after these checks pass (`17-api-and-protocol.md` §2).
  - *Implementation (FR-NET-009):* the allowed `Host` values are `127.0.0.1`, `localhost` and `[::1]` with the bound port. The allowed origins are `http(s)://` and these hosts with the bound port.
  - The Vite dev server origins `http://127.0.0.1:5173` and `http://localhost:5173` are also allowed, with their hosts. Reason: the dev proxy forwards `/api` and does not change `Host`.
  - `OOSST_ALLOWED_ORIGINS` (comma-separated origins) adds more origins and their hosts.
  - A request without `Origin` comes from a non-browser client. The station accepts it. Browsers always send `Origin` on WebSocket upgrades and state-changing requests.
  - The station refuses `Origin: null`. A refused request gets 403 with `{"error":{"code":"forbidden_host"|"forbidden_origin",…}}`. Diagnostics count the refusals (`security`).
  - *LAN access (FR-NET-001, ADR-012, ADR-013; added 2026-11-13).* With `network.lan_enabled` true, the station binds `0.0.0.0` with the same port fallback. The allowed `Host` values then also have each interface address of the host and `<host name>.local`, with the bound port. The allowed origins add `http://` with these hosts. A background task reads the interface list every 10 s and replaces both lists in one atomic step. Thus a DHCP change works without a restart.
  - *Implementation (FR-NET-001, 2026-11-13).* The station reads `network.lan_enabled` at start only. The LAN hosts are each IPv4 interface address that is not loopback, the host name and `<first label of the host name>.local`. The station binds IPv4 only, so the list has no IPv6 address. A host name with characters other than `a-z`, `0-9`, `-` and `.` is not used. If the interface list cannot be read, the list has no address and the station logs a warning. The console shows the bound address and each LAN URL at start.
  - *Rank order (FR-NET-003, ADR-016; added 2026-11-19).* The refresh task also reads `/proc/net/route` and keeps the LAN hosts in a rank order: addresses of interfaces with a default route, other addresses, addresses of virtual interfaces and link-local addresses, then `<host>.local` and the host name. The QR codes use `network.qr_host` when the station has it, else the first host of this order.
  - *Windows (`windows-native-texts`, 2026-12-11).* Windows has no `/proc/net/route`, so no address has the kind `default_route`. The interface names are the adapter names. The adapters whose names start with `vEthernet` (Hyper-V, WSL), `VirtualBox` or `VMware` are virtual interfaces. Windows Defender Firewall must allow `oosst-station.exe` for LAN access and mDNS; `GET /api/v1/network` gives the administrator commands (`17` §4.8). The station does not change a firewall rule.
  - The role comes from the socket peer address, never from a header (`17` §2). A non-loopback peer that passes the `Host` and `Origin` checks is not `owner`. It needs a client token.
- *Limits of the connections (2026-12-25, NFR-REL-016, `connections.rs`).* The usual limit of Linux is 1024 file descriptors for a process, and the library needs some of them. The station closes a connection above 64 (160 on a hub) from one LAN address or above 512 from all LAN addresses, and counts it in `security.refused_connections` of the diagnostics. A loopback peer has no limit, so the browser at the station always works. A connection has a keepalive (30 s, then 3 probes 10 s apart) and, on Linux, `TCP_USER_TIMEOUT` 60 s: the connection of a tablet that left the Wi-Fi ends after about 60 s. The connection of a client that does not read for 60 s also ends.
- **No outbound network connections**, except the connections of a hub to its stations on local addresses (ADR-023). No telemetry and no update checks.
- Path handling uses ids, never user-supplied file paths. All inputs are validated with schemas.

## 10. Reliability and recovery

| Event | Behaviour |
|---|---|
| Camera unplugged | Status red, "camera lost" banner, retry every 1 s. On return: reopen, re-apply controls, resume. The session continues (pause recommended automatically). |
| Audio device lost | Same pattern. No shots are accepted while the device is lost (warning banner). |
| Station crash | On restart, sessions in `running` or `paused` state are marked `recovered` (terminal; opened in History). Up to the last flush (≤ 1 s of trace is lost; more during a slow commit, NFR-REL-001) is kept, and **all committed shots** are kept. |
| Internal error (panic) of a background task | `task_guard.rs` starts the task again after 1 s, counts it in `station.task_restarts` of the diagnostics, and sends an `error` message to the pages (NFR-REL-021). After the end of the session actor, the station stops with an error, because the state of the session is gone; a service manager starts it again. |
| Stop request of the operating system | `SIGTERM` and `SIGHUP` on Linux, the console events on Windows, and `WM_ENDSESSION` at the tray window stop the station as Quit does: it commits the open session, closes the library and ends with exit code 0 (NFR-REL-012). After `nohup`, the station ignores `SIGHUP`. *Not built:* without the tray icon, a Windows logout ends the station as a crash does. |
| Sleep of the computer | While a session runs, and for 10 minutes after it, the station asks the operating system to stay awake (`keep_awake.rs`, NFR-REL-019): `org.freedesktop.ScreenSaver` on the D-Bus session bus on Linux, `SetThreadExecutionState` on Windows. A closed lid or the command "Sleep" still works. After such a sleep, a running session is paused from the last moment before the sleep, and the clients get a message (`sleep_clock.rs`, NFR-REL-020). The station finds the sleep with two clocks of the operating system: one counts the sleep, and one does not (`CLOCK_BOOTTIME` and `CLOCK_MONOTONIC` on Linux, `QueryInterruptTime` and `QueryUnbiasedInterruptTime` on Windows). So a busy computer is not a sleep. |
| Second start with the same library | The station holds a lock of the operating system on `oosst.db.lock`. The second start opens the browser at the running station and ends; with `--no-open` it ends with an error (NFR-REL-013). When the running station has another version (`GET /api/v1/about`), for example after an update, the second start shows the page of a failed start with a link to it. It waits up to 15 s for a station that starts or stops. On a file system without locks, the station logs a warning and starts. |
| Power cut during a settings save | The former or the new settings file is complete, never an empty file (NFR-REL-009). `stored_file::replace` writes a temporary file, syncs it, renames it, and syncs the folder. The same rule applies to the station list and the tokens of the hub. |
| Damaged settings file at the start | The station starts with the default settings of this file and shows the reason. The next save moves the damaged file to `<name>.damaged.json`. |
| A value of the app settings file that is not valid *(2026-12-31, NFR-REL-022)* | The station uses the other values of the file and the default of this setting. It shows the name of the setting and the reason. The next save moves the former file to `<name>.damaged.json`. |
| A value of the current equipment profile that is not valid *(2026-12-31, NFR-REL-022)* | The station uses the other values of the profile, its camera controls, its fingerprints and its calibration versions. It shows the name of the setting and the reason. The next change of a setting of the profile stores the profile without this value. |
| Damaged library at the start | The station does not start and does not change the library. The message names the file, the reason and the newest good backup. `oosst-station restore-library` restores this backup (NFR-REL-010, `16` §8). The page of the failed start has a button for it. |
| Start that fails | When the station would open the browser, it opens a page with the error and the path of the log file (`start_error_page.rs`, NFR-INST-011). A small server on a free loopback port gives the page. It uses no part of the station, because each part can be the reason of the error. The server ends 5 s after the page, or after 30 minutes when the page has the restore button. A request needs the correct host name, and the button also a random token. |
| Disk almost full | The session is paused when less than 64 MB of room is left (free space and the pages of deleted sessions in the library). A new session, a start, a resume and an import wait until 96 MB are free. So the end of the session, deletes and settings changes always have room, and an owner with only a browser can correct the problem. A backup does not start when the disk has no room for it (NFR-REL-014). At a start with less than 8 MB free, or before an update without room for its copy, the oldest automatic backups go first; the newest one stays (`backup-room`). |
| Disk full or DB error | The session is paused, and the storage banner shows the error. The station tries the write again once per second, and each command that needs a write tries at once. After the first good write the banner goes away, and the user can resume the session. No recorded sample is lost (NFR-REL-011). The user can save each session on another device: the exports are downloads of the browser, and the station makes the `.oosst` file in memory (*2026-12-24*, `export-full-disk`). |
| Client disconnect | No effect on the pipeline. The client reconnects and resumes from its last seq. |

## 11. Observability
- Structured logging (`tracing`) to the standard output and to log files (FR-DATA-010). `station.log_level` changes the level at runtime (FR-SET-010).
  - *Implementation (2026-12-24, `log_file.rs`):* the files are in `logs/` beside the library: `oosst.log` and the older files `oosst.1.log` (the newest) to `oosst.4.log`. A file gets the next age at 5 MB, so the files use 25 MB at most.
  - A thread that logs puts the line in a queue of 4096 lines and does not wait for the disk (A4). The thread `log-writer` writes the lines. It counts each line that the queue or the disk refuses; the diagnostics show the count and the last write error, and the log gets a line with the count (A10).
  - *Added 2027-01-01.* The standard output has a queue of its own and the thread `log-output`. So a paused terminal, a slow log service or a busy disk does not stop a thread of the station. The output gets a line with the number of its lost lines; the log files have these lines.
  - The queue holds the lines from the start of the program. The writer starts when the station holds the lock of the library, so two stations never write the same file. The second start, and a dataset run (`replay`, `record-raw --simulate`), write no file.
  - An error that ends the start (for example a damaged library) and each panic are in the file. The end of the program waits up to 2 s for the writer.
  - The files have the levels `debug` and `trace` of the OOSST code only. A network library can log the content of a message at these levels, and a message can have the token of a client. The standard output has them.
- The `perf` channel and the UI footer show capture fps, processing fps, dropped frames, rejected detections, tracking quality, pipeline latency p50/p95, CPU and the audio clock-model residual.
- **Latency test mode:** the camera is pointed at the screen while the UI flashes a pattern. A 240 fps phone video or a photodiode measures the glass-to-glass latency; the station shows its own latency (Tools → Latency test, `13` §9, `19-testing-and-quality.md` §7).
- **Diagnostics bundle** export, used for bug reports. *Implementation (FR-DATA-008):* one JSON file with the station diagnostics, the versions, the app and camera settings and the last 512 KB of the log. The first design also had the device control dumps and the last 30 s of raw samples and audio in a zip; these parts are not built.

## 12. Repository layout (monorepo)
```
/README.md, /AGENTS.md, /LICENSE, /CHANGELOG.md
/changelog.d/               ← changelog fragments of the merged changes
/docs/design/               ← this specification (kept up to date with the code)
/docs/user/                 ← user guide (also the offline in-app help)
/docs/dev/                  ← developer guide
/openspec/                  ← normative requirements (specs) and changes in flight
/crates/oosst-core/         ← pure domain library (+ unit/property tests, benches)
/crates/oosst-wasm/         ← wasm-bindgen wrapper
/crates/oosst-station/      ← native app (adapters, runtime, server, storage, CLI)
/crates/oosst-codec/        ← JPEG encoder and decoder of the station, optimised in dev builds
/web/                       ← oosst-web (TypeScript/React/Vite), imports oosst-wasm
/data/targets/*.json        ← built-in target definitions (from this spec)
/data/presets/*.json        ← built-in session mode presets
/data/*.json                ← disciplines, comparisons for the share image, scoring vectors
/schemas/                   ← JSON Schemas of the data files
/testdata/                  ← small golden datasets, simulator scenarios and test fixtures
/xtask/                     ← developer commands (`cargo xtask ci`, `web`, `golden`, `package`, …)
/tools/vm/                  ← test VMs for Ubuntu and Windows (`tools/vm/README.md`)
/tools/ci/, /tools/rpi/     ← scripts of the CI, check of a Raspberry Pi board
/tools/random/              ← random tests of the station, the hub and the UI (`tools/random/README.md`)
/packaging/                 ← files of the Linux packages, the Windows installer and the Raspberry Pi image
/.github/workflows/         ← CI (Windows + Linux), release packaging
```

## 13. Build and packaging
- A Cargo workspace for the crates. The web app is built with Vite and **embedded** into the station executable with `rust-embed`, so one file runs everything.
- The UI build writes a gzip file beside each script, style and WASM file (`web/vite.config.ts`). The station sends the gzip file to a client that reads gzip, so it compresses nothing at run time (NFR-PERF-012, `17` §1).
- Release artefacts:
  - **Windows:** portable `.zip` (exe + README) and an MSI installer for one user.
  - **Linux x86-64:** AppImage, `.deb` and `.tar.gz`.
  - **Linux arm64:** `.deb` and `.tar.gz`, and an image for the Raspberry Pi 4 and 5.
- A double-click starts the station, opens the default browser at `http://127.0.0.1:<port>/`, and shows a tray icon.
- On a Linux desktop with a status tray, a tray icon shows the station state (Ready, Session runs, Session paused, Camera lost). A hub has the title "OOSST range hub" and shows the number of the lanes that are online in place of the session state (*2026-12-29*). Its menu gives Open UI and Quit. Quit stops the station as Ctrl-C does: the session actor commits the open data and closes the history library. `--no-tray` or `OOSST_NO_TRAY=1` disables the tray. Without a tray host, the station logs one warning and continues (ADR-011).
- On Windows, an icon in the notification area of the taskbar shows the same four states, with one shape and colour for each state. A click on the icon opens the UI, and its right-click menu gives Open UI and Quit (ADR-021).
- CI matrix: `windows-latest` and `ubuntu-22.04`. It builds, then runs unit, property, golden and end-to-end tests (Playwright against the station in simulator mode). The Rust gates also run on `ubuntu-24.04-arm`. The workflow `release.yml` makes the packages.
