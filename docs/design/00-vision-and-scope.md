# 00 — Vision and Scope

## 1. Product in one paragraph
**OOSST (Open Optical Sport Shooting Trainer)** is an open-source, do-it-yourself optical shooting trainer for precision sport shooting, comparable in function to commercial optical trainers.
- A small **USB camera mounted on the gun** watches the paper target.
- The software calculates where the gun is aiming, **100+ times per second**.
- It **hears the shot** through a microphone, and **scores** it to ISSF rules.
- It shows the **aiming trace** before, during and after the shot, with classic trace analytics.
- It runs as a native "station" app on a Windows or Linux laptop, or on a Raspberry Pi. Its **web UI** can be opened on the same laptop and on any tablet or phone on the network, so a coach can follow live.
- The architecture is ready for future **physiological and motion sensors**: heart rate, breathing, accelerometer, vibration, trigger force.

## 2. Problem statement
- Commercial optical trainers are expensive and closed. Their data is locked in proprietary software.
- Earlier home-made prototypes proved the idea. They suffered from wrong scoring geometry, timing errors, trace glitches, data loss and fragile code (`02-legacy-analysis-and-lessons.md`).
- Shooters and coaches want an accurate, reliable, extensible tool that they own, including their data.

## 3. Goals (v1.0)

| # | Goal | Measured by |
|---|---|---|
| G1 | **analysis feature parity** for stationary-target precision disciplines: live trace, shot scoring, classic metrics (T, 10.0, 10a0, S1, S2, DA, …), replay, series and session analysis | `03-analysis-feature-set.md` checklist complete for all items marked v1 |
| G2 | **Accurate**: ISSF-exact scoring; aim-point precision ≤ 0.05 px RMS (≈ 0.03 nominal mm on 10 m targets, < 0.5 % of ring width on all targets); shot timing ≤ 3 ms after calibration | NFR-ACC-* |
| G3 | **Real-time and clean**: 100–250 fps tracking, trace latency < 50 ms, **no spikes, gaps or stutter artefacts** | NFR-LAT-*, E2E-02/03 |
| G4 | **Portable**: Windows and Linux laptops, one download, UI in any browser, coach on a tablet | NFR-PORT-*, NFR-INST-* |
| G5 | **Robust shot detection** in real ranges: handling noise and neighbouring lanes rejected; everything reviewable | NFR-ACC-006/007 |
| G6 | **Own your data**: everything recorded locally; replay, export and history per shooter | FR-DATA-*, FR-HIST-* |
| G7 | **Extensible**: new sensors and metrics added without redesign | `18-extensibility-and-future-sensors.md` X1–X9 |
| G8 | **Maintainable**: tested, deterministic, documented; buildable from this spec by AI-assisted development | `19-testing-and-quality.md`, `AGENTS.md` |

## 4. Users and personas
- **Shooter (primary).** A club or national-level precision shooter training dry fire at home, or live fire at the range. Uses the Live view from the shooting position and reviews afterwards.
- **Coach.** Follows one shooter live on a tablet, or several shooters on the hub page. Adds notes, controls the session, and analyses history.
- **Tinkerer / developer.** Builds the hardware, tunes detection, and exports data for their own analysis.

## 5. Scope

### In scope for v1.0
- Disciplines:
  - 10 m Air Pistol, 10 m Air Rifle.
  - 25 m Pistol (precision and rapid/duel), 25 m Rapid Fire Pistol, 25 m Standard Pistol.
  - 50 m Pistol.
  - Reduced-distance practice with scaled targets.
  - Custom targets.
- Fire modes: dry fire, live air gun, live .22 rimfire (centre fire works with calibre override).
- Camera on the gun detecting the black aiming circle (any UVC camera; global-shutter mono recommended). Audio shot detection with handling-noise and neighbour-shot rejection.
- Session modes: free training, ISSF match simulation (preparation/sighting/match with time limits), ISSF 10 m final simulation, 25 m timed and duel series, custom drills.
- Shooter and equipment profiles, calibration profiles, history and progress.
- The views Live, Coach, History (replay and analysis), Settings (with the calibration wizard), Tools (target printing, calculators) and Diagnostics (`13`).
- LAN coach access with pairing and roles. Multiple simultaneous clients.
- Export: `.oosst` session files, CSV, JSON, PDF report, PNG/SVG.
- Live-fire **hole detection** for automatic calibration (optional, off by default).
- A hub page for several stations (ADR-023).

### Designed for, implemented later
- Physiological and motion sensors (heart rate, ECG, breathing, IMU, trigger force), starting with the Garmin Venu 4 heart-rate broadcast and the Polar H10.
- Offline browser-only analysis (PWA), and experimental browser-only capture.
- Additional languages (Slovenian first).
- Electronic scoring target integration.

### Out of scope
- Moving-target disciplines (10 m/50 m running target), shotgun and biathlon movement (biathlon *static* shooting works as a custom target).
- Cloud sync, accounts, online sharing. (Export files can be shared manually.)
- Laser-based trainers with a static camera (the original Splatt option). The architecture would allow a "static camera + laser dot" detector later as a new detector type.
- Mobile-native apps.

## 6. Key product decisions (summary)

| Decision | Choice | Where |
|---|---|---|
| Runtime | Native station + web UI; shared Rust core compiled to native **and** WASM | `15-technology-decisions.md` ADR-001 |
| Language | Rust (core and station), TypeScript/React (UI) | ADR-002, ADR-003 |
| Storage | SQLite library + `.oosst` session files; chunked binary streams | ADR-004, `16` |
| Transport | WebSocket (binary + JSON) + REST | ADR-005, `17` |
| Vision | Own detectors (threshold/moments, radial edge fit, Hough) + fusion; no OpenCV at runtime | ADR-006, `08` |
| Scoring | ISSF tables (Rule Book 2025 edition, effective Oct 2026); integer-micrometre arithmetic | `07` |

## 7. Success criteria for release 1.0
1. A shooter can set up camera, target and calibration with the wizards and shoot a 60-shot 10 m AP match simulation with a coach watching on a tablet. Both screens show identical, glitch-free traces.
2. Scores match a manual check of the trace positions. All test vectors pass.
3. Shot detection accepts ≥ 99 % of own shots and rejects reloading noise in the golden datasets.
4. All Must requirements are covered by passing automated tests on Windows and Linux CI. The release checklist is complete.

## 8. Beyond the classic feature set: suggested additions (for review)
These features go beyond the classic feature set and the earlier prototypes. They are specified in the referenced documents and can be cut if not wanted.

| # | Suggestion | Why | Where |
|---|---|---|---|
| 1 | **Tap-test A/V calibration** (tap the gun: sound and image shake happen at the same instant) | Measured, not guessed, shot timing (±3 ms) | `09` §6.2 |
| 2 | **Shot sound fingerprint + gates + event log** with promote/reject and a what-if replay | Range-proof detection: neighbours and reloading noise are rejected, and every decision is reviewable | `09` §5 |
| 3 | **Per-client sequence-numbered streaming + measured end-to-end latency** | Fixes the "missing/lagging trace" class of bugs by design and proves it in the footer | `17`, `19` §7 |
| 4 | **Calibration versions + retroactive recalibration** (series/session scope) | Correct a zero error after the fact without losing raw data | `10` §6.7, §8 |
| 5 | **Roll calibration and orientation wizard** | Any mounting angle works; no sign errors | `10` §3, §6.4 |
| 6 | **Setup assistant + lens calculator** (black Ø px, FOV, sharpness, flicker, fps check) | Fast, correct hardware setup with any camera or lens | `06` §3, `13` §7.5 |
| 7 | **Built-in simulator + golden datasets** | Development, demos and regression tests without hardware | `19` §3–4 |
| 8 | **Non-shot episode ("aimed, not fired") analysis + hold drills** | Coaching insight into aborted shots and pure hold quality | `11` §3.4, `12` §5 |
| 9 | **Correlations, trends, aiming-time buckets, history/progress, personal bests** | Turn sessions into long-term insight | `11` §5–6 |
| 10 | **Live-fire hole detection auto-calibration** (optional toggle) | Keeps the zero honest in live fire | `10` §6.6, §6.6a |
| 11 | **Sensor-fusion analyzers**: cardiac phase at shot, HR trend, tremor 8–12 Hz, sway, cant, trigger-pull profile | The next level of coaching data, starting with the Garmin Venu 4 HR broadcast and the Polar H10 | `18` |
| 12 | **Offline analysis PWA** (open `.oosst` files anywhere; M12) and a **multi-station hub** (built, M9.2) | Share and analyse anywhere; team training | `14` §7 |
| 13 | **Printable targets with a verification ruler and a "plain black disc" style**, tiled for large targets | Correct scale guaranteed; more robust detection | `13` §9 |
| 14 | **ISSF timing presets with synchronised voice, beep and light signals** (25 m duel/rapid, finals) | Realistic match and final simulation at home | `12` |
| 15 | **Multi-target strip detection** (future) | 25 m Rapid Fire with 5 targets; static biathlon | `21` Q-MOD-3 |
