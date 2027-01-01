# 13 — UI/UX Specification

The UI is a **web single-page application** (`oosst-web`). The station serves it, and any modern browser on the same machine or the LAN can open it. This document specifies the views, components, interactions, rendering rules and visual-design guidelines.

---

## 1. Principles

1. **Readable at a distance.** The shooter looks at the laptop screen from the shooting position, 1–3 m away. The Live view has a **Distance mode**: score digits ≥ 72 px, the target canvas ≥ 60 % of the screen, minimal chrome.
2. **Information density for coaches.** The Coach and History views are professional tools, comparable to commercial trainers, with dense tables and synchronised graphs.
3. **Every visible control works.** No dummy controls. Every setting is validated against the server schema (`14-system-architecture.md` §6).
4. **Per-client view settings.** Colour mode, zoom, scope, panel layout, decimal/integer display and theme are stored per browser in localStorage under keys `oosst.v1.view.<view>.<key>`. They never change other clients.
5. **Timing honesty.** The trace is drawn from sample timestamps. Gaps are shown as gaps. Interpolated pieces are dashed. Latency is shown in the footer.
6. **Distinct visual identity.** Avoid the generic AI dashboard look (§12).
7. **Accessibility.** Keyboard operable; WCAG 2.1 AA contrast; a colour-blind-safe trace palette option; all icons have labels or tooltips.
8. **i18n-ready.** All strings in a message catalogue (ICU MessageFormat). English is the default. Units are metric. Dates use the format of the browser. Numbers always use a decimal point, also the axes and the legends of the charts (2026-12-31, `web/src/chartNumbers.ts`). A number field also takes a decimal comma and shows it as a point (NFR-USA-011, 2026-12-31): a browser with English texts drops the comma, so `4,5` gave 45. The mouse wheel scrolls the page and does not change a number field (NFR-USA-012, 2026-12-31).

### 1.1 Per-client view settings (implementation)

All view settings go through one helper, `web/src/viewSettings.ts`. A key is `oosst.v1.view.<view>.<key>`. A value that is not valid gives the schema default. The settings do not go to the station.

| Key | Content | Default |
|---|---|---|
| `target.display` | Trace line width, rings, scores, paper, colour mode, speed scale, shot markers, max trace length, AAP and MPI crosses, palette, custom colour intervals, smoothing, on-target glow | core `display::DisplaySettings` |
| `live.trace_palette` | Time colours: `oosst` or `custom` (the intervals of `target.display`). An older stored value gives the station default (`21` Q-UX-2). | `display.trace_color_preset` |
| `live.zoom_mode`, `live.zoom_manual`, `live.zoom` | Fit mode, manual zoom on/off, manual zoom factor | `display.zoom` |
| `live.smooth_zoom` | Smooth zoom on/off | `display.smooth_zoom` (on) |
| `live.show_interpolated` | `dashed`, `solid` or `hidden` | `display.show_interpolated` |
| `live.group_overlay_on`, `live.group_overlay` | Group overlay on the live target and the overlay set | off, `display.group_overlay` |
| `live.ghost`, `live.auto_replay`, `live.auto_replay_pause_ms`, `live.auto_replay_speed_pct` | Ghost trace and auto-replay | `display.ghost_previous` (on), `live.auto_replay.*` |
| `live.replay_speed`, `live.replay_loop_on`, `live.replay_loop` | Replay speed and loop window | 1×, off, `live.replay_loop.*` |
| `live.columns` | Shot table columns | Classic set (§5.3) |
| `live.score_mode` | `decimal` or `integer` (shortcut D, and the switch of §1.3) | `decimal` |
| `live.spike_delay` | Spike delay of this client: the station sends a new aim point one frame late, so a spike can be removed (FR-DET-009). Settings → Scoring and display has the control. A change connects the stream again with a resume. | `display.spike_delay` (on) |
| `live.distance_mode` | Distance mode | off |
| `live.session_details` | "More details" of the New session dialog is open (§4) | closed |
| `live.zero_kept` | The last zero proposal that the user refused (session id and shot ids, FR-CAL-018) | empty |
| `composite.scope` | `series`, `session` or `custom` | `display.scope` |
| `calibration.nudge_step_mm` | Nudge step | `calibration.nudge_step_mm` |
| `analysis.preferences` | Control time, metric columns and graphs of History | core `AnalysisPreferences` |
| `ui.theme`, `ui.language` | Theme, and the language when a second catalogue exists (§2) | `display.theme`, `en` |
| `ui.shortcuts` | Changed shortcut keys (action → keys) | §5.1 table |
| `history.scope` | Scope filters of the History session list: `discipline`, `mode` (preset id), `from` and `to` (local days, `YYYY-MM-DD`; empty = no filter) (§6) | all empty |
| `history.share_options` | The choices of the share image (§6.5): format, picture, scores, headline, facts, date and session name | post, trace, the score display, automatic, automatic, on, off |
| `history.progress_value`, `history.progress_grouping` | The value and the grouping of the Progress chart (§6) | `average`, `session` |
| `history.progress_simulator` | The progress values include the sessions with the simulator (§6, FR-HIST-006) | `false` |
| `history.chart`, `history.chart_x`, `history.chart_y`, `history.chart_histogram` | The chart of the Charts panel and its values (§6.3) | `correlation`, `aiming_time_s`, `score`, `score` |
| `history.trend_metric`, `history.scope_graph` | The metric of the trend chart, and the tab of the scope graphs | `score`, `distance` |
| `history.tab` | Sub-tab of History: `sessions` (one session) or `progress` (§6) | `sessions` |
| `history.overlay_mode`, `history.overlay_position`, `history.overlay_scope` | The trace overlay of the History target: single trace, Compare or All traces, and its position and scope (§6) | `single`, `shot_point`, `session` |
| `history.report_sections` | The sections of the PDF report (§8) | all sections |
| `hub.results.source`, `hub.results.best` | The source of the results page of the hub, and "best result only" (§5.4) | `lanes`, off |
| `tools.discipline`, `tools.practice_distance_m`, `tools.eye_offset_m`, `tools.eye_height_m`, `tools.lens.pixel_pitch_um`, `tools.lens.black_px`, `tools.sight.*`, `tools.print.*` | Inputs of the Tools view (§9). A value that the schema refuses stays on the page with a message and is not stored. | `tools.*` |
| `live.signals` | Signal choice of this client: `play`, `visual` or `mute` (`12` §3.3) | `display.signals`; null gives `play` for the `owner` and `visual` for a `coach` or a `viewer` |
| `preview.max_fps`, `preview.max_width` | Preview limits of this browser: frames per second and width in px of the camera preview. Settings → Camera has the controls below the preview. A change opens a new preview stream (`08` §8.2). | `preview.max_fps`, `preview.max_width` |
| `composite.center_mpi` | "Centre on MPI" of the composite: the drawing moves the group so its MPI is at the target centre (§6.3) | off |
| `settings.group` | The last group of the Settings view: `camera`, `detection`, `calibration`, `sound`, `display`, `library` or `station` (§7) | `camera` |
| `live.last_session` | The choices of the last session that this browser created: session name, target, preset, shooter and discipline, and the station default preset of that time (FR-SES-012, §4) | none |
| `live.start_guide_hidden` | The user closed the start guide (§3.1) | off |
| `live.demo_session` | The id of the last demo session of this browser, for its notice (§3.1) | empty |
| `live.sensor_values` | The Live view of this client shows the newest value of each selected sensor (FR-SEN-009). Settings → Camera → Devices has the control. The Coach view has the panel "Sensors" for the same values, hidden in both presets | off |
| `coach.layout` | Coach view layout: the preset (`tablet` or `wide`) and an ordered list of panels with `id`, `visible` and `span` (§5.2) | `tablet` preset |
| `settings.length_unit` | Unit of the detection lengths: `pct` (% of the image width) or `px` (FR-DET-017, §7.3) | `pct` |
| `ui_mode` (full key `oosst.v1.view.ui_mode`) | Simple or advanced mode of the UI: `simple` or `advanced` (FR-UI-008, §7) | `simple` |

The stream client id (`oosst.v1.client_id`, docs/17), the client token (`oosst.v1.client_token`) and the device name (`oosst.v1.client_name`) are protocol identities, not view settings. The drafts of forms (§12) are in `sessionStorage` under `oosst.v1.draft.*`.

*Implementation state (2026-11-17):* `live.signals` has its default rule (`web/src/signalChoice.ts`). The live view shows the control "Signals" next to the timer bar, with the values Play, Visual only and Mute (FR-MOD-004).
- Play gives the beeps, the speech synthesis of voice cues, the light frame and the label.
- Visual only gives the light frame and the label. The label shows the text of a voice cue for 2 s, or the colour of a light cue for 1 s.
- Mute gives no output. The client does not count a cue that its choice does not play.
- A change of the choice applies to each cue that is not due yet.

### 1.2 Reads over REST (implementation)

A view reads its data with one hook, `web/src/useLoad.ts` (NFR-USA-009).

- One read runs at a time. A new path, a reload and the end of the view abort the read before it.
- The data belongs to its path, or to the `subject` of the view, for example the session id. The data of another subject never shows. A new path of the same subject keeps the shown data until its answer.
- A failed read keeps the shown data and gives the error. The next good answer removes the error.
- A poll starts the next read after the answer, not on a fixed timer.
- A failed read starts again after 3 s, or after the poll time of the view, until there is an answer (NFR-USA-010). `useLoad` does this for each view. The live stream reads the session, the trace settings and the full shot list with the same time.
- `replace` shows the answer of a command. An older read that still runs does not count. A function changes one part of the shown data, and a running read starts again.

A state of the view that belongs to one session, shot or camera uses `web/src/useStateOf.ts`: another subject starts with the initial value in the same render. The ESLint rule `react-hooks/set-state-in-effect` refuses a state change at the start of an effect.

### 1.3 Score display
*Added 2026-12-27 (`score-display`, FR-SCO-010).* The switch **Decimal | Integer** (`web/src/ScoreModeSwitch.tsx`) selects the score display of the browser. It is in the session bar of Live, the toolbar of Coach, the sub-tab row of History, the toolbar of the hub, and Settings → Scoring and display. All switches show the same view setting `live.score_mode`.

- **Follows the switch:** the scores of the shots (also on the target), totals, averages, SD, best and worst values, series and phase tables, the score trend, the graph "Intervals", the History list, the progress chart, the personal bests, the session comparison and the PDF report.
- **Whole points:** in the integer mode the core sets each shot to its integer score before it computes a value (`score_mode` of `session_statistics_json` and `personal_bests_json`, A2). The best series can thus be another one than in the decimal mode.
- **Both values:** the total of the session bar, the total of the report and the totals of the results board of the hub show the selected value first and the other value after it. The info rows "Total" and "Average" always show the decimal value and then the integer value.
- **Stays decimal:** the decimal distribution, the correlation, aim-score and timing-shift charts, the score chance and the preview of a shot correction. They need the tenths.

## 2. Global layout

```
┌────────────────────────────────────────────────────────────────────────────────────────────┐
│ ◎ OOSST  [Live] [Coach] [Settings] [History] [Tools] [Diagnostics]  Help  Lane A · 3 OWNER │  top bar
│                                    ● STATION CONNECTED  SIMULATOR  running · 32:15 · 23 sh │
├────────────────────────────────────────────────────────────────────────────────────────────┤
│                                    view content                                            │
├────────────────────────────────────────────────────────────────────────────────────────────┤
│ cam 100.0 fps · proc 100.0 · drop 0 · track 99.8% · lat 21/34 ms · cpu 18% · 🎤 ▂▃▅ · 🔗 2 │  footer
└────────────────────────────────────────────────────────────────────────────────────────────┘
```

- **Top bar:**
  - View switcher: Live, Coach, Settings, History, Tools and Diagnostics.
    - *Added 2026-12-26 (FR-UI-011, `browser-back`):* the address of the page has the view: `/`, `/coach`, `#settings/<group>`, `#history`, `#tools/<id>` or `#diagnostics` (`web/src/viewAddress.ts`). Each change of the view adds one step to the browser history. A tool or a settings group replaces the address without a step.
  - Help link (§11), theme select, and a language select that shows only when a second catalogue exists.
  - Session status, elapsed time and shot count, outside the Live view. In the Live view, the session bar shows them, with the mode phase and the timer (§5.1).
  - Keyboard button: opens the list of the shortcuts (§5.1).
  - Connection status and role badge (owner / coach / viewer).
  - Readiness indicator (FR-PRO-003, §3). When no session runs, it shows the worst readiness status and opens the readiness checklist. While a session runs, it shows the input source.
  - Lane name and number, for example "Lane A · 3" (FR-PAR-019). The name is `station.lane_name`, else the host name. *Station (2026-11-15):* the UI reads them from `welcome.data.station` and from the `station` message of the `state` channel (`17` §3.2). Thus each connected client shows a lane change at once. History shows the lane of the session start in the session list and in the session heading.
- **Footer (on every view):**
  - Capture fps and processing fps.
  - Dropped frames over the last 60 s.
  - Tracking quality.
  - Pipeline/end-to-end latency (p50/p95).
  - CPU %.
  - Audio level mini-meter.
  - Number of connected clients.

  Each item turns amber or red when it crosses its threshold (`appendix-a-configuration-reference.md`, `ui.footer.*`).

  Implementation (FR-UI-001): the UI reads `GET /api/v1/diagnostics` every 2 s. The station `perf` channel (`17` §3.9, FR-NET-005) gives the capture and processing fps, the drops, the tracking quality, the pipeline latency and the CPU. When the newest `perf` message is older than 3 s, the UI calculates these values from the polls. The station counters are cumulative, so the UI calculates rates from the difference between polls:
  - Capture and processing fps over the newest 5 s. Amber below `fps_warn_pct` of the mode fps, red below 50 %.
  - Drops over 60 s. Amber above 0, red above 1 % of the frames.
  - Tracking quality over 10 s (FR-TRK-005), from the core. Camera: valid tracker samples / processed samples. Simulator: received samples / expected samples of the live trace. Amber below `tracking_warn_pct`, red more than 10 points below it.
  - Latency p50/p95 from the stream client. The pipeline latency p50/p95 from `perf`, else the vision time per frame. Amber or red above `latency_warn_ms`.
  - Calibration age. Red when there is no calibration, amber after `calibration_age_warn_days`.
  - Microphone level, storage state and connected clients.
  - CPU % of one core, only from `perf`. Amber above `cpu_warn_pct`.
- **Banners:** camera lost, damaged camera frames (FR-CAP-013), a computer that is too slow for the camera mode (FR-CAP-016), microphone lost, calibration missing or expired, storage error, version mismatch (with the button "Load the page again"), different clocks.
  - *Added 2026-12-24 (FR-UI-004, `station-clock`):* the UI compares `generated_unix_ms` of each `GET /api/v1/diagnostics` answer with the clock of the browser. A station time between the request and the answer is no difference. From 5 minutes, the banner tells how much the station clock is behind or ahead. It does not tell which clock is wrong, because the UI cannot know it. Reason: a Raspberry Pi has no real-time clock (`21` Q-PI-2).
- **Toasts:** command results, rejected sounds (optional), pairing events.
- *Implementation (2026-11-15, FR-UI-001, FR-UI-004, FR-NET-003):*
  - The top bar shows the role badge `OWNER`, `COACH` or `VIEWER` from `welcome.data.role`.
  - The UI hides each control whose command is not in `welcome.data.permissions`. A camera shot uses the class of `session.end`. The UI never is the enforcement; the station checks each command and route. *Refined 2026-12-31 (`remote-unknown-role`):* before the `welcome`, a page on another computer hides all these controls, because its role is not known. A page on a loopback address is the page of the owner and hides nothing.
  - A control that calls a REST route uses a command of the same role class (`web/src/access.ts`). The History delete and restore use `session.discard` and `session.discard.undo` (owner). The History recalibrate, shot correction and shot exclusion use `calib.set_zero`, `calib.last_shot` and `shot.exclude` (coach). The calibration wizard uses `calib.wizard.start` (owner). A camera shot uses `session.end` (coach).
  - A remote browser without a valid client token goes to `/pair`. This occurs on a REST answer 401 `unauthorized`, on `error` `revoked` or `unauthorized` of the stream, and on a 401 of a read route after the WebSocket upgrade fails. The client deletes the stored token first. The `/pair` page tells the reason. A client that opened the station on a loopback address (`localhost`, `127.x`, `::1`) is the owner and never goes to `/pair`.
  - The Tools tab is after History. Every role sees it, because the tools send no station command (§9).
  - The Settings tab needs `detector.set`, so a `viewer` has no Settings view. The camera device and capture mode need `camera.set_mode`. Only an `owner` sees Settings → Station → Network (§7.4).
  - An owner client shows a toast for each pairing event of the `log` channel (`pairing.paired`, `pairing.ended`, `pairing.revoked`, `17` §4.8). The toast has the client name and the event.

## 3. Readiness checklist

The product has no Home view (`21` A-RDY-1, closed 2026-11-27). The first design had a Home view with shooter cards, a **New session** button, **Resume**, a notice for a recovered session and the 10 recent sessions. These functions are in other views now:

- The Live view has **New session**, and it shows the running or paused session.
- History lists the sessions (§6). A recovered session (after a crash) is terminal; History opens it like an ended session.
- Settings → Library → **Shooters** has the shooter profiles (§7.4).

**Readiness checklist** (live):

- Camera ✓ (fps)
- Microphone ✓
- Calibration ✓ (age; a warning if > 14 days old or the target changed)
- Disk space ✓

Each item links to its fix.

- *Implementation (2026-11-24, FR-PRO-003, FR-CAL-016):* the station decides each item (`GET /api/v1/readiness`, `17`). An item that is not ready tells the next step and has an "Open settings" button. The UI reads the station again every 5 s while no session runs.
- *Added 2026-12-25 (FR-SEN-006, change `sensor-streams`):* the item "Sensors" shows only with a selected sensor. It names each sensor that is not connected. Its worst status is `warn`, so it gives no line in the Live view.
- *Changed 2026-12-16 (FR-PRO-003, change `live-readiness-popover`, `21` A-RDY-1 and A-RDY-5):* the project owner found that the checklist card used the top half of the Live view. The Live view has no checklist card now.
  - The readiness indicator of the top bar shows the worst status when no session runs: "Ready" (green), "Check" (amber) or "Not ready" (orange). It shows "Readiness" before the first answer, and "Check" when the station does not answer.
  - The indicator is a button. A click, Enter or Space opens the checklist as a popover below it. The popover takes the focus. Escape, a click outside or a second click closes it, and the focus goes back to the button (NFR-USA-003).
  - While a session runs, the indicator shows the input source ("SIMULATOR" or "CAMERA INPUT") and opens no popover.
  - When an item is `fail` and no session runs, the Live view shows one banner line (§2, FR-UI-004). The line has the next step of the first failed item in the order camera, microphone, calibration, disk, and "+N more" for the other failed items. Its "Open settings" button opens the group of that item. A `warn` item gives no line.
  - The line takes the place of a station banner of the same settings group, so the Live view shows no second "Open settings". Only the Live view shows the line.

### 3.1 Start guide

*Added 2026-12-24 (FR-UI-010, change `start-guide`).* Before the first session since the station start, the Live view of a station without a complete camera setup shows one band below the session bar. It has two parts:

- **See how it works:** the button "Try a demo" starts a session with the simulator, the preset `free_training` and the title "Demo". The New session dialog does not open.
- **Set up my camera:** the steps camera, microphone and calibration with their state from the readiness, the text of the first open step, and one button that opens its settings group. A step is open when its item is `fail`, as in the New session dialog (§4).

The guide shows only to a client that can create a session and run the calibration wizard. It takes the place of the readiness line of §3. The button "Hide this guide" closes it for this browser.

*Changed 2026-12-30 (FR-UI-010, FR-PRO-003, change `simulator-readiness`):* a station with simulated devices (`--simulate`) uses the calibration of its scenario, so its calibration item is ready. The guide of such a station has only the part "See how it works".

During the demo, a notice in the same place tells what the trace, the shots and the replay show. Its button "End the demo and set up my camera" ends the session and opens Settings → Camera.

*Refined 2026-12-25 (change `phone-target-first`):* at 760 px width and less, the start of the demo moves the page to the notice, so that the notice and the target show together. On each screen, the demo notice is above the target only (`live-demo-fits`). The shot table that it names then stays beside the target at 1366×768.

## 4. New session dialog

All fields are prefilled from the selected preset and the shooter's last session.

| Section | Fields |
|---|---|
| Who and what | Shooter; equipment profile (shows camera and calibration status); discipline/target; practice distance and print scale (from the calibration profile) |
| Mode | Preset (Free training, ISSF match, ISSF final, Drills…, custom). Editable preset parameters (`12-sessions-modes-and-workflow.md`): shots per series, sighters, time limits, phases, signals. "Save as new preset". |
| Scoring and metrics | Totals in decimal or integer (preset default); control-time window (default 1.0 s); aiming-zone rule |
| Meta | Title, notes, tags, conditions (free text) |
| Checks | Calibration age; "Quick zero (5 shots) first" checkbox |

Actions: **Start**, Cancel.

*Implementation (checked 2026-12-03):* the dialog has Session name, Mode (the preset), Target, Input source (Camera or Simulator), Shooter, Equipment profile, Discipline, Notes, Tags and Conditions. The actions are **Create session** and Cancel. Not built: the practice distance and print scale, the Scoring and metrics row (Settings → Scoring and display → Scoring and metrics has the defaults, §7.4), editable preset parameters with "Save as new preset" (Settings → Library → Presets has the editor), and the Checks row.

*Changed 2026-12-24 (change `camera-first`, FR-SES-001):* each new dialog starts with the input source Camera. When the readiness of the camera, the microphone or the calibration is `fail` for the selected target, the dialog shows one line for each item, with a button that opens the settings group of the item. The simulator needs none of them. The input source, the target, the mode and the session name come first. The other fields are in the closed part "More details" (`oosst.v1.view.live.session_details`), which opens by itself when a shooter or a discipline is selected.

*Changed 2026-12-28 (change `session-dialog-memory`, FR-SES-012):* the dialog starts with the session name, the target, the preset, the shooter and the discipline of the last session that this browser created (`oosst.v1.view.live.last_session`).

*Added 2026-12-30 (change `new-session-once`, FR-SES-014):* "Create session" is disabled until the station answers. A double click asks for one session. Before, the second request got "End the active session before creating another", and the user saw this error although the session started.

- The choices stay after a reload of the page and after a restart of the station.
- A choice that does not exist any more, for example an archived shooter, has the usual start value.
- A new value of `session.default_preset` takes the place of the last preset.
- The input source is always Camera (FR-SES-001). The notes, tags and conditions are empty. The station keeps the current equipment profile.
- "Try a demo" does not change the choices.

*Changed 2026-12-17 (change `simple-shot-trigger`, FR-SES-001, FR-SHOT-015):* the dialog has no fire mode field. The station labels each shot live or dry (`09` §5.1b), and the gun type of the equipment profile gives the fire mode of the live shots.

## 5. Live views

### 5.1 Live (shooter) view
**Layout, landscape, ≥ 1280 px wide:** left 62 % is the **Live target**; right 38 % is a column with:
1. **Last-shot card:** score (decimal or integer per client), X badge, direction arrow and clock position, plus the key metrics T, 10.0, S1 and DA.
2. **Series strip:** series total, shots n/N as dots coloured by score, session total, average, X count.
3. **Shot table:** compact, last 10 rows, Classic columns (§5.3). A shot outside its window has the mark "Outside", with the effect on the total in its tooltip (*2026-12-27*, FR-SES-005).
4. **Mini composite:** current series or session, with the group overlay. *Changed 2026-12-16 (FR-COACH-003, change `live-readiness-popover`):* the Live view has no composite. The Group toggle and the G key show the group overlay on the live target, and the Composite panel of the Coach view (§5.2) shows the composite.
5. **Controls:** Pause/Resume, Undo, End, next phase (for example "Start match"), Preview-mode toggle, sighter toggle (free training), and a calibration nudge pad (collapsible). "Undo shot" and "Adjust last shot" show as disabled until the first shot, so a shot does not move the other controls (*2026-12-31*, FR-LIVE-006).

**Portrait or narrow screens:** the target goes on top and the cards below.

**Distance mode** (toggle `F2` or a button): the target plus the giant last score, series total and timer only.

**Calibration during a session** (`10` §6.6):
- After the calibration shots of a quick zero, a card above the target offers to move the zero (FR-CAL-018). "Keep the zero" closes the card in this browser (`live.zero_kept`, §1.1).
- With hole detection on (FR-CAL-013), the shot log shows the last hole, the zero change and the number of holes that the zero did not use, with the reasons.

**Rejected shots** (FR-LIVE-011): the shot log shows only the newest rejected shot. "Older (n)" opens the other ones.

**Live target component:**
- The target is rendered from its definition (§10.1). Zoom levels: *fit card*, *fit scoring area*, *fit black*, *fit 9-ring*, *auto* (follows the current trace extent with hysteresis), plus pinch and wheel zoom with pan. Double-click resets.
- The **current episode trace** is drawn live. Its colour mode is per client (§10.2). The legend is always visible.
- **Persistence:** when the target is lost, the trace stays until the next episode starts. The previous shot's trace can optionally be shown as a faded ghost.
- Shot markers: the last shot is highlighted. Previous shots of the series or session are shown per the "show shots" option `display.show_shots` (none / series / session / last / selected; default series). When an undo removes the selected series or shot, the view shows the current series or the newest shot.
- An **on-target glow** appears while the aim point is inside the 10.0 zone (option).
  *Implementation (2026-11-18, FR-LIVE-002):* the core sets `on_target` in the styled trace when `display.on_target_glow` is on, the trace is live (not finished), and the drawn aim point scores 10 (the score-zone rule). The canvas then draws a light ring with a soft halo on the 10 ring, under the trace. The checkbox "On-target glow" is in the display options.
- A **running aiming-time** counter (T) appears while aiming (option).
- A tracking-quality ring indicator is drawn around the canvas corner: green / amber / red.

**Timer and signals** (modes): the phase name, a countdown in mm:ss with tenths under 10 s, and remaining shots. Signals use:
- Sound: beeps or voice ("Start", "Stop", "Load") with configurable volume.
- An optional full-window coloured frame: green = window open, red = stop. This is used for duel/rapid drills.

*Refined 2026-11-17 (FR-LIVE-005, FR-MOD-006, FR-MOD-007).* Implementation of the timer bar, the elimination markers and the conformity flag:
- The timer bar is in the session bar, after the session status. It shows the phase label, the countdown, the remaining shots and the window state. A target swap break shows the label "Target change".
- The values come from the core timer view (`timer_view`, `17` §3.5): `remaining_us`, `shots_left` and `window`. The station sends the view 4 times per second on the `timer` channel. Between two views the client counts down with its own clock. It does not go below 0, and it does not change the window state. A stopped timer (pause) does not move.
- The countdown shows `mm:ss` at 10 s or more and `ss.t` under 10 s. The value is truncated, so the countdown never shows more time than is left.
- `shots_left` is the phase quota minus the shots that fill the quota (`12` §3.2). A phase without a quota shows no remaining shots.
- The window state shows "Window closed" and the time until the window opens, or "Window open" and the time until it closes. Only windowed phases show it.
- Distance mode keeps the timer bar, with a larger text.
- Elimination markers (FR-MOD-006): the snapshot field `elimination_points` holds the match shot numbers after which the core emitted an elimination point. The series strip shows a marker after the dot of that shot. The live shot table shows a marker row between that shot and the next shot. A client that connects late or reloads gets the markers from the snapshot.
- Conformity flag (FR-MOD-007): the end-of-session summary and the History session heading show "Does not conform to ISSF rules" when `issf_conform` of the stored summary is false. Below it, a list shows one label per core reason in `nonconformities`: `paused_timed_match`, `time_extended` and `wait_skipped`. *2026-12-31 (`conformity-claim`):* when `issf_conform` is true, they show nothing. The core checks only the timing, so the page must not say that free training or a match with extra shots conforms. The labels are in the i18n catalogue.

**Keyboard shortcuts** (configurable; shown with `?`). Conventional trainer shortcuts are kept where browsers allow:

| Key | Action |
|---|---|
| Space | Replay the last shot (conventional: Space) |
| 1…9, 0 | Zoom to ring 1…9; 0 = ring 10 (conventional) |
| Z | Cycle zoom modes |
| P | Pause / resume |
| U | Undo last shot |
| N | Next phase |
| V | Preview mode on/off (FR-PAR-008) |
| K | Calibration panel (nudges with Shift+Arrows) |
| C | Cycle colour mode |
| G | Toggle group overlay |
| S | Scope: series ↔ session |
| D | Decimal ↔ integer display |
| F2 | Distance mode |
| Alt+N | New session |
| Ctrl+O | Open a session (History) |
| Ctrl+P | Print / PDF report (*2026-11-27:* in History it opens the PDF report dialog of the open session; in other views the browser keeps the key) |
| F11 | Fullscreen (browser) |
| Esc | Close overlay / reset zoom |
| ? | Help |

USB presenters and foot pedals that emulate keys work automatically.

Implementation notes (FR-UI-003, FR-PAR-003, FR-LIVE-001):
- The help overlay (`?` or the keyboard button) lists the shortcuts and lets the user change or clear a key. A key that another action uses moves to the new action.
- Further keys: Enter = simulated or camera shot, A = adjust the last shot, F = reset zoom, `,` / `.` = step one sample, `[` / `]` = 100 ms, J = jump to the shot, L = loop, PageUp / PageDown = previous / next shot in History (§6.1).
- Shortcuts do not operate while a text field has the focus. Esc and function keys always operate.
- *Keyboard access (2026-12-11, NFR-USA-003, `keyboard-accessibility`):*
  - The first Tab of the page shows the link "Skip to main content". Enter moves the focus to the start of the view content; the address does not change.
  - Each control shows the signal amber focus ring (`--c-amber-50`) when it has the keyboard focus, also a scroll area that the browser puts in the Tab order and a date field with a focused picker button.
  - A tab list (view tabs, session panels, scope graphs, preset editor, target editor) selects the next and the previous tab with the arrow keys, and the first and the last tab with Home and End. Each tab stays in the Tab order. The Settings groups keep only the selected tab in the Tab order (§7).
  - A modal dialog (New session, Keyboard shortcuts, end-of-session summary, Target change, shot correction confirmation, History delete confirmation) takes the focus when it opens: the session name, Cancel of a delete, else the first control. Tab and Shift+Tab stay in the dialog. Escape closes it. When it closes, the focus goes back to the control that opened it, or to the start of the view content when that control is gone.
  - The Target change dialog has no Escape: the session waits for the shooter to confirm the new target or to skip.
  - A confirmation in the page (PDF report sections, session import conflict, settings file import, backup restore, backup delete, delete all sessions) takes the focus, and Escape cancels it. It does not keep the focus.
- *Implementation (2026-11-19, FR-UI-003):* F11 toggles full screen for the whole page with the Fullscreen API (`document.documentElement.requestFullscreen()`, `document.exitFullscreen()`). The page uses the key, so the browser does not also toggle its own full screen. The help overlay lists "Full screen" in the View group, and the user can change or clear the key. When the browser refuses the change, a toast shows the reason.
- A zoom factor of 1 frames the scoring area with a margin. A fit mode frames its circle with the same margin. Auto zoom frames the newest 2 s of the trace. It zooms out at once when the trace leaves the view. It zooms in only when the needed zoom is 1.35 times the current zoom or more.
- Double-click on a ring zooms to that ring. Double-click outside the rings or Esc returns to the fit mode.
- Rubber-band zoom (FR-PAR-003): hold Shift and drag a rectangle with the mouse. The view zooms so that the longer side of the rectangle fills the canvas. The rectangle centre moves to the canvas centre. A rectangle shorter than 12 logical units (of 800) does not zoom. A drag without Shift pans. In the shot correction mode, a drag moves the shot and does not zoom. Only the main mouse button drags. The other buttons do not move the view or the shot.
- Smooth zoom (FR-PAR-003, `display.smooth_zoom`, on by default): a zoom button, a fit mode, a ring zoom, auto zoom, a rubber band or a reset changes the view in 250 ms. The zoom changes by the same ratio in equal times. The wheel, the zoom slider, the pinch and the pan change the view at once. When the browser asks for reduced motion (`prefers-reduced-motion: reduce`), each change occurs at once. The checkbox "Smooth zoom" is in the display options.
- The help overlay lists the mouse and touch gestures of the target in the table "Mouse and touch". These gestures are not configurable.
- Distance mode hides the toolbars, the legend and the session figures. The side column shows the last score, the series total, the total and the session time.

*Refined 2026-12-17 (`ui-simple-advanced`, FR-UI-008):* the target view has the simple and the advanced mode of §7 (`web/src/targetViewSettings.ts`).
- In the simple mode, the toolbars and "Display options" show only the controls of a `basic` key: trace colours, shots, auto replay, trace length, shot marker, scores, rings and zoom. The trace colour select sets `display.color_mode` and `display.trace_color_preset`; it shows because one of its keys is basic.
- Controls without a settings key stay in both modes: MPI, Group, the series and shot selects, the replay transport and the zoom buttons. The paper colour presets set `display.paper_color`, so they hide with it.
- The session bar button for distance mode and the score display switch are not part of the target view. They show in both modes.
- "Display options" has the switch "Advanced mode" and the notice "Advanced settings changed: N" at its top. A control that the advanced mode shows only in one colour mode counts only in that mode.

**Auto-replay after the shot** (FR-PAR-001, classic trainer behaviour; on by default): when the post-shot window ends, and after `live.auto_replay.pause_ms` (default 1 s), the shot's trace replays in the live target at `live.auto_replay.speed_pct` (default 100 %). The shooter can watch the aiming they could not see while aiming. A new aiming episode interrupts the replay immediately.

*Quick replay (2026-11-21, FR-LIVE-009):* Space or "Replay trace" replays the trace of the last shot on the live target itself; the "overlay" of FR-LIVE-009 is this replay, not a separate window. Space again pauses it.

**Live control window** (FR-MET-001 live): beside the target, the classic control metrics of the live trace are evaluated continuously as if the shot were released now — 10.0, 10a0, 10.5, mean speed, S2, L, hold radius, AAP→centre, AAP→shot and aiming time — and freeze at the shot, so the shooter sees the release window they just shot. The values come from the same core metric functions as the shot table (`oosst_core::live`). Live distance-from-centre and speed graphs of the current/last trace sit below, with the control window shaded and the shot marked. On desktop the target, control metrics, graphs, shot log and session controls fit the viewport without page scrolling.

**Preview mode** (FR-PAR-008): tracking and trace display run normally, but shots are not registered. A "PREVIEW" badge is shown. Used for setup and hold practice.

### 5.2 Coach view
A **configurable grid** of panels. The layout is saved per client and includes two presets: "Tablet" and "Wide".
- **Live target.** Same component as §5.1.
- **Camera preview with overlay**, in raw / mask / edges / ROI modes. It shows the detected circle and the calibrated centre crosshair, plus fps and confidence. The preview is streamed only while this panel is visible.
- **Composite.** Series n / session / custom selection. Overlays: MPI cross, enclosing circle, extreme-spread line, R50 circle (each a toggle). Only the Coach view has the composite (FR-COACH-003). The side panel of the Live view has the tabs Shots, Statistics and Session graphs. History has no composite (`21` Q-UX-4).
- **Shot table.** All columns (§5.3), sortable. Each row opens the shot detail drawer.
- **Statistics.** Series and session aggregates (`11-metrics-and-analytics.md` §4).
  *Implementation (2026-11-19, FR-MET-004):* the statistics show the trace group values of the core for the shots in scope: `ef_trace`, `aim_stability` and `aim_accuracy` (`11` §4). The core computes them from the metric rows in `session_statistics_json`. The UI only formats them. History shows the same statistics.
- **Live graphs.** Distance from centre vs time and speed vs time for the current episode, scrolling, with the shot marker and 10/9 ring reference lines.
- **Notes.** Quick tags (configurable: "flinch", "good follow-through", "late", "breathing", "trigger") and free text. A note attaches to the selected shot or to the current time.
- **Sound event log.** Candidates with their decision and reason, the fire kind ("Live shot" or "Dry shot"), the similarity to each taught fire kind (for example "live 0.93 · dry 0.12"), a mini waveform, and promote/reject buttons.
- **Session controls.** Same as Live, plus phase management. The panel has the timer bar of the Live view: the phase, the time left, the shots left and the window (*2027-01-01*).
- **Calibration panel.** Nudge, last-shot correction (click on the target), MPI zero, scope selection.

*Implementation (2026-11-18, FR-COACH-001):* the Coach view is at `/coach` (`17` §1). The top bar has the tab "Coach".
- `web/src/coach/layout.ts` has the panel registry, the two presets and the layout operations. A registry entry has the panel id, the title and the minimum column span.
- The "Tablet" preset has 2 columns: session controls, live target, shot table and statistics. The composite is hidden.
- The "Wide" preset has 3 columns: session controls, live target, composite, statistics and shot table.
- The user selects a preset, and shows, hides or moves a panel up or down in "Edit layout". The user cannot resize a panel. A preset sets each span.
- Each change goes to `oosst.v1.view.coach.layout` (§1.1). A stored layout that is not valid gives its preset, else the `tablet` preset. A panel that is not in a stored layout is added at the end, hidden.
- The panels use the components of the Live view with the same props: `TargetView`, `ShotTable`, `SessionStats` and `SessionControls`. The Composite panel uses `CompositeView`, which only the Coach view shows. The station checks each command, and the panels hide the controls that the role cannot use.
- "New session" opens the New session dialog of the Live view.
- Below 720 px width, the grid has one column.

*Implementation (2026-11-18, FR-COACH-002, FR-COACH-004):* the camera preview panel and the live graphs panel are in `web/src/coach/mediaPanels.tsx`.
- `web/src/CameraPreview.tsx` has the MJPEG preview and its debug overlay. Camera settings and the camera panel use it.
- The preview turns the image and the overlay with the mounting orientation and roll of the current calibration version (docs/10 §3). Camera settings gives the orientation of Settings → Calibration. The camera panel reads `GET /api/v1/calibration-profiles/current` with the same function. The frame size of a quarter turn comes from the camera mode, else from the camera calibration.
- The camera panel shows the preview of the selected camera during a camera session only. It shows the debug view selector, the capture fps of the `perf` channel and the confidence of the newest fused circle. The default debug view is `roi`: it shows the detected circle and the calibrated centre crosshair. The view `raw` has no confidence.
- The camera panel streams only while it is visible. A hidden panel is not mounted. A panel off the screen (`IntersectionObserver`) or a hidden page has no image element. Leaving the Coach view unmounts the panel. At unmount, the client removes the image source, sends `preview.config {debug: "raw"}` and closes the debug socket. *Added 2026-12-25:* when the preview stops, the panel shows the reason of the station and the button "Try again". A new session or another camera starts the preview again.
- The station counts each frame to a preview client in `preview_sent`, also for a client that shares the session capture. Diagnostics show the counter in `camera.performance`, with `debug.frames`. *Added 2026-12-25 (A10, `preview-cost`):* `preview_skipped` counts the frames that a client of the session capture does not get, because it reads too slowly. They are not in `drops` of the `perf` message: the camera lost no frame.
- Both presets have the camera preview panel and the live graphs panel, hidden. The user shows them in "Edit layout". In "Wide", they come below the session controls.
- The live graphs panel uses `LiveGraphs`, as the Live view does. It adds the 10-ring and 9-ring reference lines. The core function `ring_score_limit_mm` gives each distance with the scoring thresholds of the shot score: the gauging and the session projectile. The panel draws only while it is on the screen.

*Implementation (2026-11-18, FR-COACH-005):* the notes panel is in `web/src/coach/NotesPanel.tsx`.
- A click or Enter on a row of the Coach shot table selects the shot. A second click clears the selection. The notes panel shows the selected shot and a button that clears the selection.
- The quick tags come from the app setting `coach.quick_tags`. Without a station value, the panel uses the schema default.
- A quick tag or a saved free-text note sends `annotation.add` on the WebSocket (`17` §3.7). With a selected shot, the command has its `shot_id`. Without one, the command has no `shot_id` and no `t_us`, and the station sets the current session time.
- Each note row has Edit and Delete. They send `annotation.edit` and `annotation.delete`.
- The client reads the notes of the session with `GET /api/v1/sessions/{id}/annotations` at the start, for a new session and after each new connection. Each `notes` message then changes the list.
- The shot table row of a shot with notes has the note texts as its tooltip, in the Live view and in the Coach view.
- Both presets have the notes panel, hidden. A `viewer` sees the notes but has no quick tags, no note form and no Edit or Delete.

*Implementation (2026-11-18, FR-SHOT-012):* the what-if panel is in `web/src/coach/WhatIfPanel.tsx`.
- The panel has the fields `audio.max_rise_ms`, `audio.rel_margin_db` and `audio.fingerprint_min`, with the labels and the bounds of the detection settings.
- Run sends the changed values to `POST /api/v1/audio/what-if` (`17` §4.1). The table shows the recorded and the new decision of each audio event of the session, newest first. An event that the replay cannot evaluate again shows "Not re-evaluated" (`09` §5.3).
- Apply sends the tested patch to `PATCH /api/v1/settings/app`. Apply is available only after a Run with the same values.
- The panel states that only detected candidates are re-evaluated.
- Both presets have the what-if panel, hidden. A `viewer` sees the limit text and no field or button.

**Shot detail drawer:** a zoomed target with the shot's trace, timeline lanes (§6.2), all metrics, notes, Replay and Delete/Restore.

*Implementation (2026-11-18, FR-COACH-007, FR-SES-011):* the shot drawer is in `web/src/coach/ShotDrawer.tsx`.
- A selected row of the Coach shot table opens the drawer. A second click on the row or the close button clears the selection.
- The drawer is a sticky column beside the panel grid, so it does not cover a panel. Below 1100 px width, it is a sheet at the bottom of the screen (§11).
- The drawer reads the stored shot of the live session with the History replay components. It shows the zoomed target with the trace, the timeline lanes, all metrics of the registry and the notes of the shot.
- Replay plays the recorded trace of the shot again.
- Delete or Restore sends `shot.delete` or `shot.restore`. The kind selector sends `shot.set_kind` (`17` §3.9).
- A change of the shot in the session state reads the stored shot again. A role without a command sees no control for it.

*Implementation (2026-11-18, FR-COACH-008):* the calibration panel is in `web/src/coach/CalibrationPanel.tsx`.
- One scope selector has "From now", "Current series" and "Whole session". Its first value comes from `calibration.default_scope`.
- The panel has the nudge pad of the Live view. A nudge moves the zero by `calibration.nudge_step_mm` with the selected scope (`POST /api/v1/session/zero`).
- "Adjust last shot" starts the last-shot correction of the Live view on the target of the panel. The selected scope is the first choice of the scope prompt. "From now" gives "Last shot and following shots" (`10` §6.7).
- MPI zero sends `calib.mpi_zero {last_n, scope}` on the WebSocket (`17` §3.9). The number of shots has the default and the range of `calibration.mpi_shots`. The panel shows the zero change, and a warning for a large change (FR-PAR-012).
- The station sends the moved shots to every client in the `state` message.
- Both presets have the calibration panel, hidden. In "Wide", it comes in a full row above the target.
- A `viewer` sees the target and no calibration control.

### 5.3 Shot table columns
*Added 2027-01-01 (`shot-in-missing-frames`, FR-SHOT-017).* A shot with `pos_approx` has the mark "Approx." after its number, and also in the last-shot card of the Live view. The tooltip tells the reason.

Default visible columns, in classic style (definitions in `11-metrics-and-analytics.md` and `03-analysis-feature-set.md`):

| Col | Content | Format |
|---|---|---|
| No | Shot number. Sighters are shown as "S1, S2…" or with a grey background. | int |
| D | Direction arrow (8-way) | glyph |
| R | Score | 10.6 / 10, with an X marker for inner ten |
| T | Aiming time | s, 1 decimal |
| 10.0 | % of time in the 10.0 zone during the control time | %, integer |
| 10a0 | % of time in the "absolute 10" zone during the control time | %, integer |
| S1 | Mean aim speed, last 1.0 s | mm/s, 1 decimal |
| S2 | Mean aim speed, last 0.25 s | mm/s, 1 decimal |
| DA | See the metrics doc | mm, 1 decimal |
| L | Trace length, last 1.0 s (option) | mm |
| Δt | Time since the previous shot (option) | s |

Optional columns are added from the **metric registry** (`18-extensibility-and-future-sensors.md` §5) without code changes. Column visibility is per client.

Implementation notes (FR-REP-009):
- Live and History use the same shot table, with the same column definitions, the same rendering and the same column choice. Further built-in columns: Time (session time of the shot, s) and Inner ten (X).
- The row action column (Replay, and Delete or Restore in Live) stays at the right edge of the table while the other columns scroll horizontally. The column picker is in its header.
- History lists the shots in time order and shows no Delete or Restore. The row of the shot in replay has a highlight.

### 5.4 Hub view
*Added 2026-12-20 (FR-HUB-004, FR-HUB-003, `multi-station-hub` task 3.1).* A station that runs with `--hub` shows the hub view in place of the station UI. The UI reads `mode` of `GET /api/v1/info` to select the view.

- The toolbar has the title and, in the view Lanes, the form "Station address" with "Add station" (`POST /api/v1/hub/stations`). An error of the hub shows below the form.
- The view reads `GET /api/v1/hub/stations` every 2 s. It shows one tile for each station, in lane order.
- Each tile has the lane number, the station name and the connection state: Not paired, Offline, Connecting, Connected or Connection lost.
- A tile without a token shows a PIN field and "Pair" (`POST /api/v1/hub/stations/{station_id}/pair`). The station shows the PIN in Settings → Station → Network → Add device.
- A paired tile opens the relay socket `GET /api/v1/hub/stations/{station_id}/ws` (`17` §4.9). It uses the same stream client as the station UI, so it gets the resume, the `gap` messages and the round-trip time.
- The tile shows the target face of the lane with the last 150 aim samples and the last shot. While the next shot of the lane is a sighter, the target has the triangle of §10.1 (FR-LIVE-010, *2026-12-27*). Below the target it shows the last score, the phase (the timer label, else the session status) and the round-trip time in ms.
- *Added 2026-12-29 (FR-HUB-015, `hub-open-lane`):* the name of an online station is a link. It opens the UI of the station in a new tab. For a station on the computer of the hub, the link has the host name of the hub, so it also works on a tablet. The station asks an unknown device to pair (`17` §2).
- *Added 2026-12-29 (FR-HUB-014, `hub-tile-shooter`):* the tile shows the shooter of the session above the target, or "No shooter". A long name is cut to one line; the tooltip has the complete name.
- *Added 2026-12-29 (FR-HUB-013, `hub-time-left`):* "Time left" shows the countdown of the phase, as the timer bar of the lane (§5.1): `mm:ss`, and tenths under 10 s. In a windowed phase it also shows the state of the window and its time. In a pause it also shows "Session paused"; the time then stops only when the discipline stops it. The values come from the timer view of the lane (`state` and `timer` messages, A2). Between two messages, the browser counts down. A phase without a time limit and a lane without a connection show a dash.
- *Added 2026-12-30 (FR-HUB-024, `hub-lane-devices`):* the tile of a connected lane tells that the camera or the microphone of the lane is lost or is not connected. The state comes each second in the `perf` message of the lane (`17` §3.8). A session with the simulator shows no such text.
- *Added 2026-12-30 (FR-HUB-025, `hub-many-lanes`):* with more than 12 lanes, the tiles are small: at least 168 px wide, without the round-trip time and without the text "Connected" (a screen reader still gets it). So 20 lanes fit a browser window of 1920×950 px. Above the range bar, "Lanes with a problem" lists each lane that lost its connection, its camera or its microphone. A click scrolls to the tile. A lane that was never connected since the start of the page is not in the list.
- *Added 2026-12-31 (FR-HUB-028, `hub-equal-lanes`):* each new station has the lane number 1. When two or more online stations have the same number, a warning above the lanes names them with their addresses and tells where to change the number. A row of a pasted start list with this number goes to no lane, because it could go to the wrong shooter.
- *Added 2026-12-30 (FR-HUB-027, `hub-readable`):* the tile shows the black area of the target in the size of "Fit black" (§5.1). Before, it showed the complete card, so the shots of a good shooter were one small point. When the last shot is outside of the black area, the tile shows more of the card. It does not follow the trace: many tiles that change their zoom all the time distract.
- When the relay closes with "station connection lost", the tile shows "Connection lost" and the wall-clock time of the last data. The tile connects again with the back-off of the stream client.
- The hub view sends no session command through the relay. *Added 2026-12-20 (FR-HUB-005, task 4.1):* the range bar sends the session commands with `POST /api/v1/hub/range/command` (`17` §4.9).
- The range bar is above the grid. It shows "{count} of {total} lanes selected", "Select all" and "Clear selection", and the selection "Preset of a new session" with the built-in presets of the hub (a custom preset of the hub is not on the stations). The first preset that starts manually is the default. After a failed read of the presets, the bar reads them again each 5 s (*2026-12-25*).
- *Added 2026-12-29 (FR-HUB-008):* the start list "Shooters of a new session" is in the range bar while a lane is selected. It has one name field for each selected lane, with the shooters of the hub as suggestions. The field shows the shooter of the last session of the lane. A typed name stays until the lane gets a new session. New session sends the names; a lane with an empty field gets a session without a shooter. The hub stores a new name as a shooter in its library, so the UI needs no separate step for it. *Added 2026-12-29 (FR-HUB-017, `hub-paste-names`):* a list that the user pastes into a name field fills the fields. Each row is one lane. When each row starts with a number, the number is the lane; else the rows go to the selected lanes in order, from the field of the paste. A tab or a semicolon separates the columns. The UI joins the columns to one name and ignores the other whole numbers, for example a bib number. It shows the names without a selected lane. The view Settings has the shooter profiles of the hub, to correct a name (FR-SES-013).
- *Added 2026-12-29 (FR-HUB-020, `hub-setup-fold`):* the preset, the start list and the button New session are in the part "Set up a new session" of the range bar. The part is open while at least one lane is selected and no selected lane has a running or paused session. In all other cases it is closed, so the tiles have the space during a relay. The user can open and close it. This choice stays until the condition changes.
- Each paired tile has a check box to select its lane. A station that leaves the list or loses its token leaves the selection.
- The buttons are New session, Start, Next phase, Pause, Resume and End. They are disabled while no lane is selected and while a command runs. New session sends the preset with `input_mode` `camera` and the preset name as the title.
- *Added 2026-12-29 (FR-HUB-021, `hub-silent-lane`):* a command locks the buttons for at most 1 s. After that, the bar tells that a lane did not answer yet, and the user can send the next command. The bar shows the result of the newest command only. A lane that still owes an answer does not get the next command, and its tile tells this.
- After a command, the range bar shows "{command}: applied on {applied} of {count} lanes, within {ms} ms." The time is `spread_us` of the answer. Each tile of a lane that did not apply the command shows "Refused:" and the message of its station, until the next command. *Added 2026-12-30 (FR-HUB-023, `hub-lane-answer`):* the tile shows "Not sent:" when the hub sent nothing to the lane, and "No answer:" when the lane did not answer or its answer is not valid. The hub does not know then if the lane did the command.
- *Added 2026-12-20 (FR-HUB-007, task 4.2):* the toolbar has the buttons Lanes, History and Settings. Settings has the switch "Advanced mode" (FR-UI-008, 2026-12-24) and shows the Network section of §7.4 for the hub: LAN access, mDNS (the hub browses for stations while both are on) and the pairing of tablets with the hub (Q-HUB-1). The changes apply after a restart, as on a station. History shows the History view of the station UI (§6) with the library of the hub, where the hub puts the finished sessions of its stations (`17` §4.9). The lanes stay connected while History shows.
- *Added 2026-12-20 (FR-HUB-006, task 4.2):* the results board is below the grid. It has one row for each paired lane: the lane, the shooter (`shooter_name` of the snapshot), the discipline (the name of `discipline_id` from `GET /api/v1/disciplines`, else the preset name), the shots, the total and the total of each series. *Changed 2026-12-27 (FR-SCO-010):* the scores follow the switch of the toolbar. The total shows the selected value first and the other value after it ("99.8 / 96" or "96 / 99.8"). The values are the totals of the first shot kind with shots in the order match, practice, sighter, calibration, as in the Live view. They come from the core summary in the `state` message of the lane (A2). The board reads the lane states of the tiles every 500 ms, so a new total shows within 1 s.
- *Added 2026-12-29 (FR-HUB-009):* the toolbar has the button Results between Lanes and History. The view shows the ranking of the paired lanes (`12` §7a) in large text, for a screen that all people on the range see. It has one table for each discipline, in the order of the lanes. A row has the place, the shooter, the lane, the series, the shots and the total. With integer scores, the total has the inner tens ("571-12x"). When a step of the tie rule decides the place, the row shows the step, for example "by inner tens". A lane without a shot has no place and is last. The scores and the ranking follow the switch Decimal | Integer. The core gives the places through WASM (A2).
- *Added 2026-12-30 (FR-HUB-027, `hub-readable`):* the ranking of the lanes leaves out a lane without a session. Before, such a lane made a table without a result, with the title "simulator" or "No discipline". A lane with a session that waits for Start is in the ranking. On a phone, the table scrolls to the side, and the column of the total stays on the screen.
- *Added 2026-12-29 (FR-HUB-011, `hub-day-results`):* the select "Sessions" of the view Results has "On the lanes now" (default) and "Of one day". For a day, the view ranks the sessions in the library of the hub that started on this local day, and for today also the active sessions of the lanes. The hub copies an ended session after some seconds; until then the row of the lane stays. A session of a lane belongs to the day on which the view saw it first, so the last sessions of the evening are not in the results of the next day. Each pair of discipline and session mode is one event with its own ranking, so a final is not in the ranking of a qualification. The table also has the start time. "Only the best result of each shooter" (off) hides the other results of a shooter in the event; sessions without a shooter all stay. The select "Event" shows when there is more than one event. The view reads today again every 5 s and changes to the new day at midnight. The browser keeps the source and the best-result choice (`oosst.v1.view.hub.results.*`).
- *Added 2026-12-30 (FR-HUB-026, `hub-simulator-results`):* a session with the simulator is in its own event with the word "simulator", for example "10 m Air Pistol · simulator". So a simulated result does not take a place from real shots. The results board, the ranking, the CSV file, the print and the results image all show this event.
- *Added 2026-12-29 (FR-HUB-012, `hub-results-export`):* the view Results has "Export" with "Results (CSV)" and "Results (CSV, decimal comma)" (`16` §7), and "Print". Both have the rows that the view shows: the selected day, event and best results, ranked by the selected scores. The print has black text, a title with the day, and no controls. The print dialog of the browser can also write a PDF file. The two controls show only when the list has a row.
- *Added 2026-12-29 (FR-HUB-018, `hub-results-image`):* the view Results has "Share image". The image has the look and the formats of the session image (§6.5): the name of the competition (optional), the event, the day and the ranked results with the selected scores. The first three places have larger rows. A list that is too long ends with the number of the other results. The dialog tells the user that the image has the names of the shooters. The hub sends the image nowhere (A14).
- *Added 2026-12-29 (FR-HUB-016, `hub-wall-display`):* the view Results has "Wall display". It shows only the title, the time of day and the ranking in the full screen of the browser. A list that is longer than the screen turns its page every 10 s. Each page starts with the first row that the page before did not show completely, and the table heading stays at the top. After the last row, it starts again. Escape, the end of the full screen and the close button close it. The display asks the browser to keep the screen on; a browser permits this only with HTTPS or on the computer of the hub.
- *Added 2026-12-29 (FR-HUB-019, `hub-touch`):* the hub has the touch rule of the station UI (§11): 44 px for each control on a touch screen. The check box of a lane has a label as its hit target. On a phone, the results table scrolls and not the page.
- *Added 2026-12-23 (FR-HUB-004, FR-HUB-006):* a tile and the board never show old data as current data.
  - The tile reads the target from the station of the lane (`17` §4.9), because a custom target is only in the library of that station (FR-SCO-008). Without the target, the tile shows "The target of this lane is not available." and tries again every 3 s. The mark of the last shot has the effective projectile diameter of the session (FR-SCO-006).
  - A `gap` breaks the trace line, and the tile shows the number of lost data parts since the start of the page. A lost tracking, a new session and a new target clear the trace. A deleted shot is not the last shot.
  - A lane that is not connected keeps its row on the board, with the wall-clock time of the last data below the name.
- *Added 2026-12-24 (FR-HUB-004, Q-PI-2):* from a difference of 5 minutes, the tile tells how much the clock of its lane is behind or ahead of the hub (`clock_difference_ms`, `17` §4.9). Above the tiles, a warning tells the same for the clock of the hub and the clock of the browser.

## 6. History view (replay and analysis)

**Session selection:**
- While a session is running, the view is **locked to the current session** by default. The rows update live.
- An explicit "Browse other sessions" switch unlocks it for coaches.
- When no session is running, the most recent session is opened, and any saved session can be chosen.
- *Implementation (2026-11-19, FR-REP-001):* the History view gets the running or paused session from the live snapshot. When the session list has that session, the library shows "Locked to the running session." and the switch "Browse other sessions" (off). While the view is locked, it shows the running session. A new running session locks the view again, with Browse off. When the user opened another session before, Browse stays on, so the view does not move. Browse on unlocks the view, and the user can open any session; the running session continues. Browse off opens the running session again. A click on another session in the list also turns Browse on. Without a running session, the switch is not shown. All roles can use the switch.
- *Scope filters (FR-REP-001, FR-HIST-001):* the library has a Scope group above the text filter. "Discipline" and "Session mode" list the disciplines and the session modes (presets) of the listed sessions, with "All disciplines" and "All modes". "From date" and "To date" limit the start day of the session; the range includes both days. The list shows only the sessions that match all filters and the text filter, and the group shows "<shown> of <total> sessions". The filters are the view setting `history.scope` (§1.1). The session list of `GET /api/v1/history/sessions` has `discipline_id`, `preset_id` and `preset_name` for the filters (`17` §4.4). A session without a discipline or a preset matches only an empty filter. *Refined 2026-12-25:* a session matches the text filter when each word of the text is in its title, target, input, status, notes, tags, lane, shooter, discipline or session mode. A selected filter value that no session has any more, for example after a delete, stays in its list, so the list never shows "All" while a filter applies.
- *Shooter filter and Progress (2026-11-20, FR-HIST-001…004):* the Scope group also has "Shooter" (the shooters of the listed sessions, "All shooters"). Under the session list, the Progress panel shows the progress chart (value: average score, total, mean radius or any metric; grouping: session, week, month), the personal bests per discipline and preset, and a 26-week training calendar with the dry and live share, for the sessions that pass the filters.
- *Edit details (2026-12-29, `session-details`, FR-SES-008, FR-SES-013):* the header of an ended or recovered session has the button **Edit details** for the owner and a coach. The dialog has the session name, the shooter, the notes, the tags and the conditions. It sends only the changed fields, so it does not undo a change of another client. The shooter list has the shooters that are not archived, and the shooter of the session. The session details under the header and the session list also show the shooter.
- *Sub-tabs Sessions and Progress (2026-12-16, `history-progress-tab`, FR-HIST-001…004):* History has the sub-tabs Sessions and Progress above the view next to the sidebar (`role="tablist"`; the arrow keys, Home and End move between them, as in the main tab bar). Sessions shows one session, as before. Progress shows the progress panel at the full width of the view. The sidebar has only the filters and the session list on both sub-tabs; each filter is in its own row at the sidebar width, so no select or date input clips its text. A click on a session of the list opens it on Sessions. The sub-tab is the view setting `history.tab` (§1.1), default `sessions`.
- *Sessions with the simulator (2026-12-30, `progress-simulator`, FR-HIST-006):* the progress chart, the personal bests and the training calendar leave out the sessions with the simulator. When the filters show such sessions, the panel has the check box "Include 3 sessions with the simulator", so the user sees that they do not count. The session list always shows them.
- *Lists of sessions (2026-12-30, `session-option-labels`, FR-HIST-007):* the lists "Compare with" and "Model" show the title and the local start time of each session, because sessions can have the same title.
  - The progress chart has a date axis. The labels use the date format of the browser; ticks of less than one day apart also show the time. With the grouping "Session", each point is at the start time of its session (`started_utc`); a week or a month is at the local midnight of its first day. The core gives the points in time order, so the line never goes back.
  - The legend under the chart shows the value name, and the date and the value of the point under the pointer. Without a point under the pointer, it shows the newest point; it never shows "--" while the chart has points. The line colour is the token `--chart-progress` (FR-UI-006).
  - The personal-bests table has the full width and scrolls inside its panel when it is wider; no cell clips its text. The date and the session of a best are on a second line in the cell. The training calendar has one column per week (27 columns for 26 weeks and today), and its caption is on one line.
- *Compare (2026-11-20, FR-HIST-005):* the session view has a Compare panel. The user selects a second saved session; the panel shows the docs/11 §4 session info values and the mean of each visible metric of both sessions with the difference (open − second), from the core. "Use as model" sets the second session as the model of the scope graphs.
- *Session page (2026-12-16, `ui-control-style`, FR-PAR-007, FR-UI-009):* the header of a saved session shows the title, the date, the duration and the discipline, and the conformity flag when the session does not conform. Under it, one row of controls has Shot group, the shot delay input of each fire kind of the session ("Shot delay of live shots (µs)", "Shot delay of dry shots (µs)", each with Apply delay; change `simple-shot-trigger`), Export and Delete session. Each label is beside its control, and the controls have one height and one top edge. The row wraps as a group on a narrow screen, so a second delay input fits later. The page shows the totals and the group values only in the session info panel of the Statistics section (§6.3). The info panel also has the best shot, the worst shot, the score SD and the pace (the average time per shot). The former summary grids under the header and the tile row under the info panel are removed, and the analysis options have no switches for them. The Live and Coach statistics panels keep their tiles; since 2027-01-01 (`stats-once`) the info panel below the tiles has only the values that the tiles do not have. Each table of the page has the full width of its panel and scrolls inside the panel when it is wider; no cell clips its text.
- *Metric presets (2026-12-16, `metric-presets`, FR-MET-011):* the "Metrics & graphs" panel (History session page and the Session graphs tab of the Live side panel) has "Reset to default" in its top row, after "Control window" and "Raw diagnostic metrics". "Reset to default" sets the control window, the visible metrics, the visible graphs and "Raw diagnostic metrics" to the core defaults (`AnalysisPreferences::default`). Above the metric check boxes, the select "Metric preset" has Default, Aiming, Shot release and Scoring (`11` §2.6). A preset sets the visible metrics only; the graphs and the control window do not change. When the selection is no preset, the select shows "Custom". The select shows a preset when the selection has the same keys in any order. The selection stays in `analysis.preferences` (§1.1). The visible metrics drive "Selected shot metrics", the metric averages and the compare panel; the shot table keeps its own columns (`live.columns`), and a preset does not change them.
- **Delete session** (FR-REP-008): the session header has a Delete session button. A dialog asks for confirmation; Cancel changes nothing. After the confirmation, the session leaves the list at once and its detail closes. A toast offers Undo for the undo window (`session.discard_undo_s`, default 10 s) and counts down. Undo puts the session back in the list with all shots and traces. After the window, the station deletes the session with its shots, streams and audit entries (`DELETE /api/v1/history/sessions/{id}`, `17` §4.4). The station refuses to delete the running or paused session, and the view shows the reason.

### 6.1 Shot replay
- The target canvas shows the **ghost** (the full episode trace, faded, α = 0.3) and the **progressive trace** up to the playhead, in the selected colour mode.
- **Transport:** play/pause, step ±1 sample, ±100 ms, jump to shot, loop window (default −3 s … +1.5 s around the shot, editable), speeds 0.1×, 0.25×, 0.5×, 1×, 2× and 4×. The live target and History use the same transport. The loop window is `live.replay_loop.before_ms` / `after_ms`. Auto-replay plays the whole trace at `live.auto_replay.speed_pct` and ignores the loop.
- **Overlay compare:** select up to 10 shots and overlay their traces aligned at the shot time (each offset to its own shot point, or absolute). This is useful for comparing hold patterns.
- *Implementation (2026-11-20, FR-REP-004, FR-PAR-004):* a segmented control above the History target selects Single trace, Compare or All traces. Compare overlays the shots ticked in the shot table (at most 10). All traces overlays every valid shot of a scope: the series of the selected shot, its phase, or the session. Each overlay trace covers −C (the History control time) to +`metrics.followthrough_ms` (schema default) around its shot. "At shot point" moves each trace so its shot point is at the target centre; "Absolute" keeps the recorded coordinates. Each trace has a colour of the colour-blind-safe palette, and a legend lists the shots. The mode, the position and the scope are the view settings `history.overlay_mode`, `history.overlay_position` and `history.overlay_scope`.
- **Non-shot episodes** ("aimed, not fired") have their own list and can be replayed the same way.
- *Implementation (2026-11-20, FR-REP-005, FR-MET-008):* the History Episodes panel lists the stored non-shot episodes with the start time, the duration, and the hold radius, hold ratio and sway frequency of the steadiest C ms (`11` §3.4, *2027-01-01*; before, of the last C ms). The list counts its rows from 1; it does not show the stored number, which starts at 0 and also counts the episodes with a shot. "Replay episode n" loads the episode on the target with the shot transport; the trace has no shot marker. A shot selection clears the episode, and an episode selection clears the shot. Episodes have no lanes. *Added 2026-12-24 (`replay-episode-face`):* after a target swap, the replay draws the face that the episode was aimed at.
- **Previous shot / Next shot** (History, FR-REP-002): two buttons next to the transport load the previous or next valid shot in time order. They skip deleted shots. Previous shot is disabled at the first valid shot, and Next shot at the last. With no shot selected, Next shot opens the first shot. The shot table selects the row. *(Refined 2026-11-16.)* The History shot table has its own scroll area. If the row is not fully visible in that area, only the area scrolls to show it. The page does not scroll. A playing replay keeps playing on the new shot; a paused replay stays paused.
- **Keys:** PageUp = previous shot, PageDown = next shot. They operate only in History and only when no text field has the focus. The help overlay lists them, and the user can change them.

### 6.2 Timeline lanes (synchronised with the playhead)
- Distance from centre (with ring reference lines and score labels; the shot moment marked).
- X(t) and Y(t).
- Speed.
- Audio envelope (with onset and decision markers).
- Sensor lanes (*added 2026-12-25*, FR-SEN-010, `18-extensibility-and-future-sensors.md` X6): one lane for each stored sensor stream and unit, below the audio lane. They have the time range of the aim lanes, and the time 0 is the shot. The core reads the chunks and applies the scale (`oosst_core::stream::series`). A range with more than 4000 samples shows the smallest and the largest value of each interval, so a short peak stays visible. A lane of a stream with the clock quality `coarse` has the text "time not exact". A session without a sensor has no sensor lane.

Interactions:
- Zoom and pan on the time axis.
- **Brush selection** of a time window. It shows metrics for that window (mean distance, % in 10, speed, length) and highlights the window on the target.
- *Implementation (2026-11-20, FR-EXT-004, FR-REP-003, FR-MET-010):* the History shot view draws the lanes with one generic lane component (`TimelineLanes`). The lanes share one time range: a zoom or a pan on one lane changes all lanes. Ctrl or Shift with the mouse wheel zooms around the pointer; a plain wheel scrolls the page. Buttons zoom in, zoom out, pan left, pan right and reset. The zoom buttons keep the shot at its place while it is in view (*changed 2027-01-01*). A click seeks the replay. A drag selects the brush window, and "Clear selection" removes it. A finger does the same: a tap seeks, a horizontal drag selects, and a vertical drag scrolls the page. The component uses pointer events for a finger, because uPlot knows only the mouse (`lane-touch`). The replay playhead is a line on each lane. The distance lane has the 10-ring and 9-ring reference lines of the live distance graph. The audio lane shows the envelope in dBFS with a marker per sound decision. The window metrics come from the core (`metrics::window_metrics`) with the `metrics.speed_smoothing_ms` of the session (`metric_settings`, since 2026-12-23; before that, with the schema default).

### 6.3 Analysis tabs
Analysis views (`11` §5):
1. **Info**: the session info panel (FR-PAR-007).
2. **Trace**: single trace or **All traces** (FR-PAR-004).
3. **Distance**.
4. **Coordination**.
5. **Shift**.
6. **Speed**.
7. **Intervals**.
8. **Probability**.
9. **Correlation**.

*Decision (2026-12-01, project owner):* History shows these views as separate panels, not as one tab bar. v1 has no Alt+1…Alt+9 keys for them.

Trend and Score-by-aiming-time charts are also available. Every graph supports **Compare with model** (FR-PAR-006).

- **Composite** with scope (series n, all match shots, sighters, custom selection, date range across sessions) and overlays as in §5.2. "Centre on MPI" is a display-only toggle (classic "coincide grouping with the centre"). *Implementation (2026-11-27):* the composite panel has the check box "Centre on MPI" (view setting `composite.center_mpi`). The shots and the group overlays are drawn moved by −MPI; the scores and the statistics keep their values.
- *Implementation (2026-11-20, FR-PAR-007, FR-MET-005, FR-MET-007):* the History statistics panel has a scope select: the session, one series, one phase, or the shots ticked for the compare. Every value uses only the valid shots of the scope. The panel shows each docs/11 §4 value; the series and phase tables show the ring counts and the mean of each visible metric; the trend chart has a metric select.
- **Statistics tables:**
  - Per series and session: total, average, X count, count per ring.
  - Metric means and SDs.
  - Group metrics: MPI, extreme spread, mean radius, R50, SD x/y.
- **Charts:**
  - Score vs shot number, with a moving average and series boundaries.
  - Metric vs shot number.
  - Histograms (score, T, S1…).
  - **Correlation scatter** of any metric vs any metric (default: X = T, Y = score), with a regression line, Pearson r, p-value and n.
  - Time-between-shots vs score.
  - Score by aiming-time buckets.
- *Implementation (2026-11-20, FR-PAR-006, FR-PAR-014):* the scope graphs panel has a Model select with the other saved sessions; the model's scope curves (all its valid shots) are a dashed second series on Distance, Coordination, Shift and Speed. The History session header has a shot delay control for each fire kind of the session for the owner role (FR-PAR-014).
- *Implementation (2026-11-20, FR-PAR-005):* the History scope graphs panel has the tabs Distance, Coordination, Shift, Speed, Intervals and Probability for the shots of the statistics scope. The curves are scope means from the core (`11` §5). Coordination shades the last 0.2 s and shows the `coord_slope` mean and SD. Intervals shows score bars at the shot times with the 10s highlighted. Probability shows the expected total and the share of each score. *Added 2026-12-25:* the curves use at most 200 shots, the limit of one traces request (`17`). With more shots, the panel shows how many shots the curves use.
- *Implementation (2026-11-20, FR-REP-006):* the History Charts panel uses the shots of the statistics scope. It has a histogram (score or any metric), a correlation scatter of any two metrics (default aiming time against score) with the core regression line, r, p and n, the mean score per aiming-time bucket, and the time between shots against the score. Below `analysis.min_n_correlation` shots the scatter has no line and says how many shots are needed.
- **Export:** CSV (shots, trace), PNG/SVG (target, charts), PDF report (§8), `.oosst`.
- *Implementation (2026-11-20, FR-REP-007, FR-DATA-004):* the History session header has an Export menu: Shots (CSV), Trace (CSV), Summary (JSON), Target (PNG), Target (SVG) and Session file (.oosst). The core writes the CSV and JSON files (`16` §7). Trace (CSV) has the selected shot, or every valid shot when no shot is selected, from −C to +`metrics.followthrough_ms`. Target (PNG) is the History target canvas as shown; Target (SVG) is the target face in true nominal mm with the valid shots. The file name is `<session title>-<format>.<ext>`. The menu also has Report (PDF) (§8). PNG/SVG of the charts is not built. *(2026-11-21, FR-DATA-005)* The History heading has "Import session file" for the owner; a conflict shows the stored and the file session and asks Replace, Copy or Cancel. *(2026-11-28, `import-as-copy`)* Copy imports the file as a new session, shows "The session file is imported as a new session." and selects the new session.

### 6.4 Recalibration of a stored session
- An ended or recovered session has a **Recalibrate** button next to **Adjust shot** (FR-CAL-014, FR-DATA-007, `10` §6.7).
- The panel has a scope: from the selected shot (or the last valid shot) to the end, from the series of that shot to the end, or the whole session.
- The user restores an earlier version of the session's calibration profile, or changes the orientation, the roll or the locked scale. An empty field does not change the value.
- The settings schema gives the ranges and the options. The station recomputes the shots and traces in the scope from the raw detections (`POST /api/v1/sessions/{id}/recalibrate`).
- After the change, the view loads the session again and shows the number of moved shots and the new decimal total.
- A session without raw detections (for example a version-1 session) shows that only a zero correction is possible (**Adjust shot**). The apply button is disabled. The view shows the error message of the station for a 400 or 409 response.

### 6.5 Share image
The History session header has the button **Share image** next to the session title (FR-REP-010). A session without a shot in its statistics does not have the button. A session with only sighters shows its sighters. The dialog shows a preview of the image and these choices:
- **Scores:** decimal, integer, or both, for example "98.7 / 94". The first value is the score display of the browser (§1.3). With integer scores, the facts and their order are the ones of integer scoring.
- **Headline:** the strongest fact, or a fact that the user selects.
- **Facts below the target:** a list of all facts of the session with their values. At first the automatic selection of the core is on; the number of shots is always in it. The user can switch on up to 8 facts. **Automatic selection** goes back to the selection of the core.
- **Comparison:** none at first, or one world record or competition of the discipline (FR-REP-011, `11` §6.2). The entry "Automatic: the strongest comparison" selects a result for each session again. A session with fewer than 10 shots, or with a discipline without a result, has no comparison.
- **Import results**, **Remove imported results** (roles owner and coach): one file with own results (FR-REP-012). A link opens the newest file of the project on its website. OOSST does not download it.
- **Format:** post (1080 × 1350 px) or story (1080 × 1920 px).
- **Picture:** the best shot with its trace from 4 s before the shot to 0.3 s after it, or all shots. After a target swap, the picture shows the face of the best shot.
- **Show the shooter name:** off at first. **Show the session name:** off at first. **Show the date:** on at first.

The browser keeps the choices for the next image (`history.share_options`, §1.1), but not **Show the shooter name**: the name is private until the user shows it, each time. A selected fact that a session does not have is not in its image.

From top to bottom, the image has:
1. The mark of OOSST, the discipline, the fire mode and the date. A simulator session has the word "Simulator".
2. The headline (`11` §6.1).
3. The target with the picture, and the session name when it is on. The last 1.5 s of the trace before the shot, or all shots, fit into the shorter side of the picture.
4. The comparison, when it is on: the place or the percent, the name of the result, the scores, and a scale. A name that is too wide for one line has two lines. For a competition the scale has a line for each score, a dot for the session, and the lowest, the average and the best score below it. A label without space for it is left out. For a record it is a bar.
5. The facts, at most four in a row.
6. A short description of OOSST and the address of the project.

The image has one dark look, also with the light theme. The browser draws it on a canvas (`web/src/share/shareImage.ts`). **Save image** downloads `<session title>-share.png`. **Share…** gives the file to an app of the device (Web Share API). A browser shows this button only for a page of this computer or a page with HTTPS. OOSST sends the image nowhere (NFR-SEC-002).

## 7. Settings view

*Implementation (2026-12-11, FR-SET-013, change `settings-layout`):* the Settings view shows its sections in seven groups, one group at a time. A vertical tab list at the left selects the group (`web/src/SettingsNav.tsx`, model `web/src/settingsGroups.ts`). The order is the setup order:

| Group | Sections |
|---|---|
| Camera | Camera device (owner), Camera preview, Camera controls, Capture mode (owner), Devices |
| Detection | Camera preview, Detection methods, Tracking and detection |
| Calibration | Camera preview, Calibration (§7.4, §7.5) |
| Sound | Microphone (§7.2) |
| Scoring and display | Score display (§1.3), Scoring and metrics, Trace behavior (§7.4) |
| Library | Shooters, Equipment, Targets, Presets |
| Station | Station settings, Network (owner), Data (owner), Settings file |

- The page heading shows the group name and one help sentence. "Rescan devices" is in the heading of the Camera group.
- The tab list is a WAI-ARIA `tablist` with `aria-orientation="vertical"`. Only the selected tab is in the Tab order. The arrow keys move to the next or the previous group and wrap; Home and End go to the first and the last group. The panel is one `tabpanel`.
- The URL hash `#settings/<group>` shows the group. A link with the hash opens the Settings view at the group; a `hashchange` selects the group while the view shows. The address of the next view replaces the hash (§2, FR-UI-011), as for `#tools/<id>` (§9). The view setting `settings.group` (§1.1) keeps the last group.
- "Open settings" of the readiness checklist (§3) opens the group that fixes the item: camera → Camera, microphone → Sound, calibration → Calibration, disk → Station, sensors → Camera. The camera and calibration banners open Camera and Calibration. A role without the Settings view (`viewer`, `17` §2) gets no "Open settings".
- Only the selected group is mounted, except the camera preview band. The band is one element for Camera, Detection and Calibration, so the preview stream continues when the user changes between these groups. In the other groups the band is hidden and the stream stops. *Refined 2026-12-16 (`ui-settings-consistency`):* in the Camera group the band shows the preview, the preview limits and the pipeline counters only. The threshold, Find target, the detection result, the scale lock and the zero show in the Detection and Calibration groups.
- In the Detection group, the detector parameters (D2 and D3, "D1 · threshold blob", "Tracking filter and camera format") are in a `<details>` part "Advanced parameters". It is closed at each mount (`21` Q-UX-3).
- A generic settings form puts its fields in columns of at least 220 px.
- Below 860 px width, the tab list is a row above the panel.
- The Help link of the view opens the user guide page `use/settings`.
- *Refined 2026-12-16 (`ui-simple-advanced`, FR-UI-008):* the view has a simple and an advanced mode (`web/src/uiMode.tsx`). The switch "Advanced mode" is in the page heading of each group and of Diagnostics. The view setting `ui_mode` (§1.1) keeps the mode of this browser.
  - The core schema marks each setting `basic` or `advanced` (`x-oosst-level`). The UI has no list of its own.
  - The simple mode hides each field of an advanced setting. A section or a form without a basic setting does not show.
  - *Refined 2026-12-22 (`robust-detection`):* a group without visible content has no tab. In the simple mode this is Detection. *Changed 2026-12-27 (`score-display`):* Scoring and display has a tab, because the score display (§1.3) is a basic setting (`visibleGroups` in `web/src/settingsGroups.ts`, from the levels of the schema). The Calibration group has the same target tools as Detection, so a link to Detection shows Calibration, and the detection warnings show there. Each group counts the changed settings of the groups without a tab (A10).
  - The simple mode also hides the driver details of the camera controls (type, id, range), the debug view, the detection methods and their statistics, the threshold of the preview band, the gate switches and the shot delays of Sound, and the simulator controls.
  - Diagnostics in the simple mode shows the cards Station, Camera, Audio, History, Settings and About. It hides the technical cards Session, Live stream and Browser while their health is OK; a card with a warning or an error shows.
  - A hidden setting still applies. The heading of the group shows "Advanced settings changed: N" when N hidden settings of the group are not the default, with a button that turns on the advanced mode. N = 0 shows nothing.
  - The camera controls show in both modes: the camera store of the equipment profile holds them, not the schema key `camera.controls`.
  - The simple mode also applies to the target toolbars and the "Display options" panel (§5.1) and to the Tools view (§9).

### 7.1 Devices → Camera
- Device list with name, USB id and status. The saved camera stays selected while it is not connected; the list shows it as "not connected". Without a saved camera, the page selects the first camera that is ready. A **Mode** picker (format, resolution, fps) shows the estimated bandwidth and warns if USB 2.0 is insufficient.
- **Controls panel, generated dynamically** from the device's control enumeration (a user requirement; it worked well before):

| Control type | Widget |
|---|---|
| int | Slider + numeric input + **min / max / default / current** labels + reset-to-default; unit shown when known (for example exposure in µs, with the native value in a tooltip) |
| bool | Toggle |
| menu / int-menu | Select |
| button | Action button |
| read-only / inactive | Disabled, with the reason shown (for example "inactive while auto-exposure is on") |

  - Changes apply live, with a per-control debounce (independent timers), then a read-back. A typed value applies at Enter or when the field loses the focus. A mismatch shows an amber icon.
  - A camera can answer after some seconds. The controls and the modes of a former camera go at once when the user selects another one, and late answers of that camera are ignored. The answer of an older change does not move a newer value. A change that waits for its debounce goes to its camera when the user leaves the page (change `late-answers`).
  - Buttons: "Re-read from device", "Save to equipment profile", "Restore profile values".
- Live preview with debug overlays and live stats: actual fps, exposure, mean brightness, contrast, sharpness index.
- *Added 2026-12-24 (FR-CAL-003, change `focus-indicator`):* while the preview is open, a **focus bar** is below it (`10` §6.2). The bar has a mark at the limit of a sharp edge and a mark at the best value. "Reset best" starts the best value again, for example after a change of the distance. A text tells the user to turn the focus ring, or that the station does not find the black disc. The simple mode also has the bar. The image-quality step of the wizard has the same bar. The page reads the value 5 times per second.
- *Added 2026-12-24 (FR-SET-013, change `preview-stays-visible`):* the preview stays in view while the user changes a setting of the groups Camera, Detection and Calibration.
  - From a window width of 1180 px, the preview is in a column at the right, and it does not scroll with the settings.
  - On a narrower screen, a running preview stays at the top with at most 30 % of the window height. A control that gets the keyboard focus scrolls to a place below it.
  - The preview has the image, Start preview or Stop preview, and the focus bar. The threshold, Find target, the scale lock, the zero, the preview limits and the counters are with the settings.
  - A change of the capture mode does not stop the preview.
- *Added 2026-12-24 (FR-SET-013, change `preview-window`):* a running preview has two more buttons.
  - "Full screen" shows the image and the focus bar on the full screen. A browser that cannot do this, for example on a phone, does not show the button.
  - "Open in its own window" opens `/preview` (`17` §1), for example on a second screen. The settings stay open in the first window. When the browser blocks the window, the link opens a tab.
  - `/preview` without a query shows the selected camera of the station, so a paired phone next to the gun can show the image and the focus bar.
  - These large previews use the camera width, at most 1920 px. When the user sets "Maximum preview width in px (this browser)" to a value that is not the default, this value applies.

### 7.2 Devices → Microphone
- Device picker, with the name of the microphone that the system uses as its default input (FR-CAP-014); live level meter with noise floor and threshold lines; 5 s scrolling envelope.
  *Implementation (2026-11-19, FR-SHOT-013):* the 5 s envelope plot is below the level meter. It has the noise floor, threshold, trigger and peak-hold lines and a marker at each candidate onset (`09` §9).
- Thresholds and the gates G1–G7 (`09-shot-detection-and-av-sync.md` §5).
- **Teach your shots** (`09` §5.1).

*Changed 2026-12-17 (change `simple-shot-trigger`, FR-SET-003, FR-SHOT-004, FR-SHOT-005):* the page has no fire mode select. The default trigger is a simple threshold setup: device, level meter, threshold and refractory time. Then the user teaches a live shot and a dry shot.
- **Simple mode** (FR-UI-008): device, meter, threshold, refractory time, the audio preset, the select "Shots before teaching count as" (Live, the default, or Dry; `shot.untaught_fire_kind`), and "Teach your shots" with "Teach live shot" and "Teach dry shot" and the state of each fingerprint ("Taught (7 shots)" or "Not taught"). No A/V offset, gate switch or shot delay.
- **Teach run:** a teach button needs a running capture, and only one run can be active. During a run its row shows the count, for example "Live shot: 2 of 5 shots", with **Save** (on after 5 shots) and **Cancel**. A taught row has **Forget**. Only an owner has these buttons (`owner-controls`, 2026-12-24). Another role sees the state of each fingerprint and the text "Only an owner device can teach a shot."
- **Advanced mode:** also the A/V offset, the detection values, the group "Shot gates" with the seven gate switches with plain names, and "Shot delay of live shots (µs)" and "Shot delay of dry shots (µs)". The gate names are "Only during a running session", "Sound is loud and sharp", "Wait the refractory time after a shot", "Gun aims at the target", "Not much quieter than my shots", "Sounds like a taught shot" and "Target moves after the shot (recoil)". No switch label is a code such as "G4". The threshold labels use the gate words and no code: "Max rise time (ms)", "Aiming time before the shot (ms)", "Margin below my shots (dB)", "Minimum similarity to a taught shot", "Recoil window (ms)" and "Recoil speed (mm/s)". The select "Shots before teaching count as" shows Live first. A gate that the audio preset forces on is disabled, with the reason. The switch "Sounds like a taught shot" tells the user to teach both fire kinds first.
- Event log with **what-if** re-evaluation.
- A/V offset with the tap-test wizard launcher.

### 7.3 Detection
- Fusion and method selection, shown as cards: D1 Threshold, D2 Edge fit, D3 Hough. Each card has a short description, its parameters and a live per-method result (centre, radius, confidence, time in ms).
- The parameters of `08-vision-pipeline.md` §11, grouped as Basic or Advanced.
- Live preview with debug modes. Radius stability graph (last 10 s). Rejection counters by reason.
  *Implementation status (2026-12-22, change `method-live-result`, FR-DET-014):* the Detection cost table shows the live result of each method: centre, radius, confidence and time per run. The page reads it one time per second. A result that is not from the last detector call shows its age in calls, for example D3 in a cascade where D1 finds the disc. A method that ran without a disc shows "No disc". *Added 2026-12-22 (`radius-stability-graph`):* below the table, the graph "Disc radius" shows the smallest and largest radius of each 20 ms of the last 10 s, the median and the band of a stable radius. Its caption names the median, the spread (IQR / median) and the limit of 2 % (`10` §6.3). A spread above the limit gives a hint about the lighting and the focus. The page reads the graph 4 times per second, only while it is on the screen. *Added 2026-12-24 (`quiet-confidence-warning`):* more than 30 % of frames with a low confidence give a warning. Frames with only a faint disc (`08` §6.1) do not count for it. When more than half of the frames have no disc or a faint disc, the page shows the note "No target in view" and no warning.

*Added 2026-12-19 (change `detection-relative-units`, FR-DET-001, FR-DET-002, FR-DET-008):* a field in % of the image width (schema `x-oosst-unit: "pct_width"`: jump tolerance, minimum and maximum radius, inlier tolerance) shows the unit "% of image width" next to the control. Under the control, a line shows the px value of the active camera mode, for example "6.4 px in the active camera mode (1280 px wide)". The line follows the input text. Without an active camera mode, the field shows only the unit. The label has no unit. The px value comes from the core (`pct_of_width` through WASM, A2).

*Added 2026-12-28 (change `search-radius-limits`, FR-DET-017):* with an active camera mode, the button "Use px" or "Use %" next to the unit changes the unit of these fields in this browser (`oosst.v1.view.settings.length_unit`). In px, the hint shows the default and the range in px, and a line shows the stored %. The station always stores the % of the image width.

### 7.4 Other sections

*Implementation (2026-11-20, FR-SET-012):* each field of the generic settings form shows its source under the hint: "Source: default", "Source: app settings" or "Source: equipment profile <name>" (`17` §4.2 `sources`).

*Refined 2026-12-16 (FR-SET-001, change `ui-settings-consistency`):* all settings pages use one field component (`web/src/SettingsField.tsx`): the generic forms, the D2 and D3 parameters, the tracking tolerances, the shot detection values, the preview limits, the trace behaviour and the orientation. Each field has the label, the control, an optional description, the hint and the problems of the input. The hint has one format: "Default 7. Range 0 to 50.", or "Default Target card." for an enum. An enum value, a boolean and a choice show their translated label, never the raw value. The source line shows only for a value that does not come from the default ("Source: app settings" or "Source: equipment profile <name>"). The gate switches and the shot delays per fire kind are fields too (change `simple-shot-trigger`). The camera driver controls (§7.1), the detection method cards and the microphone capture row are not settings fields and keep their own widgets.

| Section | Content |
|---|---|
| Calibration | Profile list, current values and version history (diff view), the wizard, manual edit, scope rules. *Implementation status (2026-11-10):* the section edits the orientation (rotate 0/90/180/270 clockwise, mirror horizontally, mirror vertically) and the roll in degrees for the current equipment profile and the target of the camera page. The roll range comes from the settings schema. Each apply creates a version. The camera preview and its debug overlay show the oriented, roll-corrected frame. *Added 2026-11-24 (FR-SET-005):* a profile selector lists every calibration profile (equipment · target) and selects the profile of the current target; the section shows its current values (scale, zero, roll, A/V offset) and its versions, newest first. Each version has one line with its time, reason, rotation, roll and zero, and opens a table of the fields that changed against its parent version. The scope rules are the `calibration.default_scope` setting of the Sessions form. |
| Scoring and metrics | Control time, aiming-zone rule, metric parameters *Implementation status (2026-11-20, FR-SET-006):* the "Scoring and metrics" band has the generic forms Metrics (`metrics.control_time_ms`, `followthrough_ms`, `aiming_zone`, `da_mode`, `ten_a_center`, `s2_window_ms`, `speed_smoothing_ms`) and Analysis (`analysis.*`). A metric change applies to the next session. A stored session keeps its `metrics.*` values, also in a recompute (FR-MET-002). History reads the `analysis.*` values of the station and follows an apply without a reload. The decimal or integer display is in the section Score display (§1.3). *Added 2026-11-27:* the Metrics form has `metrics.release_quality_weights`. The generic form shows an object setting of numbers (`x-leaf`) as one number input per property, with the schema default in the label; the patch sets the whole object. |
| Trace and display | Colour-mode thresholds, palette (default or CVD-safe), line width, shot marker (true calibre or fixed px), default zooms, smoothing, spike delay, theme (dark/light), language, shortcut editor *Implementation status (2026-11-20, FR-SET-006):* the target display options have "Shot marker" (true calibre, or a fixed radius of 8 px, `21` A-DISP-2) and "Trace heading (ms)": with a value above 0 the live trace draws its newest part with a double line width. Both are per-client view settings in `oosst.v1.view.target.display`. The theme is the Theme select of the top bar (FR-UI-006, §12). |
| Profiles | Shooters, equipment profiles. *Added 2026-12-22 (FR-PRO-001, FR-PRO-002, `profile-delete`):* each row has Delete, with a confirmation in the row. The station refuses a profile that is in use, and the section shows the reason. The current equipment profile has a disabled Delete button. *Added 2026-12-31 (`names-in-order`):* the browser sorts each list of names with the rules of its language, because the station compares only ASCII letters. |
| Targets | Built-in list (read-only), **custom target editor** (rings, black area, inner ten, calibre, card size, preview, validation), import/export JSON *Implementation status (2026-11-21, FR-SET-007, FR-SCO-008):* the section shows each target of `GET /api/v1/targets` with a rendered preview of the target face, the ring count, the black diameter and the card size. It lists the built-in targets (READ-ONLY, Copy and Export) and the custom targets (version, Copy, Export, Edit and Delete with a confirmation), and has "Import target file". Copy and Edit open the target editor: a Form tab (name, card size, black diameter, inner ten diameter, projectile diameter, gauging, the ring list with add and remove) and a JSON tab edit one document. The core validator (WASM `validate_target_json`) checks each change; a refusal disables Save and shows the core text. A live preview draws the last valid document. Save sends `POST /api/v1/targets` (copy) or `PATCH /api/v1/targets/{id}` (edit); a station refusal stays in the editor. The black-disc detection reference follows the black diameter. *Refined 2026-12-25 (FR-SCO-008):* a number field accepts a decimal point or a decimal comma, because the decimal keypad of a phone has only the separator of its region. A target with the inner-ten rule `decimal_threshold` keeps its definition without an inner ten diameter. |
| Presets | Session mode presets editor. *Implementation status (2026-11-17, FR-SET-007, FR-MOD-005):* the section lists the presets of `GET /api/v1/presets` with their source (built-in, custom or imported), the number of phases and the start mode. Each row has Copy and Export. Copy asks for a name (default "<name> (copy)") and stores the document with that name as a new custom preset. Export downloads `<id>.json`. Custom and imported rows have Delete, with a confirmation. Built-in rows have no Delete. Import preset file sends the file to `POST /api/v1/presets/import`. The section shows the station message and each text of `details.problems` for a refused write (400 `invalid_args`, 409 `conflict`). The New session dialog reads the preset list again each time it opens, so it lists a new custom preset. Custom and imported rows also have Edit. *Implementation status (2026-11-17, FR-MOD-005):* Edit opens the preset editor (`web/src/PresetEditor.tsx`). The editor has three tabs. Form has a control for each field of `12` §3: the preset fields, each phase, its windows, the final stages and the signals. Add and Remove change the lists of phases, stages and signals. A duration field takes a number of seconds, or `min-max` for `{"random": [min, max]}`. JSON shows the document as text, and a change to the text changes the document. Timeline shows the total, the start and limit of each step, and the time of each signal, with `min–max` for random durations. The core validator in WASM (`validate_preset_json`) checks the document after each change. Each problem shows its core text at the field of its `path`. A problem of a signal or a final stage has no item index, so it shows at the signal list or the stage list of the phase. A problem without a path shows at the top of the editor. The timeline comes from `preset_timeline_json` (`12` §6). Save sends the edited document as a JSON merge patch (`PATCH /api/v1/presets/{id}`), with null for each removed top-level field. The station validates it again. A refusal shows the station message and each text of `details.problems`. Built-in rows have no Edit: the user copies a built-in preset, then edits the copy. |
| Network | LAN access toggle, URLs and QR code, pairing (PIN), connected clients and their roles, revoke. *Implementation (2026-11-15, FR-SET-008):* only the `owner` sees this section. The LAN access and mDNS toggles change `network.lan_enabled` and `network.mdns`. When `restart_required` of `GET /api/v1/network` is true, the section shows that the change applies after a restart. The section lists the URLs of `GET /api/v1/network` and shows a QR code of the first URL. *Refined 2026-11-19 (FR-SET-008, ADR-016):* the section shows the QR code of `qr_url`. Under the URLs, the selection "QR code address" sets `network.qr_host`. Its first option is "Automatic" with the first URL. Each other option is a URL of `addresses`, with the interface name. When `qr_host_available` is false, the section shows a note with the stored host and the URL that the QR code uses. While LAN access is off, it says that only this computer can open the station. *Added 2026-12-11 (FR-NET-001, `windows-native-texts`):* when `firewall` of `GET /api/v1/network` is not null and the LAN access toggle is on, the section shows a note: Windows Defender Firewall must allow `oosst-station.exe` on private networks, else tablets cannot connect and mDNS does not work. The note shows the program path, the two administrator commands of `firewall.commands` in a selectable block, the advice to set a Public network to Private, and a Help link to the Windows install page of the user guide. "Add device" has a role choice (`viewer` or `coach`, default `viewer`). It shows the PIN, the QR code of `qr_payload` and the remaining time of `ttl_s`. "Cancel pairing" ends the pairing at the station (FR-NET-014). The pairing panel closes when the `pairing.paired` event comes, or when the time ends. The paired devices table shows the name, the role, the last-seen time, the connection state and the latency p50 / p95. The latency comes from the last `client.perf` of each open socket (`stream.hub.clients[].perf` of `GET /api/v1/diagnostics`). Each row has Revoke. The section has no HTTPS control, because FR-NET-007 is not implemented (A11). A remote browser opens `/pair` (`17` §4.8). It enters the PIN, or it opens the QR URL; the page reads the one-time token from the fragment `#t=` and removes the fragment from the address bar. The page sends `client_id` and the device name, never a role. It keeps the client token in localStorage (`oosst.v1.client_token`) and the device name in `oosst.v1.client_name` (`17` §2). The REST client sends the token as `Authorization: Bearer`, and the stream client sends it in `hello.data.token`. When the station closes the socket with `error` `revoked`, the client deletes the stored token. |
| Data | Location, size, free space, backups (now/restore/delete), export/import (settings, sessions), delete data. *Implementation status (2026-11-20, FR-SET-011):* the Settings page has a "Settings file" section. Export settings downloads `oosst-settings.json`; "Include equipment profiles" adds the profiles. Import settings reads a file, refuses a text that is not JSON, and sends a dry run. A refused file shows each problem of the station. A valid file shows the changed settings keys and the presets and profiles to add or already stored; Import applies it, Cancel applies nothing. *Added 2026-12-25:* after the import, the open settings sections and the views of this browser read the settings again. *Implementation status (2026-11-21, FR-SET-009):* for the owner, the Data band shows the library path, size and session count, the backups (time, kind, size) with Restore and a confirmation, Backup now, and Delete all sessions with the typed word `DELETE`. It points to the Settings file section and to the History session files. |
| About and diagnostics | Versions, licences, log level, diagnostics bundle, latency test. *Implementation (checked 2026-12-03):* the About section and the diagnostics bundle are in the Diagnostics view. *Added 2026-12-29 (FR-DATA-011):* the Diagnostics view also has "Camera images": the owner records the images of the camera for a problem report and downloads one file (`17` §2). The log level is a field of "Lane and coaching" (below). The latency test is in Tools (§9). |

*Implementation (2026-11-19, FR-SET-001):* generic settings forms show the keys that have no dedicated control. Each form takes its fields, ranges and defaults from the settings schema. The core validator in WASM (`validate_setting_json`) checks each input, and the form shows the core text of a problem. Apply sends the changed values to `PATCH /api/v1/settings/app`, and Reset sends `null` for each key of the form. The forms then show the values that the station holds. *Refined 2026-12-16 (change `ui-settings-consistency`, owner decision):* the settings pages have no Apply button. A valid value applies when its field loses the focus or on Enter; a select or a checkbox applies at once. An invalid value shows its problem and is not sent. Each group keeps one "Reset to defaults". This is also true for the D2 and D3 parameters, the tracking tolerances, the trace behaviour, the orientation (each change creates a calibration version), the zero and the capture mode. Buttons that start an action stay, for example Find target, Lock scale, Start preview and Start capture. *Refined 2026-12-24 (change `settings-keep-typing`):* the answer to a patch does not replace a text that the user typed after the patch, and a quick change back to the former value is also sent.
- Detection: "Target search" (`detector.noise_filter`, `d1.radius_limits`, `d1.r_min_pct`, `d1.r_max_pct`), always open. With "My limits", the camera preview of this page shows the smallest and the largest disc as two dashed circles in its centre, and a note shows when the calibrated radius is outside the limits; in "Advanced parameters": "D1 · threshold blob" (`d1.*` except the radius limits, the threshold and its mode, which are on the camera preview) and "Tracking filter and camera format" (`kf.q`, `tracking.acquire_downscale`, `trace.interp_max_ms`, `camera.y16_bits`, `camera.reapply_on_open`, `camera.buffer_count`).
- Calibration: "Hole detection in live fire" (`calibration.hole_detection.*`, FR-CAL-013), off by default.
- Camera → Devices: one card for each input (`18` §7). *Added 2026-12-25 (FR-SEN-002, FR-SEN-006, change `sensor-streams`):*
  - Each external sensor has its own card: connection, battery, signal, rate and lost samples of each stream, and clock quality. The owner has the button "Select" or "Forget".
  - Below the cards come the settings `sensors.*` and the switch for the live values (`live.sensor_values`, §1.1). A station that has no way to connect a sensor shows none of them (A11).
  - The list reads the station again when `sensors.enabled` changes.
- Trace: "Trace recording" (`trace.post_shot_ms`, `trace.trace_gap_ms`, `trace.trace_min_duration_ms`, `trace.store_nonshot`, `trace.rapid_fire_shot_s`, `trace.recoil_correction`) and the spike delay of this browser (`live.spike_delay`, §1.1).
- Station: "Session defaults" (`session.*`, `calibration.default_scope`, `calibration.mpi_shots`), "Lane and coaching" (`station.lane_name`, `station.lane_number`, `station.log_level`, `station.port`, `station.open_browser`, `network.pairing_ttl_s`, `network.aim_replay_buffer_s`, `network.owner_claim_minutes`, `network.client_queue_max_mb`, `preview.jpeg_quality`, `coach.quick_tags`), "Data storage" (`storage.*`, `station.data_dir`, `station.portable`) and "Status bar warnings" (`ui.footer.*`). The default preset is a choice of the presets of `GET /api/v1/presets`. The field lists are in `web/src/settingFields.ts`. *2026-12-25 (`settings-refresh`):* the status poll reads the settings each 10 s. A setting that another browser changed then applies to the live view and to the History charts without a reload. An open settings form keeps its values.

The keys without a control are in the exemption list of `19` §6, each with its reason.

### 7.5 Calibration wizard and setup assistant
This is a step-by-step flow, opened from Settings → Calibration or the readiness checklist. Every step shows the live preview, pass/fail indicators and a short instruction. Every step can be run alone or skipped. Results become a new **calibration version**, with a diff against the previous version (`10-coordinates-and-calibration.md` §6, §8).

*Changed 2026-12-28 (change `settings-target`, FR-SET-014):* the calibration settings start with the target of the current or last session. When the station has no session, the last session of this browser gives the target (`live.last_session`, §1.1). "Calibrate" in the New session dialog opens the target of the dialog. The readiness check of §3 uses the same target. A target that the user selects here stays until the next session.

*Changed 2026-12-29 (change `calibration-page-order`):* the group Calibration has three parts with a heading: "Calibration wizard", "Scale and zero by hand" (Find target, Lock scale, the zero) and "Orientation by hand" (rotation, mirror, roll, versions and profiles). The second part tells the user that the wizard measures these values.

*Added 2026-12-27 (FR-CAL-017):* steps 2 to 5 tell the user to hold the aim and dry fire. The trigger then accepts a good result without a click. When a trigger accepts nothing, the step shows the reason.

| # | Step | Pass criterion |
|---|---|---|
| 1 | **Device and mode check:** format, resolution, measured fps; exposure manual; auto-exposure priority off; flicker check | Measured fps ≥ 95 % of requested; no flicker warning |
| 2 | **Orientation:** "move the muzzle right… now up"; automatic mirror/rotation proposal | Both moves have the correct sign |
| 3 | **Image quality:** focus ("turn the lens until the bar peaks"), exposure and gain suggestions; sharpness, contrast and blur estimate | Sharpness < 2 px edge width; contrast > 0.35 |
| 4 | **Scale lock + setup assistant:** black Ø in px, px/mm, FOV in nominal mm, minimum diameter (60 px), link to the lens calculator | Radius IQR/median ≤ 2 % |
| 5 | **Roll:** horizontal sweep, then vertical verification | φ found; vertical axis within 90° ± 5° |
| 6 | **A/V tap test** (≥ 6 taps) | N ≥ 5 and MAD ≤ 3 ms |
| 7 | **Zeroing:** MPI with N shots, or last-shot click, or skip | Zero stored |
| 8 | *(optional)* **Teach your shots** (audio fingerprints) | ≥ 5 shots taught |

The wizard ends with a summary: the difference between the calibration at the start and at the end.

*Changed 2026-12-24 (change `wizard-first`, FR-CAL-007):* the wizard is the first section of Settings → Calibration. The manual tools, the manual values and the version history follow. While the wizard runs, the page hides its own preview and the manual tools, and the Settings view shows no calibration banner. The end of the wizard has the button "Open the Live view".

*Changed 2026-12-25 (change `wizard-ready-note`, FR-CAL-007):* after the scale lock, the wizard with all steps says that the station is ready to measure shots and that the next steps are optional. It then has the button "Open the Live view", and "Stop wizard" becomes "Close wizard".

*Implementation (2026-12-23, `oosst_core::wizard`, `10` §6):* the wizard has the eight steps.
- Step 1: the frame rate (`ui.footer.fps_warn_pct`, FR-CAP-012) and the flicker (`ui.footer.flicker_warn_pct`, FR-PAR-011) decide the step. Automatic exposure and an auto-exposure priority that is on give only advice, because a camera can hide these controls. "Do the step again" reads the controls again.
- Step 8 has the teach buttons of the microphone settings page (§7.2). One taught fire kind passes it. The step changes no calibration parameter.
- Each accepted result stores a calibration version at once, so there is no Save step. The end of the wizard shows a summary: the values that changed since the start of the wizard.

## 8. PDF session report
Generated client-side from SVG renders, the same renderer used for printing.
- **Header:** shooter, date, discipline, mode, equipment, total score and series scores.
- Composite target per series and for the whole session (with MPI and extreme spread).
- Shot table with the default columns.
- Statistics and charts (score trend, one correlation chart chosen by the user).
- Coach notes.

*Implementation (2026-11-21, FR-PAR-015):* "Report (PDF)" in the History Export menu asks for the sections (general information, all shots on one target, series with shot details, graphs, coach notes; the choice is the view setting `history.report_sections`) and downloads A4 pages written by the print tool's PDF writer (greyscale, Helvetica). Every number comes from the core. The graphs are the score trend with the moving average and the aiming time against the score with the core regression line, r and n. A long table continues on the next page with its header; each page has a footer with the title, the page number and the OOSST version. The text has the WinAnsi characters and the other Latin letters of the standard Helvetica set, for example `č`, `ł` and `ő`. A letter without a glyph prints as its base letter, and a character of another script prints as `?`. Long notes and long information values continue on the next line, inside the margins (*2026-12-23*). A shot outside its time window has `*` after its score in the shot table, and `* (0)` when it counts as 0. A line below the table explains the mark (*2027-01-01*).

## 9. Tools

The Tools view has a list of the tools on the left and the selected tool on the right; on a phone it is one column. The selected tool is in the URL hash, for example `#tools/lens`. The tool inputs are client settings keys `tools.*` (`appendix-a-configuration-reference.md`), so each client keeps its own values. The formulas come from the core through WASM.

| Tool | Function |
|---|---|
| **Target print** (`#tools/print`) | FR-TOOL-001, FR-PAR-010. **Scale:** from the Reduced distance tool (discipline, D, e), or k entered directly (0.02–1.0). **Style:** "**plain black disc**" (default; one solid black disc with no ring lines, numbers, white dot or aiming lines inside it; ring lines outside the black are an option, on by default; recommended for detection), or "full official target" (all rings, white ring lines inside the black, and the white parts of the definition such as the AR 10-dot and the rapid-fire aiming lines). **Page:** A4, A3, Letter or custom (100 × 100 to 1000 × 1500 mm), in the orientation with fewer sheets (portrait on a tie); a margin of 6 mm and a bottom band of 30 mm (`10-coordinates-and-calibration.md` §7). **Marks:** a thin grey card outline; centre marks as short lines on the four card edges (never inside the black); a **100 mm verification ruler** (true) and a 100 nominal-mm ruler (100 · k mm), each with a tick at each 10 mm of its own scale, on the first sheet; a footer on each sheet with the target, the discipline, D, e, k, the printer correction, the date and the OOSST version. **Tiling:** a card larger than the area is put on the fewest sheets, with an overlap of 10 mm, alignment crosses in each overlap and the label "row r / column c"; the tool shows the sheet count before the export. **Copies:** one copy, or "fill the sheet" with as many cards as fit, 4 mm apart, with grey cut lines. **Printer correction:** the user enters the measured length of the true ruler (90–110 mm); every item on the page is then drawn at 100 / measured of its size. **Output:** PDF with one page per sheet (a small built-in writer, standard font Helvetica), or SVG of the sheet that the preview shows, in true mm. The definition gives no start of the rapid-fire white aiming lines, so the tool draws each line from the black edge toward the centre. Warnings: print at 100 % ("Actual size", no "Fit to page"), and use carbon-based black such as laser toner for infrared cameras. |
| **Reduced distance** (`#tools/reduced`) | The distance scaling calculator (FR-TOOL-003) and the height calculator (FR-TOOL-002) on one page, `10-coordinates-and-calibration.md` §7. Inputs: discipline, practice distance D (muzzle to target), eye offset e (eye to muzzle, default 0.7 m), eye height. Outputs: k = (D + e)/(D_nom + e), card size, black diameter, 10-ring diameter, mount height of the target centre, elevation angle, and the longest practice distance for one A4 or A3 sheet. The part "I have a printed target" gives D from a measured black diameter (FR-TOOL-007). |
| **Lens / FOV** calculator (`#tools/lens`) | `06-hardware-and-physical-setup.md` §3 (FR-TOOL-004). Inputs: discipline, D, e, pixel pitch, image width, and a wanted black diameter in px or a focal length. Outputs: focal length or black diameter in px, px per nominal mm and FOV_x in nominal mm. A warning shows when the black diameter is outside 80–200 px. The start values come from `lens.pixel_pitch_mm` and `lens.focal_mm` of the equipment profile, and from the mode of its selected camera (without a stored mode: `camera.width` and `camera.height`). *Implementation (2026-11-27):* Settings → Library → Equipment has the form "Lens of this profile" with `lens.focal_mm` and `lens.pixel_pitch_mm`. The scale-lock step of the calibration wizard links here. The table "Compare lenses" shows the usual focal lengths with the black diameter in px, FOV_x × FOV_y, the room for the aim and a result (FR-TOOL-006). A click on a focal length uses it in the calculator. |
| **Sight adjustment** (`#tools/sight`) | The clicks that move the group to the centre (FR-TOOL-008), `10-coordinates-and-calibration.md` §7. Inputs: discipline, movement of the impact for one click and its distance, and the group centre in nominal mm. "Use the group of the last session" takes the centre of the result shots of `GET /api/v1/session`, and selects the discipline of that session. Outputs: clicks and direction for each axis, and the size of one click on this target. |
| **Latency test** (`#tools/latency`) | `19-testing-and-quality.md` §7 (FR-TOOL-005). A dark disc jumps between two positions every 500 ms (full screen on request) for the glass-to-glass check with a 240 fps phone video; the panel shows the station latency (capture to sending, p95) and the browser latency (capture to arrival, p50/p95). |
| **Tap test** | Shortcut to the A/V wizard. *Not built (2026-12-03): the Tools view has no tap-test entry. The A/V tap test is a step of the calibration wizard (§7.5).* |

*Refined 2026-12-17 (`ui-simple-advanced`, FR-UI-008):* the Tools view has the simple and the advanced mode of §7. The page heading has the switch "Advanced mode" and the notice "Advanced settings changed: N".
- The simple mode shows only the `basic` keys: `tools.discipline`, `tools.practice_distance_m`, `tools.eye_height_m`, `tools.sight.click_mm`, `tools.sight.click_distance_m`, `tools.print.paper` and `tools.print.copies`. The tool inputs without a settings key stay, for example the image width, the focal length and "Calculate from" of the Lens tool.
- A hidden value applies, so each tool gives its results. The Lens tool shows the black diameter that it uses as a result when its input is hidden.
- The paper "Custom" needs `tools.print.custom_width_mm` and `tools.print.custom_height_mm`, which are advanced. The simple mode offers it only while it is the stored choice.

## 10. Rendering rules

### 10.1 Target rendering
- Geometry comes **only** from the target definition (`07-targets-and-scoring.md`). Ring lines are drawn at the defined line width (minimum 1 device px). A printed ring line (§9) is `max(ring_line_width_mm · k, 0.10 mm)` wide, centred on the ring diameter. The AR 10-dot has the colour of the paper. The inner-ten ring is a dashed thin line (option).
  *Implementation (2026-12-24, `target-face-details`):* the ring lines in the black are grey, not white, so that the trace stands out. The options `display.show_rings`, `display.show_inner_ten` and `display.show_ring_numbers` are on by default. Each number is in the middle of its ring band on the four axes, with a height of 14 to 24 of the 800 logical units. A number that does not fit its band does not show, so the 10 shows only when the zoom gives it space. The numbers do not depend on `labels` of the definition, which tells only what the paper target has. A target with `white_aiming_lines` shows these lines, and has no numbers on the horizontal axis. A target with the inner-ten rule `shot_out` has no inner-ten ring: its reference is the 10 dot.
- **Sighter mark** (FR-LIVE-010, *2026-12-27*): a right-angled triangle in the top right corner of the view, with sides of 104 of the 800 logical units. It shows while the next shot is a sighter, and for a selected recorded shot that is a sighter. The `difference` blend mode inverts the face below it: black on the paper, white on the black. It is part of the static layer, below the trace and the shots.
- Shot marker: by default a circle of the **true calibre diameter**, scaled, with the shot number inside when it fits. Colour coding: last shot accent; earlier shots neutral; sighters hollow or grey; deleted shots hidden or striked out in "show deleted".
- HiDPI-aware (devicePixelRatio). Layers: static target (cached bitmap per zoom), shots, trace (incremental), overlays. **The trace layer appends segments incrementally.** It does not redraw the whole trace on each new sample.
- Performance: ≤ 4 ms per frame at 60 Hz on the reference laptop; ≥ 30 fps on a 2019 tablet.

### 10.2 Trace colour modes
These are the defaults; all thresholds are configurable in the **Display options** of the Live view.

| Mode | Rule |
|---|---|
| **Time** (default) | **Colour-interval model** (FR-PAR-002): a *before-shot* colour, an *after-shot* colour, and an ordered list of intervals {begin, end, colour} relative to the shot time t_s. A later interval in the list wins where intervals overlap. **Preset "OOSST default"** (from the user's brief): green before; **yellow** [−C, −0.25 s), where C is the control time (`metrics.control_time_ms`, default 1.0 s), so the yellow and blue bands together always show the window the control metrics use; **blue** [−0.25 s, 0); **red** [0, +1.0 s); **magenta** after. "OOSST default" is the only preset (`21` Q-UX-2). The custom colour intervals can make other bands, for example blue from −200 ms and red after the shot. Before a shot exists in the live episode, the trace uses the before-shot colour. When the shot occurs, the last second is **recoloured** immediately. An optional **trace heading** highlights the newest `display.trace_heading_ms` of the live trace (classic: red, 100 ms; off by default). |
| **Speed** | Continuous multi-stop gradient blue → cyan → green → yellow → red from 0 to v_max, on the display-smoothed path speed (centred ±40 ms window, `live::DISPLAY_SPEED_HALF_WINDOW_US`). **Auto scale** (default): v_max is the fastest movement observed in the current trace (the current shot), so the scale re-ranges live; replay keeps the complete trace's scale. **Fixed scale:** v_max = `speed_max_rings_s` (default 6) × ring width (for example 48 mm/s on the AP target). The legend is a gradient bar with "nice" ticks (1, 2, 2.5 or 5 × 10^k, about five steps) and the current maximum. |
| **Score zone** ("distance from centre") | The colour of the score the aim point would get: ≥ 10 green, 9 lime, 8 yellow, 7 orange, ≤ 6 red. A continuous-gradient alternative is available. |
| **Group distance** | Like score zone, but measured from the group centre (MPI) of the current scope, with zones of one ring width. The target centre is used when no shots exist in scope. |

- **Trace history limit:** `max_trace_s` (per client, 0 = unlimited, ≤ 120 s) drops the parts of the drawn trace older than that before its newest point. Display only: recording, metrics and the canvas re-arm rule are unaffected.
- **Shot markers:** none, last shot, current/selected series, all session shots, or one selected shot.
- **Crosses:** the live **average aiming point** (AAP, cyan ×) of the control window, with a dashed AAP→shot line once the shot is known, and optionally the session **MPI** (yellow +, the 10a0 centre).
- A **CVD-safe palette** variant exists for every mode.
- *Implementation (2026-11-18, FR-PAR-002):* the core time colour model (`time_colors::TimeColorModel`) holds the preset "OOSST default" and the custom intervals. The trace colour list has the choice "Time · Custom intervals". The first choice copies the intervals of "OOSST default" into `display.trace_colors`. The display options then show the interval editor:
  - The before-shot colour and the after-shot colour.
  - One row per interval: begin (ms), end (ms), colour and Remove.
  - Add interval adds [−300, 0) ms with the after-shot colour.
  - Each change saves the intervals at once. The core refuses an interval that does not begin before it ends, and the editor shows the message.
  - The legend shows "Before", one entry per interval ("−0.3 to 0 s") and "After".
  - The shortcut C cycles OOSST, Custom intervals, speed, score zone and group distance. Custom intervals are in the cycle only when they exist.
- *Implementation (2026-11-27, `21` Q-UX-2):* the core has one preset, "OOSST default". The core functions and the WASM exports have no preset flag. The "Trace colors" select has the choices "Time · OOSST default", "Time · Custom intervals" and the colour modes. A stored `display.trace_color_preset` value of the removed preset loads as `oosst_default`. The station logs this migration once when it loads the settings, and the next save writes `oosst_default`.
- *Implementation (2026-11-18):* the palette choice is in the display options. The CVD-safe palette is the Okabe–Ito set without black. In time mode, each colour changes to the nearest palette colour (RGB distance). Score zones use their own safe set (10 bluish green, 9 sky blue, 8 yellow, 7 orange, ≤ 6 vermillion). Speed uses blue → sky blue → yellow → orange → vermillion. With the CVD palette, the colour inputs of the interval editor offer the palette colours.
- **Gaps** (`08-vision-pipeline.md` §6.3) are not drawn. **Interpolated** segments are dashed. The core marks a connected segment as interpolated when at least one sample is missing (span > 1.5 × median sample interval) and the span is not more than `trace.interp_max_ms` (`InterpolationLimits`, the same limit as the tracker's `interpolated_join`).
- **Layers (implementation):** the target face is a cached bitmap per view geometry. The trace layer appends the new segments. It is drawn again only when the drawn trace is not a prefix of the new trace (recolouring at the shot, history clipping, a new episode). Crosses and the marks of a correction are drawn on each frame. `window.__oosstRender` records the draw time per frame for NFR-PERF-005.
- **Frame of a replay (implementation, NFR-PERF-015):** the shot markers and the group overlays have a layer of their own. It is drawn again only when the shown shots or the view change. The playhead of the timeline lanes is an element above each chart (`web/src/playhead.ts`). A replay moves this element, and the charts and the page do not draw again. The scroll areas of the tables are isolated (`isolation: isolate`), so the browser does not paint a long table again for each frame.
- **Data of a frame (implementation):** the core gives the segments as numbers in one `Float64Array` (`LiveTrace.render_styled`, `web/src/traceSegments.ts`), and the head, the legend and the colours as a small JSON text. The live trace is in the store `web/src/liveView.ts`. Only the parts that show the trace subscribe to it, so a frame does not render the page (NFR-PERF-015).
- **Loss of the canvas (implementation):** the browser can give an empty canvas back, for example after a sleep of the device. `web/src/canvasRestore.ts` reads the event `contextrestored`. Each effect that draws depends on `useCanvasRevision()`, and a cached layer comes from `layerCanvas()`, so all pictures draw again (NFR-REL-018).

### 10.3 Number formats
- Decimal scores: 1 decimal, truncated (never rounded up; `07-targets-and-scoring.md`). Totals of decimal scores: 1 decimal.
- mm values: 1 decimal (2 in the detail drawer). Times: s with 1 decimal (detail: ms).
- Percentages: integer % (detail: 1 decimal).
- Every language uses a dot decimal point, for example "10.6". Dates and times use the browser locale (NFR-I18N-002; Q-I18N-2 closed 2026-12-01).

### 10.4 Page translator of the browser

`web/index.html` has `translate="no"` and `notranslate` (NFR-I18N-005). A page translator replaces each text of the page with its own element. React then changes a text that is no longer in the page: a score, a hold time or a metric keeps its old number without a sign. Another language of the UI is a catalogue file (NFR-I18N-003). The user guide has no live values, so it stays translatable.

## 11. Responsive targets

| Device | Support |
|---|---|
| Laptop 1366×768 and up | Full support (primary) |
| Desktop 1920×1080 | Full support |
| Tablet 1024×768 / 1180×820, landscape and portrait | Coach and Live views fully usable with touch: pinch-zoom, larger hit targets ≥ 44 px |
| Phone | Viewer-level support: live target, last shot, shot table |

*Implementation (2026-11-18, FR-UI-007):*
- The design token `--hit-min` in `web/src/styles.css` is the minimum size of a hit target. It is 44 px under `(pointer: coarse)` and 0 px for a mouse.
- On a touch screen, each button, select, input, text area, summary, link and tab in the app is at least `--hit-min` high and wide. A checkbox or a radio button uses its label as the hit target. A selectable table row is at least `--hit-min` high. A text field or a select has a font of 16 px there (*2026-12-31*, `touch-field-font`), because Safari on a phone zooms the page for a field with a smaller font.
- The page has `overscroll-behavior: none`. Else a pull-down on a tablet loads the page again, and a swipe of a touchpad opens the page before it. After a load, the browser plays no signal cue until the user touches the page (`12` §3.3).
- `TargetView` zooms with two pointers about their midpoint, and pans with the midpoint. One pointer pans. A double tap of a touch pointer resets the zoom and the pan to the fit mode. A double click with a mouse keeps the ring zoom (FR-PAR-003). The pinch uses the zoom view settings of the Live target. The pure functions are in `web/src/zoom.ts`.
- The top bar puts its items on a second row when they need more width. The items stay beside the product name. From 1360 px width, the bar always has one row, and a long lane name ends with an ellipsis (the title has the full name). At 900 px width and less, the bar does not show the input badge and the icons of the view tabs, and it shows at most 14 characters of the lane name. At 760 px width and less, the view tabs use one full row.
- Below 1600 px width, a good connection shows only its green icon with the text as title. A lost connection keeps its text. So the top bar has one row at 1366 px width, also with the status of a running session, and the page below does not move when a session starts (`topbar-fits-laptop`).
- The metric tiles of the Live view have five columns, or fewer when a tile is less than 82 px wide. Below 1280 px width, the tile values have a text size of 15 px, and the series strip is below the last shot. At 760 px width and less, the loop panel starts at the left side of the replay controls (`live-layout-details`).
- The Coach target panel has the viewport height less 70 px, at most 760 px. The canvas uses the space that the target tools leave.
- Below 1100 px width, the shot drawer is a sheet at the bottom of the screen, at most 60 % of the viewport height. Space below the grid lets the user scroll each panel above the sheet.
- On a laptop screen of 768 px height, the shot log of the Live view has a minimum height of 160 px, and each Live graph is 94 px high and not 112 px (`live-demo-fits`). Then the target, the control metrics, the graphs, the shot log and the session controls fit the viewport.
- The phone layout of the Live view is one column: the target, the last shot, the control metrics, the graphs and the shot table. The legend and the display controls of the target (trace colours, shots, display options) are below the target (`phone-target-first`).
- On a phone (760 px width and less, or less than 480 px height), the session bar shows the main controls in one row: New session, Start, Cancel, the sighter switch, Next phase, Pause, Resume, End and Summary. The first button, **More controls**, shows the others: Adjust last shot, the nudge pad, the distance mode, Decimal | Integer, Undo, Preview and the manual shot. So the complete target of a running session is in view at 390×844 (*2026-12-27*).
- An error of one view, of the target, of the Live graphs or of the side panel stops only this part (NFR-REL-007, `web/src/ViewBoundary.tsx`). The part shows the error text and "Try again". A new part of the page that can fail alone gets its own `ViewBoundary`.
- A low laptop screen (`low-laptop-screen`): a 1366×768 screen, or a 1920×1080 screen with 150 % scaling, leaves 560 to 640 px for the page. From 1000 px width and 480 px height, the Live view fits the viewport. At 700 px height and less, each bar of the target uses one row where the width permits, and the target can be 200 px high. The target panel scrolls when its parts need more height. The side column scrolls to the shot log.
- On a screen lower than 480 px, for example a phone in landscape, the page scrolls, and the target is not higher than the screen.
- The Playwright tests in `web/e2e/responsive.spec.ts` use 1366×768, 1366×640, 1280×600, 1280×560, 844×390, 667×375, 1024×768, 1180×820 in both orientations, and 390×844. The touch tests use a context with touch on.

*Help (2026-11-21, NFR-USA-008):* the top bar has a **Help** link to the page of the user guide for the current view, and the Calibration section has **Help: calibration**. The guide (`docs/user/`) is rendered at build time and served by the station at `/help/`, so it works offline. `/help/` without a page name opens the first page.

## 12. Visual design guidelines
- **Identity:** "range instrument". Dark graphite UI (`#171b19` background, `#1e2421` panels). Target canvases use warm **target-paper white** (`display.paper_color`, default `#edece5`) with a near black (`#171a18`). One accent colour (**signal amber** `#ffb000`) for focus and selection. The focus ring is 2 px of `--c-amber-50` with a 2 px offset; it has at least 3:1 contrast to the backgrounds in both themes (NFR-USA-003). Semantic green, amber and red appear **only** for status.
- **Typography:** the system font (`system-ui`) with **tabular numerals**. Scores and timers have large sizes.
- **Iconography:** one consistent outline icon set (for example Lucide). No emoji in the product UI.
- **Density:** 4 px spacing grid; tables use 28 px rows (compact) or 36 px (comfortable).
- **Motion:** none on data (no animated chart transitions on live data); 120 ms fades for panels only.
- A light theme with identical semantics is provided.
  *Implementation (2026-11-21, FR-UI-006):* `web/src/theme.css` is the only style sheet with colour literals (a web test checks it). `:root` holds the dark values; `:root[data-theme='light']` redefines every token: neutral colours keep their hue and invert their lightness, dark tints invert too, and bright accents get darker for contrast. Each text colour has at least 4.5:1 on the page, the panels and the raised surface, or on the background of its own rule (NFR-USA-004, *2026-12-22*, `text-contrast`). The chart axes and grids read `--chart-axis`, `--chart-grid` and `--chart-grid-faint`; the line of the History progress chart reads `--chart-progress`. The Theme select of the top bar sets the per-client view setting `oosst.v1.view.ui.theme` (default `display.theme`). The target canvas keeps the target-paper colours in both themes.
- Design tokens are defined in one file (CSS custom properties) and documented in the repo, so the visual design can be changed without touching components.
  *Implementation (2026-12-15, `ui-no-slop`, FR-UI-006):* overlays (menus, popovers, dialogs, toasts and the coach shot drawer) use one shadow token, `--shadow-overlay` (`--shadow-overlay-up` for a panel at the bottom edge). Each theme defines it with a dark colour. No element has a glow, and no background has a decorative gradient. A gradient shows data only, for example the scale of a heat map. The UI uses the system font (`system-ui`). Headings use sentence case; upper case is only for short category labels, such as the labels of the summary values. A heading has no small label above it that only names a category or repeats the heading; such a label stays only when it gives information, for example the camera back end or the status of a saved session. No text is smaller than 11 px (project owner, 2026-12-15), also on the chart axes and in the shot markers; a web test checks the style sheets and the chart fonts.
- Chart colours (FR-UI-006). *Implementation (2026-12-24, `light-theme-graphs`):* the tokens `--series-*` and `--chart-*` of `theme.css` have a value for each theme. `canvasColor` in `theme.ts` reads a token for a canvas.
- Drafts of forms (FR-UI-015). *Implementation (2026-12-26, `keep-drafts`):* a form that has more than one field, or a long text, uses `useDraft` (`web/src/useDraft.ts`) in place of `useState`. The component that closes the form calls `forgetDraft`.
- Restricted browser (FR-UI-014). *Implementation (2026-12-26, `restricted-browser`):* `web/src/browserStorage.ts` is the only module that writes to `localStorage`. When the browser refuses a write, the value stays in the memory of the page. `/pair` then shows "This browser blocks site data" and sends no request. `clipboard.ts` copies a text also on HTTP.
- Long names (FR-UI-013). *Implementation (2026-12-26, `long-names`):* a name has at most 80 characters. `controls.css` limits each select, its label and each group of fields to the width of the parent. A name without a space breaks at the edge of its box.
- High-contrast mode of the operating system (FR-UI-012). *Implementation (2026-12-26, `high-contrast`):* `web/src/forcedColors.css` has the rules for `forced-colors: active`. A new component that shows a state or a value only with a background colour needs an entry there. In this mode, `theme.ts` takes the theme from the palette (`prefers-color-scheme`), and the Theme select is disabled.
- One control style (FR-UI-009).
  *Implementation (2026-12-24, `readable-details`):* `styles.css` sets one accent colour for each check box and radio button. The actions of a dialog stay in view while its fields scroll, and an error of the dialog scrolls into view.
  *Implementation (2026-12-16, `ui-control-style`, project owner decision of 2026-12-16):* `theme.css` defines the control tokens `--control-height` (32 px), `--control-font-family` (the system font), `--control-font-size` (12 px), `--control-padding-x` (8 px), `--control-border-width` (1 px) and `--control-radius` (4 px). *Changed 2026-12-22 (`control-border-contrast`, NFR-USA-004):* `--control-border-color` is the border colour of each input, select and text area, with one value for each theme. It has at least 3:1 to each background of a form, and a component style sheet does not set another border colour. *Added 2026-12-22 (`disabled-controls`, FR-UI-009):* `controls.css` shows each disabled control at half opacity with the `not-allowed` cursor, 150 ms after the change of the state. `controls.css` applies them to each button, text or number input, select and text area; its rules have no specificity, so a component style sheet can change a colour or a width. On a touch screen a control is at least `--hit-min` high (§11). A select has the system font, not the font of the browser. `.control-bar` aligns the controls of one row on one line, and `.inline-field` puts a label beside its control. A web test (`controlStyle.test.ts`) fails when a style sheet other than `theme.css` sets a height, a font size or a font family on a control with a literal value; it lists the exempt kinds with the reason: check boxes, radio buttons, sliders and colour wells, the navigation tabs, the History session list rows, and buttons that show as links in a line of text. The pairing page uses `--control-font-size-entry` (16 px), because a phone browser zooms the page on a smaller input font. `web/e2e/controlStyle.spec.ts` measures each visible control of Live, Coach, each Settings page, History and Tools at 1280×800, and checks the History tables at 1280×800 and 820×1180.
