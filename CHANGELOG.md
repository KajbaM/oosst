# Changelog

All notable changes to OOSST are in this file. The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and the versions follow [Semantic Versioning](https://semver.org/). `cargo xtask release-check <tag>` refuses a release tag without its section here.

## [Unreleased]

### Added

- Metric presets (FR-MET-011): the panel "Metrics & graphs" has the select "Metric preset" with Default, Aiming, Shot release and Scoring, and the button "Reset to default". A preset sets the visible shot metrics only. The select shows "Custom" when you change one metric. "Reset to default" sets "Control window", the metrics, the graphs and "Raw diagnostic metrics" to the defaults. The core defines the preset sets once, and the UI reads them through `metric_presets_json`.
- Simple and advanced mode (FR-UI-008): the switch "Advanced mode" is in the heading of each settings group and of Diagnostics. A new browser starts in the simple mode. The simple mode hides the advanced settings, the driver details of the camera controls, the debug view, the detection method statistics, the simulator controls and the technical cards of Diagnostics. A hidden setting still applies. A group shows "Advanced settings changed: N" when hidden settings are not the default, with a button that shows them. The browser keeps the mode in `oosst.v1.view.ui_mode`.
- Setting levels (FR-UI-008): the settings schema marks each setting `basic` or `advanced` in the field `x-oosst-level`. 34 settings are basic, for example the camera, the orientation, the zero, the microphone threshold, the theme and the lane. All other settings are advanced. A test fails for a setting without a level.

### Changed

- Settings pages (FR-SET-001): the Camera page shows the preview and the camera controls only. The threshold, "Find target", "Lock scale" and the zero are on the Detection page and on the Calibration page, next to the detection result. The selects and number fields outside a settings field have the height and the font of a settings field. The input select of Sound and the intro text of "Scoring and metrics" use the normal text size, and "Stop capture" stays on one line. A button that deletes something after a confirmation is red, and a button in a table uses the UI font.
- Settings apply at once (FR-SET-001): the settings pages have no Apply buttons. A valid value applies when you leave the field or press Enter, and a select or a checkbox applies at once. An invalid value shows its problem and is not sent. Each group keeps one "Reset to defaults". The capture mode, the zero and the orientation also apply at once.
- Settings fields (FR-SET-001): all settings pages use one field style with one height and one font. The hint of each field has one format, for example "Default 7. Range 0 to 50.", and an enum shows its translated name, for example "Default Centre to shot." instead of "Default center_to_shot.". The source line shows only for a value that is not the default.
- Texts of the UI and the user guide (FR-UI-006, NFR-USA-007): 77 messages use shorter sentences, the active voice and the words of the glossary. For example, "control window" is now "control time", "ISSF-conform" is now "Conforms to ISSF rules", and the reasons of a rejected sound say what failed. Messages do not show requirement ids or design document references. The UI and the user guide use British spelling.
- Headings (FR-UI-006): the small upper-case labels above 24 headings are removed, for example "PROFILES" above "Shooters" and "SETTINGS" above each settings group. The labels that give information stay: the camera back end, the status of a saved session, the time axis of the live graphs, the simulator mode and the end of a session.
- Text size (FR-UI-006): no text of the UI is smaller than 11 px. Before, labels, units and chart axes used 7 px to 10 px. The labels of the live metric tiles use the UI font, so that they stay whole.
- Look of the UI (FR-UI-006): menus, popovers, dialogs and toasts have one soft shadow, also in the light theme, where they had a white shadow before. The session bar and the target stage have a solid background, the status lights do not glow, and the UI uses the system font. Headings use sentence case, and the readiness checklist and the device selects use the text size of the panels around them.
- Settings (FR-CAL-008, FR-DET-004, FR-NET-007 removed, A12): the settings `lens.k1`, `lens.focal_px`, `d4.enabled` and `network.https` and the value `D4` of `detector.primary` and `detector.consensus_set` are removed. A stored settings file, equipment layer, settings import or session with them still loads. The station logs each removed key and each changed value. A `detector.primary` of `D4` becomes the default `D1`.
- Readiness in the top bar (FR-PRO-003): the Live view has no readiness card. When no session runs, the top bar shows the worst readiness status, "Ready", "Check" or "Not ready", and a click, Enter or Space opens the readiness checklist as a popover. Escape or a click outside closes it. While a session runs, the top bar shows the input source.
- Readiness line (FR-PRO-003): when a readiness item fails, the Live view shows one banner line with the next step of the first failed item, "+N more" for the other failed items, and one "Open settings" button. A station banner of the same settings group gives no second line. An item that needs a check gives no line.
- Composite (FR-COACH-003): the Live view has no Composite tab. The side panel has the tabs Shots, Statistics and Session graphs. The Composite panel of the Coach view keeps the composite, and the G key keeps the group overlay of the live target.
- Controls (FR-UI-009): each button, text or number input and select of the UI has one height (32 px), one font (the system font, 12 px), one padding and one border, from the design tokens. A select no longer uses the font of the browser, and the controls of one row align on one line. A web test fails for a control style with a literal size or font outside `theme.css`.
- History session page (FR-UI-009): the action row has Shot group, "Shot delay (µs)" with its input, Apply delay, Export and Delete session on one line with one height. Each label is beside its control.
- History totals (FR-PAR-007): the History session page shows the totals and the group values only in the session info panel. The summary grids under the header and the tile row are removed, and the analysis options have no "Group statistics" and "Timing statistics" switches. The info panel also shows the best shot, the worst shot and the score SD, and "Average time per shot" is now "Pace (average time per shot)". A stored view preference with the removed switches still loads.
- History sub-tabs (FR-HIST-001…004): History has the tabs **Sessions** and **Progress**. Progress shows the progress chart, the personal bests and the training calendar at the full width, for the sessions of the filters. The sidebar has only the filters and the session list, with one filter per row, so no filter clips its text. The browser keeps the tab in `oosst.v1.view.history.tab`.
- Progress chart (FR-HIST-002): the x axis shows dates in the date format of the browser and not day numbers. With the grouping "Session", the points are in the order of their start time, so the line no longer goes back on a day with more sessions. The legend shows the newest value, or the value under the pointer, and no longer "--". The progress route `GET /api/v1/history/progress` has the new field `started_utc`.
- History tables (FR-UI-009): each table of the History session page has the full width of its panel and scrolls inside the panel when it is wider. No table clips its text, for example the column "MPI X/Y mm" of the series table.

### Fixed

- Setting ranges (NFR-MAIN-003): the fields of the refractory time, the A/V offset and the trace length take their range from the settings schema. The threshold has no fixed fallback values. A test fails when a settings control has a fixed `min` or `max`.
- Device access hint on Linux (NFR-INST-005): Diagnostics and the start log show "Join the groups video and audio" only when no camera node or no microphone node gives your user read and write access. Before, the hint showed also when logind gave your user access through an ACL entry, which is the case on most desktops.
- Diagnostics (FR-SET-010): the values of the Station card show on one line. Before, a permission warning took the label column of the card, and each value showed one character for each line. The version shows only in About, not also in the Station card.
- Microphone selection "Automatic" (FR-CAP-009): when the camera comes back after an unplug, or when you select the camera after the capture started, the station opens the camera microphone within 2 s. Before, the station kept the microphone of the computer, which also hears other shooters.
- AppImage (NFR-INST-007): the AppDir has the PNG icon `oosst.png`, so `appimagetool` makes a valid `.DirIcon`. Before, the 0.8.5 build warned that `.DirIcon` is not valid, and a future `appimagetool` refuses to build such an AppImage.

## [0.8.5] - 2026-12-13

### Added

- Keyboard access (NFR-USA-003): a "Skip to main content" link is the first control of each page. The tab lists of the top bar, the Live session panels, the scope graphs, the preset editor and the target editor react to the arrow keys, Home and End. The dialogs take the focus when they open, a modal dialog keeps it, Escape closes the dialog, and the focus goes back to the control that opened it. The Target change dialog has no Escape, because the session waits for a decision. Each focused control shows the amber focus ring, also the scroll areas, the date fields and the fields of the New session dialog.
- User guide (NFR-USA-007, NFR-USA-008): the pages `use/tools.md` and `use/diagnostics.md` describe the Tools view and the Diagnostics view, and the History page describes the shot delay of a saved session. The Help link of the Tools view and of the Diagnostics view now opens these pages; before, it opened the start page and the troubleshooting page.
- Cameras on Windows (experimental): the Media Foundation adapter lists USB cameras with a stable id, finds a connected camera without an open of the device, reads and writes the KS camera controls, reports and selects the modes, and captures frames for sessions and the setup view with the asynchronous source reader. Tested on Windows 10 only.
- Microphones on Windows: the station reads the USB identity of each input from the device tree, so the automatic microphone selection finds the camera's microphone by its USB vendor and product id, as on Linux (FR-CAP-009). Before, only a match of the camera name in the input name was possible.
- Status icon on Windows (NFR-INST-002): an icon in the notification area of the taskbar shows the station state (Ready, Session runs, Session paused, Camera lost). A click opens the UI, and the right-click menu gives Open UI and Quit. `--no-tray` and `OOSST_NO_TRAY=1` disable it, as on Linux.
- Windows installer (NFR-INST-001): the release has `oosst-<version>-windows-x86_64.msi`. It installs OOSST for the current user without administrator rights, in `%LOCALAPPDATA%\Programs\OOSST`, with the start menu entries "OOSST" and "OOSST simulator". An uninstall keeps the library and the settings. The Windows README and the install page of the user guide describe the camera, the microphone, the tray icon and the msi.

### Changed

- Tests (NFR-PORT-002): the Ubuntu CI job also runs the live and replay viewing tests (tag `@viewing`) on Firefox and WebKit. `OOSST_E2E_BROWSERS=firefox,webkit` selects these projects in `web/playwright.config.ts`; without it, `npm --prefix web run e2e` runs the Chromium projects as before.
- Texts for Windows: the `--tray` help of the station and the camera preview hint no longer name only Linux or V4L2.
- Windows texts (NFR-PORT-001, FR-NET-001, FR-NET-003): Settings → Camera and the device cards name the real camera back end (Media Foundation on Windows, V4L2 on Linux, Simulator) from the new `platform` of `GET /api/v1/info`; before, Windows showed "VIDEO4LINUX" and "No V4L2 devices found". A microphone that the Windows privacy settings block gives "Windows blocks access to the microphone …" in place of "access denied". With LAN access on, the Network section on Windows tells that Windows Defender Firewall must allow `oosst-station.exe` on private networks, with the program path and the `netsh advfirewall` commands for an administrator (`firewall` of `GET /api/v1/network`); the user guide has the steps. The QR code address puts the Windows adapters of Hyper-V, WSL, VirtualBox and VMware after the Wi-Fi and Ethernet adapters.
- Settings view (FR-SET-013): the settings are in seven groups (Camera, Detection, Calibration, Sound, Scoring and display, Library, Station), and the view shows one group at a time. A vertical tab list selects the group, also with the arrow keys, Home and End. The address shows the group (`#settings/<group>`), and the browser keeps the last group. "Open settings" of the readiness list opens the group that fixes the item. The detector parameters are in a closed "Advanced parameters" part, and a settings form puts its fields in columns. The user guide has a new page "Settings".
- API (NFR-SEC-003): a JSON request body with an unknown field, a missing field or a wrong type now gets 400 `invalid_args` with the JSON error body; before, the answer was 422 with plain text. The session, data, equipment, zero, audio and camera requests now refuse an unknown field; before, the station ignored it.
- Datasets (FR-DATA-009): `record-raw --simulate` records without data loss, also under CPU load. The simulated camera delivers each frame of the scenario, the simulated devices and the recorder wait for the pipeline, the simulated microphone does not run ahead of the simulated camera, and the recording ends when the frames and the audio reach the end of the duration. A safety limit of 10 × the duration plus 30 s ends a recording with `complete: false` and `notes` `safety_limit`, and `record-raw` exits with an error. The console line shows the late frames and the recorder waits. Live sessions with the simulator and recordings with a real camera do not change.
- API (NFR-SEC-003): the station now sets its request body limit of 2 MiB explicitly and tests it. A larger body gets 413 with the JSON error body and the code `too_large`; before, the answer was plain text. The session file import keeps its limit of 1 GiB.
- Nightly soak (NFR-REL-002, NFR-PERF-001): the Nightly workflow runs the 2 h soak at 100 fps (`OOSST_SOAK_FPS`), because its runner cannot render the simulated camera at 250 fps. The aim latency limit of the soak is 25 ms plus one frame period. The 250 fps soak on the idle development host is a step of the release checklist.
- Windows soak (NFR-REL-002): the soak test measures the memory of the station on Windows (the working set, and the private bytes in the log); before, it read Linux `/proc` only and used 0 kB on Windows. A failed memory measurement now stops the soak. The Nightly workflow runs the 2 h soak at 100 fps also on `windows-latest`, with the same limits.
- Session memory (NFR-REL-002): the session actor keeps the aim samples of each shot for the metrics patch in a compact form (24 bytes for each sample, not 40). A session of 900 shots keeps 7.6 MB, not 12.6 MB.
- Session history (NFR-REL-002, FR-DATA-002): the shots of the session snapshot are shared records. A full write copies pointers, not the shots, and the writer formats only the shot rows that changed. At 900 shots a full write after a change takes 7.5 ms in the session actor, not 12.8 ms.
- Session history (NFR-REL-002, FR-DATA-002): a full write serialises only the shots that changed, and puts the kept text of the other shots into `snapshot_json`. The stored text does not change. The link of the shot rows to their episodes and sound events checks only the rows that wait for a link, not all shot rows. At 900 shots a full write after a change takes about 6.5 ms in the session actor, not 8.9 ms.
- Session engine (NFR-REL-002): the station gets the allowed session actions from one check for each command in the core, without 26 copies of the session state. At 900 shots a state message takes 0.12 ms in the session actor, not 1.1 ms.
- Live session (NFR-REL-002, FR-SHOT-006): the station computes `shot.metrics_patch` outside the session actor, and only for the shots whose centre inputs changed. At 900 shots a shot takes 0.5 ms in the session actor, not 29 ms. The patch can come some milliseconds after `shot.created`, and the next periodic write stores its values.
- Live session (FR-MET-002): after a placement correction, a promoted shot or a delete, restore, exclude or include of a shot, the station computes the metrics of the changed shots again from the stored samples, as the recompute job does, and sends them in `shot.metrics_patch`. Before, the live values differed from History: a correction patched only the centre values, and a promoted late shot had no trace values. `GET /api/v1/diagnostics` counts failed computations in `session.metrics_job_failures`.
- Metrics (FR-MET-002, Q-MET-5): `interval_s` of a shot now uses the latest shot before it that counts in the results, also in History and in the recompute job. Before, History used the shot before it in the list, and the recompute job the shot with the next lower number, so a deleted or excluded shot gave other values than in the live session.
- Station (NFR-REL-002, NFR-LAT-001): the input loop asks the session actor each 20 ms for the session fields that it reads, not for a copy of the whole snapshot with all shots. The copy grew with the session and stopped the actor 50 times each second, while the camera samples waited.
- Diagnostics (NFR-REL-002, NFR-LAT-001): `GET /api/v1/diagnostics` shows the aim latency in three stages, `session.aim_latency_stages_ms`: frame time to the end of vision, end of vision to the session actor, and the work in the actor. The soak test prints them each 5 min, and the actor load test prints the parts of each actor step.
- Cameras on Windows (FR-CAP-002): the camera list and the modes report now give the USB link speed (for example 480 Mbit/s), so each mode shows its bandwidth level against the USB budget and a lower mode when it does not fit. Before, the level on Windows was always `unknown`.
- Cameras on Windows (FR-CAP-001): a USB camera with a microphone now gets the serial number of its USB device, as on Linux. Its id, for example `usb-32e6_9221-251226001-index0`, no longer changes when the camera is connected to another USB port.
- Tests (NFR-INST-006, NFR-INST-008): the `--version` line and the refusal of a newer history database have tests with the requirement ids. The behaviour does not change.
- CI (NFR-MAIN-004, NFR-PORT-002): a failed gate on Windows now blocks a pull request, as on Linux. The Windows job runs the Playwright suite on the installed Edge (`OOSST_E2E_CHANNEL=msedge`); the Linux job keeps Chromium.
- Protocol (FR-NET-010): each `shot.created`, `shot.updated` and `shot.metrics_patch` message has `shots_revision`, the revision of the shot list after the change. `shot.created` also has `index`, the place of the shot in the full list. The session snapshot has `shots_revision` and `shots_offset`. A placement correction that the engine cannot rescore still sends `shot.updated`.
- The UI keeps the full shot list of the live session itself (`web/src/liveShots.ts`). It applies each `shot.*` message by revision, also `shot.metrics_patch`, and loads `GET /api/v1/session` again after a missed message or a `gap`.
- Protocol (FR-NET-010, docs/17 §3.4): each `state` message, the `welcome` snapshot and the `snapshot` reply have only the last 20 shots of the live session, with `shots_offset`. Before, they had all shots: about 2.8 MB of JSON at 900 shots, about once each second. Client authors: get the full list from `GET /api/v1/session`, and keep it with the `shot.*` messages and `shots_revision`.
- History (FR-DATA-002): when the live session did not change since the last write, the periodic write stores only the new trace samples and the session duration. The full session snapshot is written after each change and at least every 10 s. Before, the station wrote the full snapshot each second, also without a change: about 1.7 MB at 900 shots, while the session actor waited. A recovered session can now be up to 10 s old in its clock and timer; its shots and samples are complete.
- Station (NFR-PERF-009): the async runtime has 4 worker threads, not one for each processor core, and each station thread has a name (`top -H` and `/proc` show it). `GET /api/v1/diagnostics` shows `station.runtime_workers`. The soak and the CPU test print the CPU time of each thread name.
- Protocol (FR-NET-011, docs/17 §3.4): each `state` message and the `welcome` and `snapshot` replies carry the last 20 `episodes` and the last 20 `sound_events`, with `episodes_offset` and `sound_events_offset`. `GET /api/v1/session` keeps the full lists. The station writes each `state` message once as JSON text, and it copies only the changed episodes into the snapshot. The sound log and the rejected-shots list of the UI keep the older events of the session.
- Camera pipeline (windows-support 2.1): the first-frame and loss timeouts, the preview JPEG and the start mode move from the V4L2 adapter into the shared camera code, for the Windows adapter. The behaviour on Linux does not change. The pure stream part of the Media Foundation adapter (`camera/mf_stream.rs`: modes report, stride, drop count, error texts) has its tests on Linux.
- Updated dependencies (Rust): qrcode 0.15.0, if-addrs 0.16.0, windows-sys 0.101.0, mdns-sd 0.22.1, zune-core 0.5.4, `zstd` 0.14 (zstd 1.6.0), `miniz_oxide` 0.9, `tokio-tungstenite` 0.30 (tests only), `ksni` 0.3.8 and `sha2` 0.11.3.
- Updated dependencies (web): lucide-react 1.89.0, vite 8.4.2, typescript-eslint 8.75.0, `globals` 17.15, `@types/node` 22.20.7 and TypeScript 5.9 (development only). The PDF writer returns a `Uint8Array<ArrayBuffer>`, which TypeScript 5.7 and later need for a `Blob`.

### Fixed

- History statistics (FR-REP-002, NFR-PORT-002): the score trend chart is no longer built again on each render. Before, a History replay built a new chart in each frame, and in WebKit (Safari) each new chart moved the page by about 20 px, so a click on Next shot during a replay could miss the button.
- Trace replay (FR-REP-002): the playhead now reads `performance.now()` in each animation frame. Before, it used the time stamp of the frame callback. In a loaded Windows 11 VM that time stamp stayed the same for more than 1.5 s, and it was up to 1.4 s behind `performance.now()`. The replay then stopped, or showed a point before the start of the loop window. The playhead also never moves back before the position where the replay started.
- A paused camera session no longer shows the error banner "Camera lost: no frames". The station stops the camera capture during a pause, so the camera is not lost. The camera and microphone loss banners still show during a pause.
- Microphone loss (FR-CAP-008, FR-CAP-009): the station now shows the loss of a microphone within 1 s also on Windows. Before, the close of a removed USB microphone blocked for about 2 s, and the loss showed 2 s after the last audio. With no audio input at all, the loss reason is now "Microphone lost: no audio input is connected" (before: "generic"), and the input shows as not connected.
- The import of a `.oosst` file with Replace now stays in the library when the replaced session is the last session of Live. Before, the station wrote the old session over it again within 1 s.
- An import of a file of the session that you just ended now gives "identical". Before, the station could save the ended session again and the import gave a conflict.
- Replace of the session that runs in Live now gives an error. End the session, then replace it.

### Security

- `serde_json` 1.0.157 fixes RUSTSEC-2026-0649 (a `RawValue` from a map could hold more than one JSON value) and RUSTSEC-2026-0650 (stack overflow in the parse of deeply nested input).

## [0.8.0] - 2026-12-04

### Added

- Live aiming trace with time, speed, score-zone and group colours; replay with a transport, loop window and speeds; quick replay of the last shot.
- Shot detection from the sound with dry-fire and live-fire modes, sound fingerprints and an A/V tap test.
- Camera setup on Linux (V4L2), target detection and tracking, and a calibration wizard (orientation, scale, roll, A/V offset, MPI zero).
- Sessions with match presets, sighters, series, timers and signals; a preset editor; a coach view with LAN pairing.
- Hold and release metrics, group statistics, timeline lanes with brush selection, scope graphs, charts, trace overlays, non-shot episodes.
- History with filters, progress charts, personal bests, a training calendar and the comparison of two sessions.
- Exports: CSV of shots and traces, JSON summary, target PNG and SVG, `.oosst` session files with import, and a PDF report.
- Settings: settings file export and import, the source of each setting, scoring and metrics forms, display options, a light theme, custom targets with an editor.
- Data page: automatic daily backups (the newest 7 are kept by default, `storage.backups_keep`), backup now, restore and delete all sessions.
- Tools: reduced-distance, height and lens calculators, and a target print tool.
- User guide in `docs/user/`.
- Import of a conflicting `.oosst` session as a copy with new ids (Replace, Copy or Cancel).
- An experimental Windows zip (`oosst-<version>-windows-x86_64.zip`) with the station and the simulator. Cameras do not work on Windows yet.

### Changed

- The camera pipeline and the simulated camera run on every platform; the V4L2 adapter is Linux-only.
- The simulated camera renders and encodes its frames ahead of time on 2 to 4 worker threads. Before, one thread could not keep 250 fps and skipped frames on a busy machine.
- JPEG encoding is in the new crate `oosst-codec`, built optimised in dev builds (ADR-018).
- The station sets a 1 ms timer resolution on Windows.
- `cargo xtask version` also moves the "Unreleased" entries of this file to the section of the new version.
- Updated dependencies: `rand_core` and `rand_chacha` 0.10 (the same random streams), `criterion` 0.8, `jsdom` 31, `prettier` 3.10, `typescript-eslint` 8.74, the GitHub actions `checkout`, `setup-node`, `upload-artifact` (v7) and `download-artifact` (v8).
- Updated dependencies: React 19, `lucide-react` 1.x, ESLint 10 with `eslint-plugin-react-hooks` 7 (the React Compiler rules stay off, see `openspec/GAPS.md`), `rusqlite` 0.43, `base64` 0.23, `mdns-sd` 0.22, `rust-embed` 8.14, `arc-swap` 1.9.5.

### Fixed

- A recompute of a stored session changed some stored positions in the last digit. JSON numbers now read as the nearest value.
- After "delete all sessions" or a backup restore, the held ended session was written to the library again.
- A shot whose follow-through was open at the session end changed the stored session after the end.
- A new aiming episode could leave the replay playhead on the new trace.
- The flicker alias used the mean frame rate, which dropped frames made too low.
- Free disk space on Windows was not read.
- A system without audio devices made the audio device list read a null pointer.
- `oosst-station record-raw` could run past its duration when the frames came as fast as it wrote them.
- `oosst-station replay` gave other shot decisions when the CPU was busy. A replay now drops no frame and no audio sample, its timeouts follow the recorded data, and it fails with the counts when it loses data.
- A shot decision could reach the session before the camera samples that it used, and the re-arm rule then rejected the shot.
- The calibration wizard said "The wizard result is not stored" twice.
- The memory of a long session grew with each shot: the station kept a copy of the whole aiming episode for each shot.
- During a session, the Settings, History, Tools and Diagnostics views rendered again many times per second, and the page reacted slowly.
