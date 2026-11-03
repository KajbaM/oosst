# 21 — Open Questions and Assumptions

These items are **not yet decided** or **not verified**. For each, the spec defines a documented default, and the implementation must keep the item **configurable**. When an item is resolved, update this file and the affected documents, and note the decision in the change.

**Status values:** **Open** (needs a decision), **Verify** (decided by default; must be validated with data or sources), **Later** (deliberately deferred).

## 1. Decisions needed from the project owner

| ID | Question | Default in spec | Status |
|---|---|---|---|
| Q-LIC-1 | Which licence? | None chosen. Recommendation: **MIT OR Apache-2.0** (dual, common in Rust) for maximum reuse, or GPL-3.0/AGPL-3.0 to keep derivatives open. Must be decided before the first public commit. | Open |
| Q-UX-1 | Visual design direction | Tokens and guidelines in `13` §12; to be refined with real screens | Open |
| Q-UX-2 | Default trace colour preset | "OOSST default" (user brief: blue from −0.25 s, red 0…+1 s, magenta after). Alternative: "SCATT classic" (blue from −0.2 s, red after). | Verify |
| Q-MET-1 | DA definition default | `center_to_shot` (user brief and SCATT Expert wording); `aap_to_shot` is always available as `aap_dev` | Verify with coaches |
| Q-MET-2 | Centre of the "absolute ten" (10a0) | `mpi_session` (recomputed as shots are added) | Verify |
| Q-MET-3 | Aiming-zone start for T | `card` (SCATT: "from entering the target") | Verify |
| Q-MET-4 | Speed (S1/S2) smoothing | 20 ms centred moving average. Absolute values differ slightly from SCATT; see §3 validation. | Verify |
| Q-SEN-1 | First sensor | Standard BLE Heart Rate: Garmin Venu 4 broadcast (BPM only) **and** chest straps. Polar H10 recommended for RR/cardiac phase. | Later (M11) |
| Q-PLAT-1 | macOS support | Not a release target. The core and UI are portable; adapters would be needed (AVFoundation, CoreAudio). | Later |
| Q-I18N-1 | When to add Slovenian | After v1.0 (M15) | Later |
| Q-DATA-1 | Record short debug video clips around shots | Off by default (attachment kind `preview_clip`) | Verify |
| Q-DATA-2 | Field types and units of `sys.perf.v1` (`16` §5.3 listed names only) | `t`, `drop` (cumulative dropped frames) unsigned integers; other fields float32: fps, CPU percent of one core, latency ms, temperature °C | Verify |
| Q-DATA-3 | Chunk closing rule and uniform time base (`16` §5.1–§5.2) | Close before the first record ≥ `storage.chunk_target_ms` after `t0_us`, or at 512 records for irregular/CBOR kinds. Uniform chunk `t0_us` = exact time of its first record; decoded times are boundary-independent only for integer periods (500 Hz, 250 Hz …); other rates may differ by ±0.5 µs between chunkings | Verify |

## 2. Rules and data to verify

| ID | Question | Default in spec | Status |
|---|---|---|---|
| Q-SCO-1 | How ESTs subdivide the 10 ring into decimals on **25 m targets**, where S10 ≠ ring width | `decimal.model = linear` (10.9 for d ≤ 5.3 mm precision, ≤ 16.8 mm rapid fire). Pistol qualification uses integers, so impact is limited. | Verify (ISSF paper-scoring annex / EST vendor) |
| Q-SCO-2 | Inner-ten mechanism for 50 m Rifle (5 mm ring) and the exact AP mechanism | `touch`: AP d ≤ 4.75 mm, 50 m rifle d ≤ 5.3 mm (inferred) | Verify |
| Q-SCO-3 | Target face used in the 25 m Pistol rapid (duel) stage | **Resolved:** the rapid-fire face. Rule 6.3.4.4: "for the 25m Rapid-Fire Pistol event and the Rapid-Fire stages of the 25m Centre Fire and 25m Pistol events". Precision series are 240 s (rule 8.7.6.4); preparation is 3 min (rule 8.7.6.1). | Decided |
| Q-SCO-4 | Official gauge diameters | Equal to the nominal calibre (4.5 mm air, 5.6 mm .22); centre fire per equipment | Verify |
| Q-MOD-1 | Finals: simulate eliminations? | Informative elimination markers only (no opponents). Future: reference-score ladders. | Later |
| Q-MOD-2 | 10 m qualification display series size | 10 (display convention, not an ISSF rule) | Decided |
| Q-MOD-3 | 25 m Rapid Fire uses 5 targets; OOSST uses one | Single-target simplification. Future option: **multi-target strip detection** (5 discs; the nearest disc becomes the active target), also useful for static biathlon. | Later |
| Q-SES-1 | The preset's `pause_stops_timer` and the setting `session.pause_stops_timer` both exist. Which wins? | The session engine (`oosst_core::session`) uses **preset AND setting**: either one set to `false` lets the phase timers run during a pause. Both default to `true`, so pausing stops the timers unless someone opts out explicitly. | Verify |
| Q-SES-2 | Rejection reasons outside the documented cases | A shot decision in CREATED, ENDED or another terminal state is rejected with `no_session`. During a target-swap break, or after the last phase when `auto_end` is false, it is rejected with `phase_closed`. This extends `phase_closed` (docs/09 §5.3) to phases that cannot accept shots. | Verify |
| Q-SES-3 | Is a late shot decision classified when it is fired or when it arrives? | Classified at **`t_shot`**: phase, window, kind and target are those active at the shot time. This covers the window that closed while the decision was pending (≤ 150 ms, NFR-LAT-004). A shot is rejected with `paused` if the session is paused when the decision arrives, or if `t_shot` falls inside a pause interval. | Verify |
| Q-MOD-4 | Do out-of-window shots count towards a phase quota (`max_shots` or the window sum)? | In **windowed phases, only in-window shots count**. Flagged or zeroed extra shots do not complete the phase early. In phases without windows, every non-deleted shot of the phase counts, including `unscored` ones. | Verify |
| Q-MOD-5 | Some windowed phases have an `end_when` without `time` (`issf_10m_final`: `["shots"]`; `drill_duel_cycles`: `["shots","manual"]`). They would never end if the shooter misses a shot. | A windowed phase **always ends when its window schedule completes** (reason `schedule_complete`), whatever its `end_when` lists. No further window can open after that point. | Verify |
| Q-MOD-6 | Count-based series in a free phase when the sighter toggle mixes kinds | `n` in `series_index = floor((n−1)/series_size)+1` counts the non-deleted shots of the **same phase run and the same kind**, so sighters form their own series. | Verify |
| Q-MOD-7 | What do the final's `elimination_after_shots` count? | **Session-wide** non-deleted match shots. For example, 12 means 10 competition-stage shots plus 2 elimination-stage shots, even though the list is defined on the elimination phase. Flagged out-of-window match shots count as well. | Verify |
| Q-MOD-8 | When are `session.phase.next` and `timer.skip` allowed? | `session.phase.next` is allowed only if the active phase's `end_when` lists `manual`. `session.end` is always available. `timer.skip` ends a target-swap break, ends a dry phase (`accept_shots: false` without windows), or jumps the phase clock to the next series start inside a between-series gap. Any other use is an error. A skip of a dry phase or a gap marks the session not ISSF-conform (`wait_skipped`). | Verify |
| Q-MOD-9 | Duel cues at the end of a series | In addition to the per-cycle cues (light red when hidden, light green when visible), the engine emits **light red when the last visible period of a series ends** (the target turns away). | Verify |
| Q-MOD-10 | The preset schema allows unknown properties | The Rust loader **rejects unknown fields**, because A10 forbids settings that are silently ignored. A typo such as `series_sise` becomes a parse error. Proposal: add `additionalProperties: false` to `preset.v1.schema.json`. | Open |
| Q-MOD-11 | Semantic preset rules beyond docs/12 §3.2 and §6 | The validator also rejects: `max_shots` without `shots` in `end_when`; `duration_s` without `time`; `time` without `duration_s` or windows; `shots` without a positive quota or without `accept_shots`; `max_shots` larger than the window capacity; `phase_start` offsets < 0 and `phase_end` offsets > 0; countdown signals without a known phase end; window or series signals in phases without windows. All 14 bundled presets pass. | Verify |
| Q-MOD-12 | Initial session target, and random-duration seeding | The initial target is the first phase's `target_id` if it is set, otherwise the target from `session.new`. Phases without `target_id` use the initial target. Random durations come from ChaCha8 seeded with a `u64` session seed, with one stream per plan step. The station derives the seed from `(session_id, "preset")` (docs/14 §1) and persists it with `session.new`. Every drawn schedule is also emitted as `ScheduleResolved`. | Verify |
| Q-PAR-1 | Meaning and units of SCATT's "F coefficient" (default 12) | Not used by default. `shot.velocity_lead_ms` = 0. | Open |
| Q-PAR-2 | Importing SCATT session files (for example elite shooters' public archive) | Not supported: the format is undocumented. Re-evaluate if SCATT offers a documented export. | Later |
| Q-CAL-1 | Roll wizard details (`10` §6.4): is the vertical-sweep check made before or after roll correction, and how is φ folded? | The vertical sweep is checked **after** applying R(−φ): its principal axis must be within 90° ± 5°. The horizontal axis angle (an axis, so modulo 180°) is folded modulo 90° into (−45°, 45°], so larger mount rotations are handled by `orientation.rotate`. | Verify |
| Q-CAL-2 | Median of an even number of tap deltas (`09` §6.2) in integer µs | Midpoint of the two middle values, rounded toward −∞ to whole µs; MAD is unscaled (no 1.4826 factor), as in appendix B C3. | Verify |
| Q-SHOT-3 | Shot-position edge rules (`09` §7) not fixed by the spec | Both limits are inclusive (`t_b − t_a ≤ gap_break`, distance ≤ `interp_max`). A tie for the nearest sample picks the earlier one. `auto` limits use the measured frame period and truncate to whole µs; the `auto` interp max is not clamped to the 0–200 ms range of an explicit value. | Verify |
| Q-TRK-1 | Jump gate when there is no recent prediction (`08` §3, §6.1) | The jump gate applies only in track mode (a valid sample within `acquire_after_ms`), including the same-frame full-frame re-acquire, with Δt = time since the last valid sample. In acquire mode there is no jump gate and the Kalman predictor restarts at the acquired detection. Without a known scale (`px_per_mm`) the `v_max` term is omitted and only `gate.jump_px` applies; `SCALE_UNLOCKED` is set whenever the scale mode is not `locked`, and the radius gate then does not apply. A sample failing several gates carries every failing reason bit. | Verify |
| Q-TRK-2 | Spike look-ahead details (`08` §6.2) | The neighbour test uses the midpoint rule of the revised §6.2. k−1 must be the immediately preceding processed frame and valid; k+1 is the next frame's top candidate that passes the confidence and radius gates (its jump gate is evaluated after the decision, against the predictor rolled back to before k). A spike is flagged `SPIKE` + `REJECTED` without `REJ_*` bits and counted separately. J uses the steps between adjacent confirmed valid samples in the 0.5 s before k (upper median for an even count; J = 3 px with no history). Only valid samples are held; rejected samples are released at once when nothing is held. | Verify |
| Q-TRK-3 | Episode start/end details (`08` §7) | The `Started` event is emitted on entering TRACKING; the episode start is the first of the `acq_frames` consecutive valid samples. The episode end time is the last valid sample. Time-driven transitions are evaluated at every released sample (valid or not), with strict `>` (a gap equal to `gap_break_ms` does not break). After an external end (post-shot window, pause, session end) the machine returns to NO_TARGET and a new episode needs `acq_frames` valid samples again; the canvas-exit hold (`trace.outside_hold_ms`) stays the station's rule. | Verify |
| Q-TRK-4 | Frame timestamp and sequence anomalies (`08` §1) | A timestamp ≤ the previous (repaired) one is non-monotonic and becomes previous + nominal frame period (`TS_REPAIRED`). A sequence number that does not increase is counted (`seq_anomalies`) but the frame is processed. The same-frame re-acquire always runs on a track failure (the pure core has no time budget clock); full-frame downscaling is left to the acquisition detector (D3 runs ×2 internally), the tracker does not downscale. | Verify |
| Q-TRK-5 | What "filled by linear interpolation" fills (`08` §6.3) | Metric fills replace the existing non-valid frame samples between two valid samples whose span is ≤ `interp_max` (inclusive); frames dropped before processing are not synthesised. Fills carry `INTERPOLATED` and are not `VALID`. | Verify |
| Q-DET-1 | D1 sub-pixel weights (`08` §4.1 step 7): the spec's median levels and "bounding box + 2 px" leave a bias under a linear illumination gradient and white features open after closing | Holes of the selected blob are filled; I_bg and I_fg are robust planes (median/MAD gate, then a 3-rms trimmed least-squares refit) over the annulus and the inner disk, sampled to ~1500 px; pixels > 3 px inside the filled blob weigh 1, pixels ≤ 3 px outside it get fractional weights. Synthetic §10 cases give ≤ 0.01 px RMS. A larger margin may be needed for strong defocus (σ > 1.5 px). | Verify with real frames |
| Q-DET-2 | D1 confidence factors the spec leaves open: circularity_score and the border-touch penalty | circularity_score = min(1, 4πA/P²) (Kulpa perimeter); border blobs are exempt from the circularity **and** eccentricity filters and their confidence is × 0.5 | Verify |
| Q-DET-3 | Proximity score without `r_expected` (`08` §5) | Use the candidate's own radius as the distance scale | Verify |
| Q-DET-4 | `d1.threshold_mode = adaptive` without a locked scale (box side `2·r_expected` is undefined) | Fall back to Otsu with hysteresis | Verify |
| Q-DET-5 | Y16 bit depth when the camera does not report it (`08` §2) | 10 bits (`luma::Y16_DEFAULT_BITS`); values above the declared depth saturate at 255. Not a user setting yet. | Verify with Y16 cameras |
| Q-DET-6 | Otsu fails in full-frame acquisition under uneven light when the disk is a tiny fraction of the histogram (it splits the paper) | If no D1 candidate with confidence > 0 results, retry once with Otsu of the darker class; the hysteresis state still follows the plain Otsu value | Verify with real frames |

## 3. Technical assumptions to validate early (M6)

| ID | Item | Plan |
|---|---|---|
| Q-HW-1 | Which UVC formats the user's camera offers (GREY? MJPEG at 100 fps?) | Run the station's device report (or `v4l2-ctl --list-formats-ext` / the Windows device query). This only affects the feasibility of the experimental browser-only mode. |
| Q-HW-2 | Windows KS controls for cheap UVC modules: are `IAMCameraControl` and `IAMVideoProcAmp` both present? | Device report on the reference camera. If a control is missing, the UI shows it as unavailable. |
| Q-SHOT-1 | Default per-fire-mode shot delay of 0 ms | Validate with live-fire hole detection (M10) and the tap test: look for a systematic offset between the click and the impact at high wobble speeds. |
| Q-SHOT-2 | Audio default thresholds (−30 dBFS, 20 dB SNR, 1 kHz high-pass) | Tune with recorded snippet corpora (dry, air, .22, neighbours, handling). |
| Q-VAL-1 | **Cross-validation against SCATT.** The user has access to SCATT. | If feasible, mount both sensors and shoot a session recorded by both systems (or compare metric distributions over comparable sessions). Calibrate the conventions for T, S1/S2 smoothing, 10a0 and DA, and record the findings here. |
| Q-PERF-1 | WASM core performance in browsers (for the later browser-only mode) | Benchmark core-wasm vision on the reference laptop in Chrome, Edge and Firefox at M2. |
| Q-NET-1 | Coach devices over plain LAN HTTP | No secure-context APIs are needed for viewing or control. HTTPS stays optional (needed only for a future browser sensor bridge). |

## 4. Assumptions

| ID | Assumption |
|---|---|
| A-01 | One target is in the camera's field of view, and its black aiming disc is visible while aiming. |
| A-02 | The camera is rigidly mounted to the gun, with no relative motion. |
| A-03 | The target plane is perpendicular to the line of sight (small angles; perspective is ignored). |
| A-04 | The station runs on a 4-core-class laptop or PC (Windows 10/11 or Linux). The local UI uses a Chromium-based browser (other browsers work for viewing). |
| A-05 | One shooter per station. Multiple stations come later. |
| A-06 | The microphone is on or near the gun, so the user's own shots are clearly louder than neighbours'. |
| A-07 | Practice distances are 2.5–50 m with adequate, preferably flicker-free, lighting. |
| A-08 | In dry fire, the click marks the shot moment. |
| A-09 | The reference rules are the ISSF Rule Book, Edition 2025 (effective 19 October 2026). Rule changes are handled by updating the data files (targets, presets), not code. |
| A-10 | No internet connection is required for any function. |
