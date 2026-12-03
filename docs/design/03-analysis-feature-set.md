# 03 — Analysis Feature Set

> **Moved.** The FR-PAR requirements of §10 live in `openspec/specs/analysis-parity/spec.md` and in the milestone changes. The tables stay as parity analysis only.

The user's requirement: cover the analysis functions that established optical shooting trainers provide. This document lists those functions, as described in public product documentation, in neutral terms. Each feature is mapped to OOSST requirements, with its status: **v1** (in release 1.0), **later** (post-1.0 milestone), **n/a** (not applicable to OOSST's hardware or scope), or **better** (OOSST intentionally goes further).

Requirements marked `FR-PAR-*` are listed in §10 of this document. All requirement ids, `FR-PAR-*` included, are defined in `openspec/specs/`.

---

## 1. Operating principle and hardware

| Conventional term | OOSST | Status |
|---|---|---|
| Optical sensor clamped to the barrel, tracking the aim point relative to the target; microphone in the sensor detects the click | Same principle with any UVC camera plus a mic (`06`) | v1 |
| Camera models (MX-W2, Basic) read an ordinary evenly lit paper target (≥ 1000 lux recommended); older models use an IR target frame | Paper target only; IR flood optional (`06` §5.3) | v1 / IR frame n/a |
| Adjustable lens, real distance 2.5 m and up, simulated distance up to 1000 m | Any lens and FOV; scaled targets; nominal coordinates (`10` §5, §7) | v1 |
| Live ammunition supported | Dry, air and .22 (centre fire with calibre override) | v1 |
| Sampling rate unpublished (a forum claim says ~200 Hz) | 100–250 fps, documented, shown live | better |
| Calibration: one or more shots at the centre define "centre"; mechanical adjustment screws; automatic cant compensation | MPI zeroing, last-shot correction, nudges, **roll calibration**, orientation wizard (`10` §6) | v1 |
| Wi-Fi sensor; a coach walks away with a tablet | Station + LAN web UI; coach pairing (`17`) | v1 |
| Trigger-force sensor and Polar-compatible heart-rate sensor shown alongside the trace | Extension points now; HR/RR sensors in M11, trigger force in M13 (`18`) | later |

## 2. Modes

| Conventional term | OOSST | Status |
|---|---|---|
| **Sighting mode → Match button** (sighting shots listed separately) | Phases (`preparation_sighting` → `match`) and a sighter toggle in free training (FR-SES-005, FR-MOD-001) | v1 |
| Auto-save every 10 match shots | Continuous persistence: each shot committed immediately (FR-DATA-002) | better |
| Fractional result "scored as in final" next to the integer result | Both totals always (FR-SCO-005, FR-SCO-010) | v1 |
| Time-limit training with LED indicators on the electronic target (match pistol) | Timed series, duel windows, voice/beep/light signals on screen (FR-MOD-003/004) | v1 |
| Biathlon application (5 plates, series, standing/prone) | Out of scope (moving between plates); custom targets cover static biathlon practice | n/a |
| Automatic **replay of the trace right after the shot** (pause 1 s, replay speed 100 %) | FR-PAR-001 | v1 |
| **Preview mode** (view only, shots not registered) | FR-PAR-008 | v1 |
| Multiple sensors / "Firing Point" number | Station lane id (FR-PAR-019); multi-station dashboard later (M12) | v1 / later |

## 3. Shot table parameters

| Conventional term | Classic definition | OOSST metric | Status |
|---|---|---|---|
| No | Shot number | `no` | v1 |
| D | Position of the shot relative to the centre | `dir` (arrow + angle) | v1 |
| R | Score | `score` (decimal/integer + X) | v1 |
| T | Aiming time (from entering the target) | `T_ms`, zone configurable (`11` §2.1) | v1 |
| 10.0 | % of the control interval (default 1 s) inside the 10 | `p10_0` | v1 |
| 10a0 | % inside a 10-sized circle around the average shot point (yellow cross) | `p10a0`, centre configurable (`11` §2.2) | v1 |
| S1 / S2 | Aim-point speed in the last 1 s / 0.25 s | `S1`, `S2` | v1 |
| DA | Expert: target centre to shot; Professional: average aiming point to shot | `DA` (mode configurable), `aap_dev`, `aap_off` (`11` §2.3) | v1 |
| Steadiness in 10.5 (centre and absolute) | — | `p10_5`, `p10a5` | v1 |
| Trace length | — | `L`, `L250` | v1 |
| Column selection in preferences | — | Per-client column choice from the metric registry (FR-LIVE-003, FR-MET-009) | v1 |

## 4. Session information ("General Info", F4)

| Classic field | OOSST (`11` §4) | Status |
|---|---|---|
| Shooter, comments, event, date/time of the first match shot, number of match shots | Session metadata, `n` | v1 |
| Integer result / fractional result / average result | `total_int`, `total_tenths`, `avg_*` | v1 |
| Result of the group relative to the target centre | `mpi_off`, `mpi_dir` | v1 |
| Total shooting time, average time per shot | `duration_s`, `avg_time_per_shot_s` | v1 |
| Stability of the time interval between shots | `interval_stability_pct` | v1 |
| Diametrical dispersion | `es` | v1 |
| Stability of aiming / accuracy of shooting | `aim_stability`, `aim_accuracy` | v1 |
| Average steadiness in 10.0 / average trace length | `avg_p10_0`, `avg_L` | v1 |
| Elliptical factor (shots / tracings) | `ef_shots`, `ef_trace` | v1 |
| — | Additional: MR, R50, SDs, minimum enclosing circle, ring counts, X count, best/worst series | better |

## 5. Trace display

| Conventional term | OOSST | Status |
|---|---|---|
| Colours: green before; yellow from −1 s; **blue from −0.2 s** (software default; one manual says 0.3 s); red after the shot. Each colour is editable; extra intervals can be added. | **Configurable colour-interval model** (FR-PAR-002) with one preset, **"OOSST default"** (user brief: yellow −1 s, blue −0.25 s, red 0…+1 s, magenta after; `21` Q-UX-2). The custom intervals can make the reference bands (blue from −0.2 s, red after). | v1 |
| "Trace heading" marker: red, last 0.1 s | Option `display.trace_heading_ms` (FR-PAR-002) | v1 |
| Zoom with number keys 1–9/0 to a ring; double-click a ring; right-click resets; rubber-band zoom; smooth zoom | FR-PAR-003 plus zoom modes (FR-LIVE-001) | v1 |
| "All traces" overlay | FR-PAR-004 | v1 |
| Group preview with the selected shot highlighted and a yellow-cross MPI | Mini composite with MPI cross (FR-LIVE-003, FR-COACH-003) | v1 |
| Large score readout and match clock | Last-shot card, timer (FR-LIVE-003/005) | v1 |
| Follow-through = red post-shot segment, length set by "how much trace to store" | `trace.post_shot_ms` (default 1.5 s), configurable colour intervals | v1 |
| — | Speed, score-zone and group-distance colour modes; dashed interpolation; explicit gaps | better |

## 6. Calibration and correction

| Conventional term | OOSST | Status |
|---|---|---|
| "Make Correction": select the last hole, click where it should be; shifts subsequent shots | Last-shot correction, with scope *from now* / *series* / *session* (FR-CAL-011, FR-CAL-014) | v1 / better |
| Advice: re-calibrate rather than correct if the group is outside ring 8 | Warning when the correction exceeds the ring-8 radius (FR-PAR-012) | v1 |
| "Coincide grouping with the centre of the target" | Display toggle "Centre on MPI" (FR-REP-006) and MPI zeroing (FR-CAL-010) | v1 |
| Shot-moment time shift (what-if) | `shot.delay_us`, plus the Shift graph (FR-PAR-005) | v1 |
| F coefficient (ballistic lead, default 12) | `shot.delay_us.<fire_mode>`: the click-to-exit time with the recorded trace (FR-PAR-014, Q-PAR-1) | v1 |
| Bullet dispersion (what-if) | Probability graph σ_ammo (FR-PAR-005) | v1 (S) |

## 7. Analysis graphs

| Conventional name (shortcut) | OOSST (`11` §5) | Status |
|---|---|---|
| Trace (F5) | Trace view, single or all traces | v1 |
| Distance curve: R, X, Y vs time (F6) | Distance graph + timeline lanes (FR-REP-003) | v1 |
| Coordination curve: mean R(t), last 0.2 s (F7) | Coordination graph + `coord_slope` | v1 |
| Shift curve: score had the trigger broken earlier (F8) | Shift graph + `shift_best_*` | v1 |
| Speed curve, mm/s (F9) | Speed graph | v1 |
| Time intervals graph (F10) | Intervals graph | v1 |
| Probability graph, Gaussian dispersion and Dmax methods (F11) | Probability graph (Monte Carlo) | v1 (S) |
| Compare two trainings ("Model" overlay) | Compare with model (FR-PAR-006) | v1 (S) |
| Trigger-pressure curve and pulse readouts (with optional sensors) | Sensor lanes and analyzers | later (M11, M13) |
| — | Correlations, trends, aiming-time buckets, non-shot hold analysis, history | better |

## 8. Data, reports and settings

| Conventional term | OOSST | Status |
|---|---|---|
| Session catalogue: discipline/target → shooter → session | History view with filters (FR-HIST-001) | v1 |
| Sessions exported as single files for remote coach review | `.oosst` files (FR-DATA-004/005) plus live coach view | v1 / better |
| Printing: all shots on one target, general info, series with shot details, each graph | PDF report with selectable sections (FR-PAR-015) | v1 |
| Public archives of session files of commercial trainers | Import of such files is **not possible** without a documented format (open question Q-PAR-2); `.oosst` sharing is supported | later / n/a |
| Target catalogue (ISSF / Military / Other), many targets | ISSF built-ins + custom target editor (FR-SCO-008). Categories are not in v1 (owner decision 2026-12-01). | v1 (no categories) |
| **Print Target** tool with real distance; **print without rings** recommended for camera sensors | Target print tool (FR-TOOL-001) with a "plain black disc" option (FR-PAR-010) | v1 |
| Trigger sensitivity slider, ultra-sensitive trigger mode, **filter foreign shots** | Thresholds + gates G1–G7 + fingerprint (`09`); "Ultra-sensitive" preset (FR-PAR-009) | v1 / better |
| "Ignore clicks 1.000 s after shot" (biathlon) | Refractory period (`audio.refractory_ms`) | v1 |
| 50/60 Hz mains flicker compensation | Power-line-frequency camera control + flicker warning (FR-PAR-011) | v1 |
| Microphone sensitivity slider with level meter | Live level meter, thresholds (FR-SHOT-013) | v1 |
| Distance read-out with a recommended distance | Setup assistant: black-circle size, px/mm and FOV (FR-CAL-003) | v1 |
| Options: replay pause and speed, match time counter, colour swatches, print contents | Corresponding settings (Appendix A) | v1 |

## 9. UX and keyboard shortcuts

| Conventional term | OOSST | Status |
|---|---|---|
| Layout: toolbar (Match toggle, open, model, print, save), tab strip of graphs, left shot list with Replay/Sightings/All traces, central target with the big last score and match clock | Live, Coach and History views (`13`) | v1 |
| **Space** = replay the aiming trace | Space = replay the last or selected shot | v1 |
| F2 calibration window, F4 info, F5–F11 graphs, F12 full screen | Browsers reserve some F-keys. OOSST uses **K** for the calibration panel. History shows the analysis views as separate panels; v1 has no Alt+1…Alt+9 keys for them (owner decision 2026-12-01). F11 stays the browser's full screen. | v1 (adapted) |
| Number keys 1–9, 0 zoom to the ring | Same (FR-PAR-003) | v1 |
| Ctrl+N / O / P / S (new, open, print, save) | **Alt+N** new session (browsers do not let pages intercept Ctrl+N), Ctrl+O open session (Replay), Ctrl+P print report. Ctrl+S is not needed (always saved). | v1 |

## 10. Additional requirements derived from analysis feature set

| ID | Requirement | Prio | MS | Ref |
|---|---|---|---|---|
| FR-PAR-001 | **Auto-replay after shot:** after the post-shot window plus `live.auto_replay.pause_ms` (default 1000), replay the shot's trace in the Live target at `live.auto_replay.speed_pct` (default 100 %). It can be interrupted by a new aiming episode. On by default in the Live view. | M | M5 | 13 §5.1 |
| FR-PAR-002 | **Colour-interval model:** before-shot colour, after-shot colour and an ordered list of intervals {begin_ms, end_ms, colour} relative to the shot. One preset, "OOSST default" (`21` Q-UX-2). Optional trace-heading highlight of the last `display.trace_heading_ms` (default 0 = off; classic style 100 ms). | M | M5 | 13 §10.2 |
| FR-PAR-003 | Zoom shortcuts: number keys zoom to rings (1 → ring 1 … 9 → ring 9, 0 → ring 10). Double-click a ring to zoom to it. Rubber-band zoom. Reset with double-click on the background or Esc. "Smooth zoom" animation option. | S | M5 | 13 §5.1 |
| FR-PAR-004 | **All traces** view: overlay the traces of all shots in a scope (series, phase, session, selection), each aligned at its own shot point or in absolute coordinates. | M | M8 | 13 §6.1 |
| FR-PAR-005 | scope graphs: Distance (R, X, Y), Coordination, Shift, Speed, Intervals, Probability, with scope-averaged curves. | M (Probability S) | M8 | 11 §5 |
| FR-PAR-006 | **Compare with model:** load another session as a model and overlay it on the Distance, Coordination, Shift and Speed graphs. | S | M8 | 11 §5 |
| FR-PAR-007 | **Session info panel** with all fields of `11` §4 (session info equivalent), for any scope. | M | M8 | 11 §4 |
| FR-PAR-008 | **Preview mode** (toggle): tracking and trace display run, but no shots are registered (sounds logged with reason `preview`). For setup and hold practice. | M | M5 | 12 §2 |
| FR-PAR-009 | **"Ultra-sensitive" audio preset** for very quiet dry-fire clicks: lower thresholds; relies on the G4 aiming context and the fingerprint. | S | M7 | 09 §5 |
| FR-PAR-010 | Target print option **"plain black disc"** (no ring lines or numbers inside the black area), recommended for detection robustness. Ring lines outside the black stay optional. | M | M8 | 13 §9 |
| FR-PAR-011 | Expose the camera's power-line-frequency control. Detect brightness modulation (frame-to-frame mean-intensity oscillation at 100/120 Hz aliases) and warn about flickering light. | S | M6 | 06 §5.3 |
| FR-PAR-012 | Warn when a correction moves shots by more than the ring-8 scoring radius: suggest re-running calibration instead. | S | M6 | 10 §6.6 |
| FR-PAR-013 | *Removed 2026-11-27 (Q-PAR-1):* the ballistic lead is the click-to-exit time, which `shot.delay_us` models (FR-PAR-014). | — | — | 11 §3.3 |
| FR-PAR-014 | Shift what-if per session: `shot.delay_us` adjustable after the fact, with recompute and audit. | S | M8 | 09 §6.1 |
| FR-PAR-015 | PDF report with selectable sections: all shots on one target, general info, series with shot details, each graph. | S | M8 | 13 §8 |
| FR-PAR-019 | Station **lane / firing-point** name and number, shown in the UI and stored with sessions (prepares for multi-station). | S | M7 | 14 §7 |
| FR-PAR-020 | *Experimental:* composite Hold / Aim / Trigger-control scores: `score_hold`, `score_aim`, `score_trigger`, with the formulas in `11` §3.2. | C | M8 | 11 §3.2 |

## 11. Ideas adopted from comparable products

| Product category | Idea | OOSST |
|---|---|---|
| Optical trainers with a triggering score | Hold / Aim / Trigger-control decomposition; triggering-quality score | FR-PAR-020, `release_quality` (`11` §3.2) |
| Trainers with trigger-force and heart-rate sensors | Trigger force and heart rate on the same timeline as the trace | `18` (M11, M13) |
| IMU-only motion trainers | Pure-IMU motion analysis (no target ground truth). OOSST's camera gives the true aim point; an IMU is a complement for recoil, cant and tremor. | `18` gun IMU (M13) |
| Breathing-analysis tools | Breathing inferred from motion | Future analyzer on IMU or H10 accelerometer (`18` §4) |
| Research (chest-strap heart rate with optical trainers) | HRV and vagal tone related to hold quality | `hr.*` analyzers (M11) |
| Shot cameras | Video-only, post-shot review (weaker than a live trace) | Not adopted. Optional debug clips only. |
