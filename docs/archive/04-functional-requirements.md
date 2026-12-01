# 04 — Functional Requirements

> **Moved.** Requirements live in `openspec/specs/<capability>/spec.md` (milestones M0–M6) and `openspec/changes/<milestone>/specs/` (M7 and later). This table is a frozen snapshot from 2026-11-09. Do not edit it. Edit OpenSpec instead.

> **Archived (2026-12-01).** This file is in `docs/archive/` and is not maintained. `openspec/specs/` holds the normative requirements. `cargo xtask ci` checks that each FR and NFR id in this file has a requirement in `openspec/specs/` or in an open change.

Each requirement has an id `FR-<AREA>-NNN`, a priority (**M** Must for v1.0, **S** Should, **C** Could or later), a target milestone (`20-roadmap-and-milestones.md`) and a reference to the section of the spec that defines the details. Tests reference these ids (`19-testing-and-quality.md` §5).

---

## FR-CAP — Capture and devices
| ID | Requirement | Prio | MS | Ref |
|---|---|---|---|---|
| FR-CAP-001 | Enumerate UVC cameras (name, vendor:product, serial/bus) and select one by a stable id. | M | M6 | 14 §8 |
| FR-CAP-002 | Enumerate formats, resolutions and frame rates. Select a mode. Show the bandwidth estimate and USB 2.0 warnings. | M | M6 | 13 §7.1 |
| FR-CAP-003 | Capture frames with driver timestamps corrected to mid-exposure, with sequence numbers and drop detection. Never block the driver queue. | M | M6 | 08 §1 |
| FR-CAP-004 | Support GREY, Y16, YUYV/UYVY, NV12/I420 and MJPEG (luma-only decode). | M | M6 | 08 §2 |
| FR-CAP-005 | Enumerate **all** camera controls (type, min, max, step, default, current, menus, flags) on Linux V4L2 and Windows KS. | M | M6 | 14 §8 |
| FR-CAP-006 | Set controls live with read-back verification and per-control debounce. Show mismatches. | M | M6 | 13 §7.1 |
| FR-CAP-007 | Persist control values in the equipment profile. Re-apply them in a defined order on every device (re)open. | M | M6 | 16 §4.7 |
| FR-CAP-008 | Detect camera and microphone disconnects within 1 s. Reconnect automatically and restore settings. | M | M6 | 14 §10 |
| FR-CAP-009 | Enumerate and select audio inputs. Prefer the camera's microphone by default. | M | M6 | 09 §2 |
| FR-CAP-010 | Capture audio with per-period host timestamps. Maintain the audio clock model (residual exposed). | M | M6 | 09 §2.1 |
| FR-CAP-011 | Simulator camera and microphone devices driven by scenario files. | M | M4 | 19 §4 |
| FR-CAP-012 | Warn when the delivered fps < 95 % of the requested fps (for example because of auto-exposure priority). | M | M6 | 10 §6.2 |

## FR-DET — Vision detection
| ID | Requirement | Prio | MS | Ref |
|---|---|---|---|---|
| FR-DET-001 | D1: threshold blob with weighted sub-pixel moments (fixed/Otsu/adaptive threshold, close/open, filters). | M | M2 | 08 §4.1 |
| FR-DET-002 | D2: radial edge sampling with RANSAC and geometric circle fit, free or fixed radius. | M | M2 | 08 §4.2 |
| FR-DET-003 | D3: gradient Hough with dark-interior validation, for acquisition and validation. | M | M2 | 08 §4.3 |
| FR-DET-004 | D4: NCC disc template (optional). | C | M8 | 08 §4.4 |
| FR-DET-005 | Fusion modes `single`, `cascade` and `consensus`. Per-sample method bitmask. | M | M2 | 08 §5 |
| FR-DET-006 | Candidate scoring when several blobs qualify. | M | M2 | 08 §5 |
| FR-DET-007 | Acquire, track and re-acquire search modes with a predicted ROI. | M | M2 | 08 §3 |
| FR-DET-008 | Validity gates (confidence, radius, jump), with reasons recorded. | M | M2 | 08 §6.1 |
| FR-DET-009 | Spike suppression with one-frame look-ahead, plus the protocol retract or display delay. | M | M2 | 08 §6.2 |
| FR-DET-010 | Gap handling: polyline break, interpolation for metrics only, flags. | M | M2 | 08 §6.3 |
| FR-DET-011 | Optional client-side display smoothing (One-Euro), never applied to stored data. | S | M5 | 08 §6.5 |
| FR-DET-012 | Debug outputs on demand: overlay vectors, edge points, mask thumbnails. | M | M6 | 08 §8.2 |
| FR-DET-013 | All detection parameters adjustable live, with immediate effect. | M | M6 | 08 §11 |
| FR-DET-014 | Per-method live results (centre, radius, confidence, time) and rejection counters in Settings. | S | M6 | 13 §7.3 |

## FR-TRK — Tracking and episodes
| ID | Requirement | Prio | MS | Ref |
|---|---|---|---|---|
| FR-TRK-001 | Aiming state machine NO_TARGET / TRACKING / HOLD_LOST. | M | M2 | 08 §7 |
| FR-TRK-002 | Episode segmentation (start, end, consecutive shots). | M | M2 | 08 §7 |
| FR-TRK-003 | Store non-shot episodes ≥ `trace_min_duration_ms`. Count discarded ones. | M | M4 | 08 §7 |
| FR-TRK-004 | Record the post-shot (follow-through) window for every shot. | M | M4 | 08 §7 |
| FR-TRK-005 | Compute the tracking-quality ratio and show it in the footer. | M | M5 | 08 §6.3 |

## FR-SHOT — Shot detection
| ID | Requirement | Prio | MS | Ref |
|---|---|---|---|---|
| FR-SHOT-001 | Onset detection: high-pass, envelope, adaptive noise floor, threshold. | M | M3 | 09 §3 |
| FR-SHOT-002 | Sample-accurate onset refinement and the session-clock onset time. | M | M3 | 09 §3 |
| FR-SHOT-003 | Candidate feature extraction. | M | M3 | 09 §4 |
| FR-SHOT-004 | Gates G1–G7, configurable per fire mode, with the first failing reason recorded. | M | M3/M4 | 09 §5 |
| FR-SHOT-005 | "Learn my shot" fingerprint training and similarity scoring. | S | M7 | 09 §5.1 |
| FR-SHOT-006 | Decision timing within NFR-LAT-004. Emit `shot.created` and `shot.updated`. | M | M4 | 09 §5.2 |
| FR-SHOT-007 | Shot time = onset + A/V offset + per-fire-mode delay. | M | M3 | 09 §6.1 |
| FR-SHOT-008 | Shot position by interpolation of raw detections at the shot time. `pos_approx` and `unscored` handling. | M | M4 | 09 §7 |
| FR-SHOT-009 | Store audio snippets of candidates (configurable). | S | M4 | 09 §8 |
| FR-SHOT-010 | Sound event log with decisions, reasons and a waveform. | M | M7 | 09 §5.3 |
| FR-SHOT-011 | Promote a rejected event to a shot; reject an accepted shot. Audit entries. | M | M7 | 09 §5.3 |
| FR-SHOT-012 | What-if re-evaluation of recent events with modified thresholds. | S | M7 | 09 §5.3 |
| FR-SHOT-013 | Live audio meter: noise floor, threshold, peak-hold, candidate markers. | M | M6 | 09 §9 |
| FR-SHOT-014 | Live-fire A/V drift monitor with a re-calibration suggestion. | C | M8 | 09 §6.4 |

## FR-CAL — Calibration
| ID | Requirement | Prio | MS | Ref |
|---|---|---|---|---|
| FR-CAL-001 | Implement the complete detection → aim-point transform exactly as specified, once, in the core. | M | M1 | 10 §4 |
| FR-CAL-002 | Orientation settings, and a wizard that auto-detects sign errors. | M | M6 | 10 §3 |
| FR-CAL-003 | Image-quality assistant: sharpness, contrast, blur estimate, fps check. | S | M6 | 10 §6.2 |
| FR-CAL-004 | Scale modes locked/auto/manual. Scale-lock wizard step with a stability report. | M | M6 | 10 §4.2, §6.3 |
| FR-CAL-005 | Roll wizard (PCA of a horizontal sweep, vertical verification). | S | M6 | 10 §6.4 |
| FR-CAL-006 | A/V tap-test wizard (median/MAD, acceptance criteria). | M | M6 | 09 §6.2 |
| FR-CAL-007 | A calibration wizard chaining all steps, each also runnable individually. | M | M6 | 13 §7.5 |
| FR-CAL-008 | Optional radial lens-distortion correction. | C | M8 | 10 §4.4 |
| FR-CAL-010 | MPI zeroing with N calibration shots (excluded from results). | M | M6 | 10 §6.6 |
| FR-CAL-011 | Last-shot correction by clicking the true or desired position. | M | M5 | 10 §6.6 |
| FR-CAL-012 | Manual nudge (configurable step) and numeric zero entry. | M | M5 | 10 §6.6 |
| FR-CAL-013 | Live-fire hole detection with automatic zero updates. **Optional, off by default.** | C | M10 | 10 §6.6 |
| FR-CAL-014 | Retroactive application scope: from now, current series, whole session. Recompute and audit. | M | M6 | 10 §6.7 |
| FR-CAL-015 | Calibration profiles per equipment × range setup, with immutable versions and history. | M | M6 | 10 §8–9 |
| FR-CAL-016 | Warn when calibration is old (> 14 days), the target changed, or the scale is not locked. | S | M6 | 13 §3 |

## FR-SCO — Targets and scoring
| ID | Requirement | Prio | MS | Ref |
|---|---|---|---|---|
| FR-SCO-001 | Load and validate target definitions (built-in JSON plus custom). | M | M1 | 07 §3 |
| FR-SCO-002 | Integer scoring with outward/inward gauging in integer µm. | M | M1 | 07 §4.1 |
| FR-SCO-003 | Decimal scoring (linear and per-band models), truncated and capped. | M | M1 | 07 §4.2–4.3 |
| FR-SCO-004 | Inner-ten rules touch, shot_out and decimal_threshold. | M | M1 | 07 §4.4 |
| FR-SCO-005 | Integer and decimal totals per kind, series, phase and session (integer tenths). | M | M1 | 07 §4.5 |
| FR-SCO-006 | Projectile-diameter override per discipline or equipment (for example centre fire). | M | M1 | 07 §4 |
| FR-SCO-007 | Hit/miss evaluation for finals modes. | C | M8 | 07 §4.6 |
| FR-SCO-008 | Custom target editor with validation and live preview. Import/export. | S | M8 | 13 §7.4 |
| FR-SCO-009 | Automatic rescoring after recalibration or scoring-model change. | M | M6 | 12 §4 |
| FR-SCO-010 | Both integer and decimal values stored for every shot. Display mode per client. | M | M1 | 07 §1 |

## FR-MET — Metrics and analytics
| ID | Requirement | Prio | MS | Ref |
|---|---|---|---|---|
| FR-MET-001 | Classic per-shot metrics: T, 10.0, 10a0, S1, S2, DA, L (and the others listed in `11` §2). | M | M1/M8 | 11 §2 |
| FR-MET-002 | Configurable control time and windows. Recomputation of stored sessions. | M | M8 | 11 §2 |
| FR-MET-003 | Extended stability, release and follow-through metrics. | S | M8 | 11 §3 |
| FR-MET-004 | Group statistics (MPI, ES, MR, R50, SD x/y, minimum enclosing circle) for any scope. | M | M1 | 11 §4 |
| FR-MET-005 | Series and session aggregates (mean, SD) of every metric. Ring counts. | M | M8 | 11 §4 |
| FR-MET-006 | Correlation analysis between any two metrics: Pearson r, regression line, p-value, n. | M | M8 | 11 §5 |
| FR-MET-007 | Sequence and trend analysis (moving average, first vs second half, by phase). | S | M8 | 11 §5 |
| FR-MET-008 | Hold metrics for non-shot episodes. | S | M8 | 11 §3.4 |
| FR-MET-009 | Metric registry (key, name, unit, format, help) driving UI columns and charts without code changes. | M | M1 | 18 §5 |
| FR-MET-010 | Metrics for a brushed time window in the timeline. | S | M8 | 13 §6.2 |

## FR-SES — Sessions
| ID | Requirement | Prio | MS | Ref |
|---|---|---|---|---|
| FR-SES-001 | Sessions never start automatically. A New session dialog with presets and overrides. | M | M5 | 12 §1, 13 §4 |
| FR-SES-002 | Lifecycle CREATED / RUNNING / PAUSED / ENDED / RECOVERED (terminal). Cancel from CREATED; discard = deferred delete with confirmation and undo. | M | M4 | 12 §2 |
| FR-SES-003 | Pause rejects shots (reason `paused`) and stops the session and phase timers. | M | M4 | 12 §2 |
| FR-SES-004 | End-of-session summary. Discard with a 10 s undo toast. | M | M5 | 12 §7 |
| FR-SES-005 | Shot kinds and statuses, the `out_of_window` flag with the phase policy (flag/zero/reject), and the sighter toggle in free training. | M | M4 | 12 §1, §3.1, §4 |
| FR-SES-006 | Undo, restore and delete with audit. Display renumbering. | M | M4 | 12 §4 |
| FR-SES-007 | Series assignment and series totals. | M | M1 | 12 §4 |
| FR-SES-008 | Session title, notes, tags and conditions. | M | M7 | 16 §4.3 |
| FR-SES-009 | Crash recovery (RECOVERED status, no shot loss). | M | M4 | 14 §10 |
| FR-SES-010 | Session timer showing active time. | M | M5 | 12 §2 |
| FR-SES-011 | Change a shot's kind after the fact (audit). | S | M7 | 12 §4 |

## FR-MOD — Modes, timers and signals
| ID | Requirement | Prio | MS | Ref |
|---|---|---|---|---|
| FR-MOD-001 | Phase engine executing `oosst.preset.v1` presets, as pure functions of time. | M | M1/M7 | 12 §3 |
| FR-MOD-002 | All built-in presets of `12` §5. | M | M7 | 12 §5 |
| FR-MOD-003 | Window types `series`, `duel` and `final_series`. Policies flag, zero and reject. | M | M7 | 12 §3.2 |
| FR-MOD-004 | Signals (voice, beep, light) scheduled and synchronised across clients (±20 ms). | M | M7 | 12 §3.3 |
| FR-MOD-005 | Preset editor with validation, timeline preview and JSON import/export. | S | M7 | 12 §6 |
| FR-MOD-006 | Informative elimination-point markers in the final simulation. | C | M7 | 12 §5 |
| FR-MOD-007 | ISSF-conformity flag in summaries (pauses or modified timing). | S | M7 | 12 §7 |
| FR-MOD-008 | Per-phase target faces with an automatic target-swap break, calibration-profile switch and scale re-lock. `target_id` stored per shot. | M | M7 | 12 §3.4 |
| FR-MOD-009 | Implicit window cues, quotas and extra-shot handling for windowed phases. | M | M7 | 12 §3.2 |

## FR-UI — General UI
| ID | Requirement | Prio | MS | Ref |
|---|---|---|---|---|
| FR-UI-001 | Top bar and footer contents with warning thresholds. | M | M5 | 13 §2 |
| FR-UI-002 | Per-client view settings in localStorage. | M | M5 | 13 §1 |
| FR-UI-003 | Configurable keyboard shortcuts and a help overlay. | M | M5 | 13 §5.1 |
| FR-UI-004 | Banners and toasts (devices, calibration, storage, version mismatch). | M | M5 | 13 §2 |
| FR-UI-005 | Complete i18n catalogue for English. No hard-coded strings. | M | M5 | NFR-I18N |
| FR-UI-006 | Dark and light themes. CVD-safe palette. | S | M8 | 13 §12 |
| FR-UI-007 | Responsive layouts: laptop, tablet, phone viewer. | M | M7 | 13 §11 |

## FR-LIVE — Live (shooter) view
| ID | Requirement | Prio | MS | Ref |
|---|---|---|---|---|
| FR-LIVE-001 | Live target rendered exactly from its definition, with zoom modes. | M | M5 | 13 §5.1, §10.1 |
| FR-LIVE-002 | Incremental live trace with colour modes, explicit gaps and dashed interpolation. It persists until the next episode. Optional ghost. | M | M5 | 13 §10.2 |
| FR-LIVE-003 | Last-shot card, series strip and classic-column shot table (column choice per client). | M | M5 | 13 §5.1, §5.3 |
| FR-LIVE-004 | Distance mode for reading from the shooting position. | M | M5 | 13 §5.1 |
| FR-LIVE-005 | Phase and timer display with signals. | M | M7 | 13 §5.1 |
| FR-LIVE-006 | Controls: pause/resume, undo, end, next phase, sighter toggle. | M | M5 | 13 §5.1 |
| FR-LIVE-007 | Calibration nudge pad. | M | M5 | 13 §5.1 |
| FR-LIVE-008 | On-target glow and running aiming-time counter. | S | M5 | 13 §5.1 |
| FR-LIVE-009 | Quick replay of the last shot (overlay). | S | M8 | 13 §5.1 |

## FR-COACH — Coach view
| ID | Requirement | Prio | MS | Ref |
|---|---|---|---|---|
| FR-COACH-001 | Configurable panel grid with Tablet and Wide presets, saved per client. | M | M7 | 13 §5.2 |
| FR-COACH-002 | Camera preview with vector overlays and debug modes, streamed only while visible. | M | M7 | 13 §5.2 |
| FR-COACH-003 | Composite with scopes and overlays (MPI, enclosing circle, ES, R50). | M | M5 | 13 §5.2 |
| FR-COACH-004 | Live distance and speed graphs for the current episode. | S | M7 | 13 §5.2 |
| FR-COACH-005 | Notes and quick tags on shots or times. | M | M7 | 13 §5.2 |
| FR-COACH-006 | Sound event log panel with promote and reject. | M | M7 | 13 §5.2 |
| FR-COACH-007 | Shot detail drawer. | M | M7 | 13 §5.2 |
| FR-COACH-008 | Calibration panel, including last-shot click correction with scope. | M | M7 | 13 §5.2 |

## FR-REP — Replay and analysis
| ID | Requirement | Prio | MS | Ref |
|---|---|---|---|---|
| FR-REP-001 | Session selection: locked to the running session by default, with a browse switch; otherwise any session. | M | M5 | 13 §6 |
| FR-REP-002 | Shot replay: ghost plus progressive trace, transport (±sample, ±100 ms, jump to shot), speeds 0.1–4×, loop window, colour modes. | M | M5 | 13 §6.1 |
| FR-REP-003 | Synchronised timeline lanes (distance, X/Y, speed, audio) with zoom, pan and brush. | M | M8 | 13 §6.2 |
| FR-REP-004 | Overlay comparison of up to 10 shot traces aligned at the shot time. | S | M8 | 13 §6.1 |
| FR-REP-005 | Non-shot episode list and replay. | S | M8 | 13 §6.1 |
| FR-REP-006 | Group and statistics tabs, with charts and correlation scatter. | M | M8 | 13 §6.3 |
| FR-REP-007 | Exports from Replay (CSV, PNG/SVG, PDF, `.oosst`). | M | M8 | 13 §6.3 |

## FR-HIST — History and progress
| ID | Requirement | Prio | MS | Ref |
|---|---|---|---|---|
| FR-HIST-001 | Per-shooter session list with filters (discipline, mode, date). | M | M8 | 13 §3 |
| FR-HIST-002 | Progress charts: score average per session, week or month; metric trends. | M | M8 | 11 §6 |
| FR-HIST-003 | Personal bests per discipline and preset. | S | M8 | 11 §6 |
| FR-HIST-004 | Training-volume calendar (shots per day). | C | M8 | 11 §6 |
| FR-HIST-005 | Side-by-side comparison of two sessions. | S | M8 | 11 §6 |

## FR-SET — Settings
| ID | Requirement | Prio | MS | Ref |
|---|---|---|---|---|
| FR-SET-001 | Settings UI validated by the served JSON Schema. Every key wired (coverage test). | M | M5–M9 | 14 §6, 19 §6 |
| FR-SET-002 | Camera page with dynamic controls (slider + number + min/max/default/current + reset). | M | M6 | 13 §7.1 |
| FR-SET-003 | Microphone page (meter, thresholds, gates, fingerprint, event log, A/V). | M | M6 | 13 §7.2 |
| FR-SET-004 | Detection page (methods, fusion, parameters, debug preview, stats). | M | M6 | 13 §7.3 |
| FR-SET-005 | Calibration page (profiles, versions, wizard, manual edit). | M | M6 | 13 §7.4 |
| FR-SET-006 | Scoring, metrics, trace and display pages. | M | M8 | 13 §7.4 |
| FR-SET-007 | Profiles, targets and presets management pages. | M | M7–M8 | 13 §7.4 |
| FR-SET-008 | Network page (LAN, URL/QR, pairing, clients, revoke, HTTPS). | M | M7 | 17 §2 |
| FR-SET-009 | Data page (location, backups, export/import, delete). | M | M8 | 16 §7–8 |
| FR-SET-010 | About and diagnostics (versions, licences, log level, bundle, latency test). | S | M9 | 14 §11 |
| FR-SET-011 | Settings import/export as JSON, validated. | M | M8 | 16 §7 |
| FR-SET-012 | Show each setting's effective value and source layer. | S | M8 | 14 §6 |

## FR-PRO — Profiles
| ID | Requirement | Prio | MS | Ref |
|---|---|---|---|---|
| FR-PRO-001 | Shooter profiles (create, edit, archive). | M | M5 | 16 §4.1 |
| FR-PRO-002 | Equipment profiles (camera, detection, audio, fingerprints, projectile override). | M | M6 | 16 §4.1 |
| FR-PRO-003 | Readiness checklist on Home (camera, mic, calibration, disk). | S | M6 | 13 §3 |

## FR-NET — Network and multi-client
| ID | Requirement | Prio | MS | Ref |
|---|---|---|---|---|
| FR-NET-001 | Local-only binding by default. LAN access toggle. | M | M7 | 17 §1 |
| FR-NET-002 | WebSocket protocol with per-client sequence-numbered channels, replay buffers and explicit gaps. | M | M4 | 17 §3 |
| FR-NET-003 | Pairing with PIN or QR code. The owner chooses the role (coach/viewer). PIN attempt limit and rate limiting. Owner is never granted remotely. | M | M7 | 17 §2 |
| FR-NET-009 | `Origin` check on WebSocket upgrades and state-changing requests; `Host` header validation (DNS-rebinding protection). | M | M4 | 14 §9 |
| FR-NET-004 | mDNS advertisement. LAN URL and QR code display. | S | M7 | 17 §1 |
| FR-NET-005 | Client–station clock sync (ping/pong). End-to-end latency reporting (`client.perf`). | M | M5 | 17 §3.8 |
| FR-NET-006 | List and revoke paired clients. | M | M7 | 17 §4.8 |
| FR-NET-007 | Optional self-signed HTTPS. | C | M9 | 17 §1 |
| FR-NET-008 | REST API per `17` §4. | M | M4–M8 | 17 §4 |

## FR-DATA — Data, export and import
| ID | Requirement | Prio | MS | Ref |
|---|---|---|---|---|
| FR-DATA-001 | SQLite library with versioned schema and tested migrations. | M | M4 | 16 §4 |
| FR-DATA-002 | Continuous persistence: shots immediately, streams ≤ 1 s. | M | M4 | 16 §1 |
| FR-DATA-003 | Stream kinds `aim.v1`, `audio.env.v1` and `sys.perf.v1` stored in chunks. | M | M4 | 16 §5 |
| FR-DATA-004 | Exports: `.oosst`, CSV (shots, trace), JSON, PDF report, PNG/SVG. | M | M8 | 16 §7 |
| FR-DATA-005 | Import `.oosst` with conflict handling (transactional). | M | M8 | 16 §7 |
| FR-DATA-006 | Automatic daily backups (7 kept). Restore. | S | M9 | 16 §8 |
| FR-DATA-007 | Recompute job for derived data, with a version stamp. | M | M6 | 16 §6 |
| FR-DATA-008 | Diagnostics bundle export. | S | M9 | 14 §11 |
| FR-DATA-009 | `record-raw` and `replay` tools for datasets. | M | M6 | 19 §3 |

## FR-TOOL — Tools
| ID | Requirement | Prio | MS | Ref |
|---|---|---|---|---|
| FR-TOOL-001 | Target print: scaled PDF/SVG, verification ruler, tiling, paper sizes. | M | M8 | 13 §9 |
| FR-TOOL-002 | Target height calculator. | M | M8 | 10 §7 |
| FR-TOOL-003 | Distance scaling calculator. | M | M8 | 13 §9 |
| FR-TOOL-004 | Lens/FOV calculator. | S | M8 | 06 §3 |
| FR-TOOL-005 | Latency test mode. | S | M9 | 19 §7 |

## FR-SIM — Simulator
| ID | Requirement | Prio | MS | Ref |
|---|---|---|---|---|
| FR-SIM-001 | Scenario-driven simulator: trajectory model, frame and audio synthesis, events and faults. | M | M4 | 19 §4 |
| FR-SIM-002 | Ground-truth export for tests. | M | M4 | 19 §4 |
| FR-SIM-003 | Dev-mode simulator controls in the UI (trigger shot, inject noise, disconnect). | S | M5 | 17 §3.7 |

## FR-EXT — Extensibility
| ID | Requirement | Prio | MS | Ref |
|---|---|---|---|---|
| FR-EXT-001 | Stream-kind registry including the reserved future kinds, with encode/decode tests. | M | M1 | 18 §1 |
| FR-EXT-002 | Source-adapter interface used by all inputs (camera, audio, simulator). | M | M4 | 18 §2 |
| FR-EXT-003 | Analyzer registry; all metrics implemented as analyzers. | M | M1 | 18 §5 |
| FR-EXT-004 | Generic timeline-lane component able to plot any numeric stream. | M | M8 | 18 §1 |
| FR-EXT-005 | Reserved protocol channel codes and the `sensor.announce` message schema (not implemented in v1). | M | M4 | 17 §3.5 |
| FR-EXT-006 | Device-manager UI pattern shared by camera, microphone and future sensors. | M | M6 | 18 §7 |

---

*Analysis-feature requirements are listed in `03-analysis-feature-set.md`. Each analysis feature maps to one or more of the ids above, or to an additional id FR-PAR-xxx defined there.*
