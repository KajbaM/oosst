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
| Q-PAR-1 | Meaning and units of SCATT's "F coefficient" (default 12) | Not used by default. `shot.velocity_lead_ms` = 0. | Open |
| Q-PAR-2 | Importing SCATT session files (for example elite shooters' public archive) | Not supported: the format is undocumented. Re-evaluate if SCATT offers a documented export. | Later |
| Q-CAL-1 | Roll wizard details (`10` §6.4): is the vertical-sweep check made before or after roll correction, and how is φ folded? | The vertical sweep is checked **after** applying R(−φ): its principal axis must be within 90° ± 5°. The horizontal axis angle (an axis, so modulo 180°) is folded modulo 90° into (−45°, 45°], so larger mount rotations are handled by `orientation.rotate`. | Verify |
| Q-CAL-2 | Median of an even number of tap deltas (`09` §6.2) in integer µs | Midpoint of the two middle values, rounded toward −∞ to whole µs; MAD is unscaled (no 1.4826 factor), as in appendix B C3. | Verify |
| Q-SHOT-3 | Shot-position edge rules (`09` §7) not fixed by the spec | Both limits are inclusive (`t_b − t_a ≤ gap_break`, distance ≤ `interp_max`). A tie for the nearest sample picks the earlier one. `auto` limits use the measured frame period and truncate to whole µs; the `auto` interp max is not clamped to the 0–200 ms range of an explicit value. | Verify |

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

## 5. Detector implementation defaults (M2)

Details of `08` §4.2–§5 that the spec leaves open. Each is a named constant in `oosst-core::vision` (`d2.rs`, `d3.rs`, `fusion.rs`), next to the `d2.*`/`d3.*`/`detector.*` settings it refines. Coordinates are raw image coordinates (`10` §2: the centre of pixel (x, y) is (x, y)).

| ID | Item | Default | Status |
|---|---|---|---|
| A-DET-1 | D2 edge choice per ray (`08` §4.2 step 3): "largest magnitude nearest to r0" and inner-edge rejection | The profile derivative is a derivative-of-Gaussian (σ = 1.5 px, ±3σ) of the 0.5 px bilinear profile; the gradient peak is refined by parabolic interpolation. Peaks closer than a valley of 50 % of the smaller one are merged (noise splits). A peak is an **outer-edge candidate** only if the light side stays light: 25th percentile of the profile over max(4 px, 0.25·r0) beyond a 1.5 px guard, minus the dark-side median over max(2 px, 0.08·r0), is ≥ max(`d2.min_gradient`, 0.6 × the ray's best step). White ring lines and pellet holes turn dark again and fail this. The strongest outer-edge candidate (ties: nearest r0) is the edge; the 70 % / 0.15·r0 ambiguity rule is applied among outer-edge candidates only. Rays are truncated at ROI ∩ frame rather than discarded; a ray with no evaluable edge after truncation counts as `out_of_bounds`. | Verify on real frames (M6) |
| A-DET-2 | D2 fit and quality details (`08` §4.2 steps 4–6) | RANSAC uses a fixed ChaCha8 seed; free-radius hypotheses outside the search band are discarded; fixed-radius hypotheses are 2-point circles of radius r_expected (centre nearer the initial estimate). Taubin + 3 Gauss–Newton iterations are repeated for 2 inlier re-selection rounds. `inlier_fraction` = inliers / accepted edge points (not rays cast), so a partial disk is penalised once, through coverage. A second pass re-casts the rays from the first fit when it moved the centre by more than max(1 px, 0.1·r0). `d2.fixed_radius = on` without `r_expected` falls back to a free radius. The initial radius is `Hints::initial.r`, or `r_expected` with only a prediction. | Verify |
| A-DET-3 | D3 units and thresholds (`08` §4.3) | D3 downscales its ROI internally by `tracking.acquire_downscale` (box mean). `d3.min_gradient` is the Sobel magnitude in grey levels per pixel of that downscaled image. Radius range: `d1.r_min_px`…`d1.r_max_px` without a scale, r_expected ± 25 % with one. "Normalised votes" = angular support: the fraction of 5° bins holding an outward-facing edge pixel (gradient within 30° of radial) within ±1 radius bin; minimum 0.3. Interior median over d ≤ 0.9r. Confidence = support × clamp(contrast/60, 0, 1). A larger concentric radius whose score is ≥ 0.9 × the best wins (outer disk edge, not an inner ring line). The centre and radius are refined by a gradient-magnitude-weighted Taubin fit of the supporting edge pixels (±1.5 downscaled px, 3 rounds). | Verify |
| A-DET-4 | Fusion details (`08` §5) | Cascade: the initial estimate comes from D1, else D3 (D4 is not used as an initial estimate); "reduced confidence" when D2 is not valid = × 0.5; the bitmask of a refined result is initial method \| D2 (e.g. D1\|D2). Without a configured D2 the initial estimate is output unchanged. Consensus: D2 refines the best other result (or `Hints::initial`); the median centre is component-wise (mean of the middle two for an even count); fused radius and confidence are inverse-variance weighted means; D2's variance is floored at 1e-4 px² (1 px² when it reports no residual); if no candidate is within τ (two far-apart results), the lowest-variance one is output alone with halved confidence. The fused `Candidate.method` is the lowest-variance agreeing method and `Quality::methods` carries the bitmask. | Verify |
