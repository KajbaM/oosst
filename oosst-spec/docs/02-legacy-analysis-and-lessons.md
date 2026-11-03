# 02 — Legacy Analysis and Lessons Learned

This document summarises five earlier prototypes of the same idea, built between 2023 and 2026. The new project starts from zero and **must not reuse their code**. You can read this document on its own. It exists so that nobody repeats their mistakes, and so that the ideas that worked carry over.

---

## 1. Timeline of prototypes

| # | Name | Tech | Camera use | Status |
|---|------|------|-----------|--------|
| 1 | **Splatt** (original) | Python 3, OpenCV HighGUI windows, `sounddevice` | Webcam with a telephoto lens on the gun. It first tracked an IR LED next to the aiming mark, later the black aiming mark itself. | Worked end-to-end. Users remembered its trace drawing as "fine". |
| 2 | **Splatt2** | Python, modular, OpenCV windows plus trackbars | Camera on the gun, black-circle detection | Working. First version with correct aim-direction inversion and A/V interpolation. |
| 3 | **Splatt3** | C++17, OpenCV, PortAudio, embedded HTTP server, browser UI | Camera on the gun, black-circle detection | Working, with many races and UI inconsistencies. Introduced dynamic V4L2 camera controls, which users liked. |
| 4 | **OOSST** | C++17, OpenCV, ALSA, browser UI | Camera on the gun, Hough detection | Partly working. Fixed 10 px/mm scale, wrong targets, polling UI. |
| 5 | **OOSST2** | C++20, OpenCV, ALSA, browser UI, binary trace format | Camera on the gun, multiple detectors | Most complete UI. Wrong target geometry, several data-loss and timing bugs. |

All of them used the same physical principle as this project: **a camera rigidly attached to the gun looks at the paper target**. The position of the black aiming circle in the image shows where the gun points. A microphone hears the shot (click or bang). The software draws the aiming trace and scores the shot.

---

## 2. What each prototype contributed (worth keeping)

### 2.1 Splatt (original)
- **Data-driven target table.** Each target has a name, ring diameters in mm, a reference diameter, the nominal range, and a **gauging method (inward/outward)**.
- **Auto-calibration (zeroing).** The user fires N calibration shots at the centre. The offset is the mean point of impact (MPI) of those shots, which assumes the shooter aimed at the centre.
- **Fine-tuning.** Arrow keys nudge the calibration at any time.
- **"On-bull" indicator.** Green when the current aim point would score 10, red otherwise.
- **Composite (group) image.** Shows all shots, the MPI marker, the offset of the MPI in mm, and the spread (the minimum enclosing circle).
- **Basic session features.**
  - Pause (ignores sounds).
  - Undo the last shot.
  - Image flip for an upside-down mount.
  - Auto-reset of the trace N seconds after a shot.
  - Series of N shots.
  - Save the composite as PNG and record video.
- **Hole scoring prototype.** It scored real pellet holes seen by the camera (Hough circles inside the black area). This seeds the optional "live-fire hole detection" feature.
- **Printed reduced-distance aiming marks.** Diameter is proportional to distance; for example, a mark in mm = 2.055 × distance in yards for one UK smallbore target.

### 2.2 Splatt2
- **Correct sign convention for a gun-mounted camera.** `aim = (image_centre − detected_centre) / scale`. When the gun moves right, the target moves left in the image.
- **Auto-scale.** `px_per_mm = detected_black_diameter_px / known_black_diameter_mm`, smoothed by EMA (α ≈ 0.08).
- **A/V synchronisation design.** This was the first correct design and should be kept, with better clocks.
  - Audio blocks of 512 samples at 44.1 kHz (≈ 11.6 ms).
  - Onset found at **sample level** inside the block.
  - Frames timestamped into a **ring buffer** (600 entries).
  - The shot position is **interpolated linearly** at the shot timestamp.
  - A **manual A/V offset slider** (−200…+200 ms).
- **Ghost trace.** The previous shot's trace is drawn faded (α = 0.35).
- **Trace colour by time relative to the shot.** Green before; yellow from 1 s before; blue from 0.25 s before; red from the shot to 1 s after; magenta after that.
- CSV export of shots, auto-saved trace PNGs, separate "drawn calibre" and "scoring gauge" diameters.

### 2.3 Splatt3
- **Dynamic camera-control UI.** This is a key thing to keep (a user requirement).
  - All controls are enumerated from the driver (V4L2 `VIDIOC_QUERYCTRL` with `NEXT_CTRL`, plus `QUERYMENU`), giving type, min, max, step, default, current value, menu items and inactive/read-only flags.
  - The UI generates a matching control for each: slider plus numeric box, checkbox, or select. Each has a reset-to-default button.
  - Changes are applied live.
- **Selectable detection algorithms with fusion.** A user requirement to keep.
  - Contour (threshold → morphology → contour → circularity filter).
  - Hough (with a contrast check).
  - Adaptive threshold.
  - Hybrid (circularity-weighted consensus).
- **Event streaming over SSE.** Events were `state`, `trace` (≈ 30 Hz batches with a *generation id*), `shot`, `audio_level`, `series_complete`, `session_saved`. Trace gaps over 500 ms were not drawn.
- **Replay page.** Timeline, click-to-seek, speeds of 0.25–5×, ghost of the previous trace.
- Audio level meter with threshold and max-hold markers.

### 2.4 OOSST
- **Compact binary trace file.** A 48-byte header, then 8 bytes per point: `int16 x` and `int16 y` in 0.01 mm, `uint16 dt_us`.
- **Per-shot SCATT-style metrics in a shot table.**
  - T (aiming time).
  - 10.0 % (time inside the 10 ring during the control time).
  - 10a0 % (the same, around the group centre).
  - S1 and S2 (mean speed in the last 1 s and 0.25 s).
  - DA.
- **Last-shot click correction.** Click where the shot really is; the offset is shifted accordingly.
- **Calculators.**
  - Target scaling: `factor = practice_distance / real_distance`.
  - Mounting height: `h = eye + (target_h − eye) × practice_distance / real_distance`.

### 2.5 OOSST2
- **Most complete UI concept.** Four views (Shooter, Trainer/Coach, Settings, Replay), a dark theme, a footer with fps and CPU, a "New session" dialog with presets, and an end-session "save/discard" prompt.
- **Composite view with Series/Session scope and a group-circle toggle.**
- **Four trace colour modes.**
  - Time relative to the shot.
  - Speed (0 → 50 mm/s mapped blue → red).
  - Distance from centre (0 → 20 mm mapped green → red).
  - Distance from the group centre.
- **Distance-from-centre graph** with ring reference lines and a shot marker.
- **Correlation scatter charts with linear regression and Pearson r.** Aim time vs score, speed vs score, 10 % vs score.
- **Storage of non-shot aiming traces.** Kept when the duration ≥ 2 s; a new trace starts after the target has been invisible for ≥ 1.5 s.
- **Advanced analysis modules.** Implemented and unit-tested, but never wired into the product:
  - **Stability.** Mean radius from the centroid, standard deviation, 2σ covariance-ellipse area, path length, mean and maximum speed, hold ratio, early/late settling ratio, dominant sway frequency (zero crossings).
  - **Release analysis.** Velocity at release (last 3 segments), acceleration ("flinch"), movement direction, distance from the trace mean, moving inward/outward, time since the last direction reversal, and a 0–100 release-quality score.
  - **Shot prediction.** Velocity extrapolation over 50 ms, with a confidence value.
  - **A 2D constant-velocity Kalman filter.**
- **Unit tests for core logic.** About 118 GoogleTest cases. They were good, but they were not part of the build and they asserted the wrong target geometry.

---

## 3. Defects found (avoid all of these)

### 3.1 Geometry and scoring
| Defect | Where | Consequence |
|---|---|---|
| Ring tables wrong. For example, 10 m Air Pistol 9-ring radius 11.75 mm instead of 13.75 mm; Air Rifle rings shifted by one; 50 m rifle and 25 m Rapid Fire tables invented. | OOSST, OOSST2 | Wrong scores everywhere. |
| Projectile radius ignored. The shot centre was compared to the ring radius directly, without the "touching the line counts" rule. | OOSST, OOSST2 | Scores too low near ring lines. |
| Decimal scoring as `ring + 0.9 × fraction of band`, not ISSF's linear decimal definition. | All versions | Decimal values do not match electronic targets. |
| A "miss" impossible because a 999 mm sentinel ring always scored ≥ 1. | OOSST | No 0 scores. |
| Air Rifle "inner ten" diameter equal to the 10-dot, so every 10 counted as X. | Splatt2/3 | Wrong X count. |
| "Spread" computed as 2 × the maximum distance from the centroid. That is not extreme spread, and not a minimum enclosing circle. | Several | Misleading group size. |

**Lesson:** target geometry and scoring must come from the official tables in `07-targets-and-scoring.md` and be locked down by **test vectors** (Appendix B). Scoring must have exactly one implementation, shared by all components.

### 3.2 Timing and synchronisation
| Defect | Consequence |
|---|---|
| Audio opened at 4410 Hz with 4410-sample blocks, so each block was 1 s long (original). | Up to 1 s of shot latency. The shot position was taken from `trace[n−30]` with an index-based look-back that could wrap. |
| Shot position = "position at the next processed frame after the audio callback" (OOSST/OOSST2). | The error equals the audio buffering plus the frame period plus the processing backlog. The configured latency offset was **never applied**. |
| Mixed clocks (`steady_clock` for audio, `system_clock` for video). Frame timestamps taken *after* `read()` returned, instead of the driver capture timestamp. | Systematic, variable A/V offset. |
| Integer-millisecond truncation of µs deltas when accumulating time (`dt_us/1000`). | Drift of several percent at 120 fps. |
| Audio callback wall time used instead of ADC/driver time. | Jitter. |

**Lesson:** use **one monotonic clock** and **driver/ADC timestamps**. Keep time in **µs integers**. Store an explicit, calibratable A/V offset, and verify it with a tap-test wizard.

### 3.3 Live trace quality: the "spikes, lag, missing pieces" problem
Users reported spikes or jumps, lag, and missing or stuttering segments in the live trace. They also saw this behaviour in the commercial SCATT software. Root causes found in the code:

1. **Destructive shared buffer.** The engine kept a single `pending_trace_points` vector. Each `state()` call (one per SSE client or poll) **moved the points out and cleared them**. With two browser tabs, or a coach device plus the shooter screen, each client received only part of the points. This produced *missing pieces and stutter*.
2. **Expensive work inside the capture loop.** JPEG-encoding every frame (1280×720) inside the capture/processing loop, plus no driver buffer limit, delayed processing. Frames then queued in the driver, giving *lag*. The loop also held the global mutex while encoding.
3. **Coarse push cadence.** SSE pushed every 50 ms (the old poll ran at 120–500 ms). Each point was drawn with an assumed fixed dt of 10 ms instead of its real timestamp. The result was *stutter*.
4. **No outlier gating.** The detector accepted any blob that passed loose filters: ring lines merging with the black area, a partially visible circle at the frame edge, or the wrong blob. One bad frame produced a *spike to the wrong place and back*.
5. **No gap handling.** Some versions connected points across tracking gaps with straight lines.
6. **Integer-pixel centres.** Contour centres were not sub-pixel, giving a jagged, staircase trace when the gun was steady.

**Lesson:** see `08-vision-pipeline.md` §6 (gating and gaps), `14-system-architecture.md` (non-blocking pipeline, no encode in the capture path), and `17-api-and-protocol.md` (per-client sequence-numbered streams, never destructive reads). Add measurable trace-quality metrics: dropped frames, rejected detections and pipeline latency, shown in the UI footer.

### 3.4 Session and data integrity
| Defect | Consequence |
|---|---|
| The trace was finalised **at** the shot, so no follow-through was recorded. This contradicts the "red 1 s after shot, magenta follow-through" display requirement. | Missing post-shot data. |
| Trace-file header fields (target size, scale, calibration) never filled. | Files could not be interpreted later. |
| Non-shot trace files named with the *next shot number* and later overwritten. | Data loss. |
| "Discard session" did not delete the already auto-saved files. | Unexpected persistence. |
| The pause timer did not stop the session clock. | Wrong session time. |
| Undo did not update totals or history (some versions), and kept the shot in the CSV. | Inconsistent statistics. |
| A shot was dropped silently if the target was not detected at that instant, or if the state was not "tracking". | Lost shots without feedback. |
| Changing the scoring mode did not rescore existing shots. | Mixed data. |

**Lesson:** event-sourced session data (`16-data-model-and-storage.md`), soft-delete with audit, recomputable derived values, and explicit handling and logging of rejected or ambiguous shots.

### 3.5 Configuration and UI wiring
| Defect | Consequence |
|---|---|
| Two sources of defaults (config file vs CLI vs hard-coded UI). For example, fps 100 vs 60 and auto-reset 15 s vs 5 s. | Surprising behaviour. |
| Settings shown in the UI but not sent or not applied: exposure, camera device, session defaults, audio device, series count. | User confusion ("I changed it, nothing happens"). |
| Docs and code disagree (resolution, threshold, EMA alpha, key names). | Untrustworthy docs. |
| Settings changes debounced with **one shared timer for all keys**. | Lost edits. |
| Calibration left/right buttons inverted. Calibration not persisted. | Mis-zeroing. |
| Exposure slider used a DirectShow-style −13…+13 scale on V4L2, where exposure is absolute in 100 µs units. | Unusable control. |
| Camera reopen lost all applied V4L2 controls. | Settings silently reset. |

**Lesson:** one typed settings schema with defaults defined once (`appendix-a-configuration-reference.md`), validated on both client and server. Every visible control must be wired, and covered by an end-to-end test. Controls must be persisted and re-applied after the device reopens.

### 3.6 Engineering process
- Code generated in large "vibe-coded" batches, without tests in the build. That produced many bugs and regressions between versions.
- Data races: plain fields shared between the web thread and the engine thread.
- An SSE ring-buffer index bug re-sent all 1000 buffered events on every wake.
- Busy loops on camera read failure; I/O inside signal handlers.

**Lesson:** follow `AGENTS.md`.
- Milestone-based delivery with acceptance tests.
- CI must run unit, golden-dataset and end-to-end tests on every change.
- Use a memory-safe language for the concurrent engine (see the ADR in `15-technology-decisions.md`).
- Use a simulator so the software can be developed and tested without hardware.

---

## 4. Carried-over requirements from the last design brief

The final design brief for the previous attempt listed requirements the user still wants. All are folded into this specification:

- Default discipline: ISSF 10 m Air Pistol. Metric units everywhere.
- The session does not auto-start. A "New session" dialog uses presets (target, shots per series, and so on).
- **Trace colour modes:**
  - Timing: green while aiming; yellow 1 s before the shot; blue 0.25 s before; red until 1 s after; magenta for the rest of the follow-through.
  - Speed.
  - Distance from the target centre.
  - Distance from the group centre, using the target centre when no previous shots exist.
- After the aim point leaves the target, the live trace stays visible until the next aiming starts.
- **Composite view.** Scope switch between current series and full session, and a toggle for the group enclosing circle and group centre, both following the scope. Per-client view settings.
- **Decimal/integer score display switch.** Zoom on all target displays.
- **Calibration.** Manual offset (numeric and arrows) and "last-shot correction" (click where the shot should be).
- **Distance graph.** Distance from the centre over time, with ring scores as reference lines and the shot moment marked.
- **Shot list columns:** No, D (direction arrow), R (score), T (aiming time), 10.0, 10a0, S1, S2, DA. The control time is configurable.
- **Analysis.** Correlations of aim time vs score and time between shots vs score, with good visualisations.
- **Store non-shot aiming traces with noise filtering.** Minimum duration, and minimum invisible time before a new trace starts. **Undo** keeps the trace but removes the shot.
- **Footer band** on all views: system load, camera capture fps, processing fps.
- **Multi-client.** Several clients can view and control one session; view settings are per client.
- **Replay.** Ghost full trace plus a progressive trace, adjustable speed and colour mode. While a session runs, replay shows the current session; otherwise any saved session can be chosen.
- **Live camera preview.** A crosshair at the calibrated centre and the detected circle drawn in green.
- **Settings.**
  - Camera controls queried from the real device, each with a slider, numeric entry and min/max/current indication.
  - Several detection methods, with circle-size filtering for stability.
  - Import/export of settings.
- **Calculators.**
  - Target scaling with printable PDF output and a scaling guide.
  - Target mounting height from eye height, real vs simulated distance and full-distance target height.
- **Compact binary trace storage** (no JSON per point). Each sample holds X, Y and Δt, and there is a header with the absolute start time and the shot time.
