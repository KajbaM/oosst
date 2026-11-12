# OOSST

OOSST is an open optical sport-shooting trainer. This workspace contains the specification in [`oosst-spec/`](oosst-spec/), a Rust scoring core, a Rust station, a WASM wrapper, and a React live-training interface.

## Try the simulator

Requirements: stable Rust, Node.js 18+, `wasm-pack`, and Chromium for browser tests.

```sh
cargo install wasm-pack --locked
npm ci --prefix web
npm --prefix web run build
cargo run -p oosst-station
```

Open [http://127.0.0.1:8080](http://127.0.0.1:8080). Create a session, choose a mode (preset) and an ISSF target, and use **Simulate shot**. **Free training** (the default mode) starts when you create it; match modes such as **ISSF 10 m Air Pistol – Qualification** wait for **Start** and show **Next phase** when the sighting phase can end. The simulated shooter repeats an 11-second cycle: the aim waits above the target outside the canvas, is lowered onto the target, settles into a wobbling hold, fires an automatic shot at a planned moment in the hold, shows a small recoil and follow-through, then lifts off the canvas for more than the default 1.5-second re-arm time. Hold offset, wobble and timing vary per cycle, scaled to the target's ring width, so scores look like a trained shooter's (on the 10 m targets: mostly 8-10 with many tens and the occasional 10.5+). The motion is deterministic: manual and automatic simulated shots use the same trajectory at the exact shot time, publishing the matching trace point before the shot event. A manual shot uses up that cycle's trace, so its automatic shot is skipped; later cycles keep their schedule. Manual shots are refused while the aim is off the canvas. Pause, resume, and end are available from the live screen.

## Session runtime

The station runs every session through the core session engine (`oosst_core::session`): lifecycle, phases and timers, shot kinds and statuses, numbering, series and totals. The session bar shows the active time (pauses do not count) and the core totals of the main shot kind. The live screen has these controls:
- **Undo shot** deletes the last valid shot. Each row in the shot table has **Delete** or **Restore**. **Show deleted** shows deleted rows. The other shots get new display numbers.
- **Sighters on/off** marks the next shots as sighters in free training (numbered S01, S02, …).
- **Preview on/off** keeps tracking, the trace and episodes, but registers no shots (reason `preview`).
- **Pause** stops the timers and rejects shots with reason `paused`.
- **Rejected shots** lists recent refused decisions with their reason. **Promote** makes a shot from a refused decision (for example `not_aiming`) at its own time and aim.
- When the session ends, a summary shows the totals per kind and the counts. **Discard session** asks for confirmation and then shows a 10-second **Undo discard** toast. After that time, the station deletes the session and its stored trace.

The station records each aiming episode with the core aiming state machine. Non-shot episodes of 2 s or longer (`trace.trace_min_duration_ms`) are kept in the session; shorter ones are only counted.

## Live trace behavior

Simulator and camera input use the same Rust/WASM episode and time-color model, and the station enforces the same shot re-arm rule. A shot immediately recolors the preceding trace and records 1.5 seconds of follow-through. The completed trace stays unchanged until aim is continuously outside the **whole rectangular target canvas** (or lost) for the configured duration, then returns. Leaving the scoring rings or black disk alone does not count. Configure **Settings -> Trace behavior -> Outside canvas (seconds)**; default 1.5 seconds, range 0.1-10 seconds. Short exits cancel their countdown, and changes persist across station restarts and reach all open pages. The boundary is the full fit-canvas footprint; zoom/pan cannot alter shot eligibility. Pausing/resuming does not bypass this latch. Session and target changes reset the trace; sequence/time gaps are not joined.

**Trace colors** (target toolbar) selects time colors (OOSST default or SCATT classic), movement speed, score zone or distance from group center. OOSST default is green before the control time, yellow from the control time (default 1 s) to -0.25 s, blue to the shot, red for the first post-shot second, then magenta; SCATT classic uses a -0.2 s blue boundary and red throughout follow-through. The yellow band follows the selected control time. Speed coloring is a blue-cyan-green-yellow-red gradient of the smoothed aim speed, auto-scaled to the fastest movement of the current trace (or a fixed maximum in rings/s), with a tick legend in mm/s. The **Shots** select shows no shot markers, the last shot, a series, all shots or one selected shot. Shot markers use true projectile diameter and shot numbers. The **Ghost trace** checkbox overlays the previous trace at 30% opacity during the next one, then removes it when that next trace ends. **AAP** draws the average aiming point of the control window (cyan ×) and, after the shot, a dashed line to the shot; **MPI** draws the session mean point of impact (yellow +, the 10a0 center). Each retained trace is bounded at 20,000 points.

**Live control window.** Beside the target, 10.0, 10a0, 10.5, mean speed, S2, trace length, hold radius, AAP to center, **AAP to shot** and aiming time are computed continuously over the last control time as if the shot were released now, and freeze at the shot. Live distance and speed graphs of the current trace (control time shaded, shot marked) sit below, then the shot log and session graphs as tabs. On a desktop screen the whole live view fits without page scrolling.

The target toolbar has manual play/pause, scrub, playback speed (0.25x-4x) and complete-trace controls. **Auto replay** starts one second after shot follow-through completes; new live acquisition interrupts playback. Zoom supports buttons, a slider, mouse wheel, touch pinch and drag-to-pan; **Fit target** or double-click resets zoom/pan. Ghost, automatic replay, replay speed, palette and zoom are per-browser settings. The same renderer now replays saved shots in History, including a full-trace ghost and a shot marker that appears at shot time.

**Display options** in the target view controls trace line width, **max trace length** (seconds; older parts of the drawn trace are dropped, 0 keeps everything), color fading, speed scale, score labels, scoring-ring visibility and a custom paper color with neutral/warm/yellow/white swatches. **Fade between colors** enables linear color transitions (100 ms around time boundaries). Core/WASM applies these rules identically to Live, replay and ghosts. These display-only browser preferences do not change scoring, saved measurements or the canvas re-arm boundary.

**Shot placement correction.** After a shot, press **Adjust last shot**, then click or drag on the target where the shot really landed (or nudge it with the arrow buttons/keys; step 0.1-2 mm). The bar shows the offset and the corrected score. **Apply…** asks which shots the new calibration applies to: **last shot and following shots** (earlier shots stay), **current series**, or **all shots in this session** (reposition everything). The station moves the shots and their recorded traces by the same offset, re-scores them, keeps the new zero for the following shots (camera sessions update the camera's zero offset for this target), records the correction in the session and updates every open page. Corrections larger than the ring-8 radius show a warning that the camera mount may have moved. Esc cancels.

## Live view controls (M5 web UI)

- **Last shot and series.** The side column starts with the last score (X badge, direction arrow and clock position, T, 10.0, S1, DA) and the series strip (dots by score, series total, total, average, X count). Press D to show integer scores.
- **Shot table columns.** The default is the SCATT set (No, D, R, T, 10.0, 10a0, S1, S2, DA). Use the column button in the table header to change it for this browser.
- **Zoom modes.** Select fit card, fit scoring area, fit black (default), fit 9 ring or auto (follows the trace). Keys 1–9 and 0 zoom to a ring. Double-click a ring to zoom to it. Esc or double-click outside the rings resets.
- **Replay transport** (Live and History): play/pause, step one sample, ±100 ms, jump to the shot, loop window around the shot (default −3 s … +1.5 s) and speeds 0.1×–4×. Display options set the auto-replay pause and rate.
- **Interpolated pieces.** Segments over missing samples are dashed. Display options can show them solid or hide them.
- **Composite** tab: series, session or custom selection with MPI, enclosing circle, extreme spread and R50 overlays. The **Group** checkbox (G) shows the same overlays on the live target.
- **Distance mode** (F2 or the screen button): large score, series total and time for the shooting position.
- **Nudge pad** (K or the move button): move the zero with the arrows (Shift+arrows) in `calibration.nudge_step_mm` steps, or type Zx/Zy. Select the scope: from now, current series or whole session.
- **Keyboard shortcuts.** Press ? or the keyboard button. You can change each key for this browser.
- **Footer and banners.** The footer shows stream state, latency, fps, drops, tracking quality, vision time, calibration age, microphone, storage and clients, with amber/red levels. Banners show version mismatch, camera or microphone lost, calibration missing or old, and storage errors.

All view settings of a browser are stored under `oosst.v1.view.*` (docs/13 §1.1).

## Saved sessions and analysis

Open **History** to browse/filter saved sessions, select a session and replay any numbered shot. The play button in the live shot table jumps directly to that shot's recorded trace. A running session continues while you inspect an earlier shot; the follow-through recording completes in the background. **Shot group** displays the session's impacts together. History remains available after browser reload and station restart.

**Metrics & graphs** selects visible shot-list columns, shot-detail metrics and graphs in Live/History; group, timing and raw diagnostic sections can be hidden separately. Choices and the control window (0.25-5 s) persist per browser. The default shows aiming time, 10.0, 10a0, S1 and AAP to shot, and only score/time plus distance plots rather than every measurement at once.

Available metrics now include aiming time in the target card; time-weighted 10.0/10.5 hold percentages and absolute-ten percentages around the session MPI; 20 ms centered-smoothed S1/S2 speeds; control-window/L250 path lengths; target-center distance; weighted average aim/release deviation; shot intervals; coverage; and early follow-through displacement. Group/session statistics include totals, series, MPI, extreme spread, mean radius, R50, sample SD X/Y/radial, score SD, mean/SD shot intervals and interval stability. Core tests include the specification's stationary, offset, linear/circular motion, missing-frame, group and timing vectors. Missing data remains uncovered, low coverage is flagged, and fractional window boundaries use valid bracketing interpolation. The optional old **raw diagnostic** section retains its interpolation-based AAP/path measurements for comparison, not as the SCATT values.

Interactive graphs include shot score versus actual session time, shot intervals, distance, X/Y position, instantaneous sample speed, aim score and a -1000..+100 ms release-time shift curve. Relative-time graphs mark shot time, preserve gaps, support time-axis zoom/reset and let their cursor seek the recorded trace. Session score/time points select shots. Instantaneous graph speed is deliberately labeled raw; it is not the fixed-window smoothed S1/S2 metric.

The SQLite library lives at `$XDG_DATA_HOME/oosst/oosst.db` (default `~/.local/share/oosst/oosst.db`). Set `OOSST_HISTORY_PATH` to isolate a library. A dedicated writer uses WAL and full synchronization; shot/lifecycle changes commit before publication, and accepted trace samples flush at least once per second in normal operation. Interrupted sessions are listed as **recovered** on the next startup. Session IDs are UUIDs, target definitions and core version are retained, and old sessions remain readable when a new one starts.

Only data recorded by this build onward is available: the earlier memory-only sessions and their lost traces cannot be reconstructed. This library stores accepted/published aim samples and scores, not all rejected camera detections or audio snippets. Recorded traces are displayed up to 20,000 points per replay. The implemented metric subset has a shared core registry; the full profile/audit/stream-chunk schema, backups, exports/imports, non-shot episode browser, multi-session overlays, enclosing-circle/frequency metrics, correlations, probability analysis and the full metric/plugin registry remain pending. No storage/analysis milestone is marked complete.

## Try real camera hardware

On Linux, open **Settings**, choose a capture-capable `/dev/video*` device, apply a driver-reported format/resolution/FPS, adjust live controls, and start the camera preview. Put the paper target in view, use **Find target**, then **Lock scale** for the selected ISSF target. Adjust the X/Y zero offsets if needed. Create a session with **Camera** input; while it is running, **Capture camera shot** records one detected position and scores it. If no dark circle is reported, check focus, lighting, framing, and the threshold. Windows camera adapters are not implemented yet.

Find target, Lock scale and manual camera shots reuse the active pipeline's latest decoded luma frame without stopping or reopening the camera. Live setup probes reject frames older than 100 ms and ask for a retry if a running pipeline has not delivered a recent frame. With no running pipeline, the existing one-shot capture path is used.

The microphone panel now controls **native station audio**, not a browser-local meter. Choose the camera microphone, set the dBFS threshold and refractory interval, then use **Start capture**. Capture continues when switching to Live. Start a calibrated **Camera** session: capture remains active without a preview, the real aiming trace is displayed, and a threshold crossing can record a scored shot when at least 300 ms of valid camera history and bracketing detections are available. Pause/end and capture-stop gates reject candidates, with the most recent decision shown in Settings. Stop audio explicitly with **Stop capture**.

This is an experimental absolute-threshold detector with re-arm hysteresis, not the complete shot classifier. Callback-estimated audio times and camera arrival times share the host monotonic clock; manual A/V offset is supported, but ADC/driver clock models and tap-test calibration are not. Camera shots carry `timing_approx: true`. Handling/neighbor noise can still trigger candidates; there is no high-pass/adaptive noise-floor/fingerprint stage yet. Input IDs are enumeration-scoped, selection/settings are in memory, and audio snippets/events are not durably stored.

Hardware smoke test: WN Camera VGA microphone, mono 48 kHz, about 138,000 samples in three seconds, zero dropped samples. At a deliberately sensitive -50 dBFS setting six candidates were observed and rejected because no camera session was running. A synthetic threshold-to-actor test verifies accepted scoring at interpolated aim and paused-trigger rejection; a real fired-shot/A-V accuracy test remains required.

Capture, setup vision, and preview now run on separate workers. Capture and vision have no software FPS cap; only preview is capped at 25 fps. Bounded lock-free queues drop the oldest pending frame rather than blocking capture. The Settings performance row reports capture, vision and preview FPS separately, plus driver gaps, pipeline drops, decode errors and average processing time.

Use `cargo run --release -p oosst-station` for hardware throughput testing. A ten-second WN Camera VGA MJPEG 640×480/100 fps check processed 968 frames: about 98 fps including startup, approximately 100 fps over steady-state two-second intervals, zero driver gaps/pipeline drops/decode errors, and about 5.6 ms mean decode-plus-prototype-detection time. Preview remained near 25 fps. This is not the ten-minute performance acceptance or the complete D1/D2 detector benchmark. Running camera sessions now retain capture independently of preview and keep a bounded timestamped detection history for trigger interpolation; capture timestamp normalization and full tracking gates remain incomplete.

All network access is local to `127.0.0.1`. The browser UI is embedded into the station at build time. For UI development, keep the station running and start Vite in another terminal:

```sh
npm --prefix web run dev
```

Vite runs at [http://127.0.0.1:5173](http://127.0.0.1:5173) and proxies API/WebSocket requests to the station.

## Checks

```sh
cargo xtask ci        # fmt, clippy (native + wasm32 core), tests, settings-schema sync, cargo-deny
cargo xtask web       # prettier, eslint, typecheck, vitest
cargo xtask schema    # regenerate web/src/generated/settings.schema.json after changing settings
npx --prefix web playwright install chromium
npm --prefix web run e2e
```

`cargo xtask ci` needs `cargo-deny` (`cargo install cargo-deny --locked`) and the `wasm32-unknown-unknown` target. All settings, defaults, ranges and their appendix-A scope/apply metadata live in `oosst-core::settings`; the CI check fails when the schema and `oosst-spec/docs/appendix-a-configuration-reference.md` disagree. The station serves the schema at `/api/v1/settings/schema`. Station flags: `--port <n>`, `--open`/`--no-open` (default opens the browser), `--tray`/`--no-tray` (default shows the Linux status tray icon; `OOSST_NO_TRAY=1` also disables it), `--simulate <scenario.json>`, `--help`.

The production build compiles `oosst-core` to WebAssembly and imports its version in the UI. The e2e command builds the UI, starts the station on port 18080 using `OOSST_PORT`, and uses an isolated SQLite library plus a temporary copy of camera settings. Tests cover live scoring, camera/audio setup, trace lifecycle, and a real two-shot recording/history/replay/analysis flow on desktop/mobile. Hardware tests still require exclusive camera access; stop any normal station preview before running them.

## Current scope

The station can now use real Linux V4L2 cameras for device discovery, driver-reported controls and mode/FPS selection, persisted settings, and a continuous setup preview across MJPEG and common luma formats. Settings can find a dark target circle and lock scale from the selected built-in target's official black diameter. The setup detector uses connected-component occupancy rather than internal-edge perimeter for confidence, so scoring-ring markings do not dominate the score; robust D1/D2 detection is still unimplemented. During a running camera session, **Capture camera shot** records and scores one detected target position using that camera/target calibration. Camera settings live in `${XDG_CONFIG_HOME:-~/.config}/oosst/station-settings.v1.json`; set `OOSST_SETTINGS_PATH` to use another file. The integrated camera was verified in MJPEG and YUYV at 640×480/30 fps, and an attached external USB camera in MJPEG at 640×480/30 fps, including live control read-back, mode application, JPEG preview, and settings reapplication after station restart. Higher-rate training capture and sustained-throughput acceptance remain unverified.

The live scored session has two explicit input modes. Simulator mode produces a smooth target-sized trace and synthetic shots. Camera mode suppresses synthetic input, streams real detected aim, supports native threshold-triggered shots, and retains **Capture camera shot** for manual checks. Sessions, scores and accepted trace samples are now persisted in SQLite and available through History. Native microphone capture and basic automatic scoring are implemented, but precise A/V calibration, the full shot classifier, robust D1/D2 tracking and release soak/accuracy gates remain incomplete.

**Real hardware is required for the intended product and release.** The simulator only enables development and early UI testing; it does not replace camera/microphone adapters, hardware calibration, or the real-device acceptance checks in M6 and the release checklist.

Windows Media Foundation, full vision/audio processing, full storage/profile/audit schema, calibration wizards, the full match-mode UI (phase timer display, signal cue playback, preset editor), advanced analytics, coach pairing, exports, and complete replay timeline/overlay tools remain roadmap work. The simulator does not yet synthesize camera frames or audio, consume scenario files, or export ground truth. See [`oosst-spec/docs/20-roadmap-and-milestones.md`](oosst-spec/docs/20-roadmap-and-milestones.md) for the complete implementation sequence.
## Licence

OOSST is free software under the GNU Affero General Public License v3.0 or later (`AGPL-3.0-or-later`). See [`LICENSE`](LICENSE) and ADR-008 in [`oosst-spec/docs/15-technology-decisions.md`](oosst-spec/docs/15-technology-decisions.md).
