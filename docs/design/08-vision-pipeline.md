# 08 — Vision Pipeline (Capture → Detection → Aim Samples)

This document specifies how camera frames become **aim samples**: time-stamped, calibrated aim-point positions. It covers acquisition, detection methods, fusion, sub-pixel refinement, temporal gating and filtering, and the aiming-state machine. Coordinate transforms are defined in `10-coordinates-and-calibration.md`.

Design goals, from the user requirements and the lessons in `02-legacy-analysis-and-lessons.md`:
- **Clean live trace.** No spikes, no lag, no missing pieces.
- **Selectable detection methods with fusion.** The user explicitly wants to keep this.
- **Sub-pixel accuracy and a deterministic implementation.** The same input gives the same output on every platform, including WASM.
- **≤ 2 ms per frame** at 640×480, so the pipeline sustains 100–250 fps.

---

## 1. Frame contract

Every frame delivered by a camera adapter (`14-system-architecture.md`) has:

| Field | Type | Meaning |
|---|---|---|
| `seq` | u64 | Frame number in the capture run. It starts with the driver sequence number of the first frame and always increases. Gaps mean dropped frames. *Implementation (2026-12-23, FR-CAP-003):* a driver number that does not increase gives the next frame number and counts in `driver_sequence_anomalies`. Each start of a capture is a new run, so a reader never compares numbers of two runs. |
| `t_arrival_us` | i64 | Host time when the adapter dequeued the frame (session clock). Used for the arrival-latency figure (NFR-LAT-001). |
| `t_capture_us` | i64 | **Mid-exposure time** on the session clock. It is computed from the driver timestamp: V4L2 buffer timestamp (CLOCK_MONOTONIC) or Media Foundation sample time (QPC). The adapter corrects to mid-exposure when the driver reports start-of-frame or end-of-frame and the exposure time is known. |
| `width`, `height`, `stride` | u32 | Frame geometry |
| `format` | enum | GREY8, Y16, YUYV, UYVY, NV12, I420, MJPEG |
| `luma` | u8 plane | 8-bit luminance plane (§2). For uncompressed formats the camera adapter extracts it. For MJPEG the adapter passes the compressed bytes and the vision worker decodes the luma, so the capture thread stays minimal. |
| `exposure_us` | u32? | Current exposure time if known |

Rules:
- The adapter must **never block** the driver queue. The driver has `camera.buffer_count` buffers (default 4). The frame queue of the station has two places more, so a burst of all buffers loses no frame (FR-CAP-003). If processing falls behind, the **oldest unprocessed** frame is dropped and counted (`backpressure_drops`). Lag must never accumulate.
- Timestamps must be monotonic. A non-monotonic timestamp is replaced by `prev + nominal_period`, and the frame is flagged `ts_repaired`. After two repairs in a row, frame times that increase show that an earlier time was too late. Then the step is half a nominal period, until the sample times are the frame times again. Thus one wrong time does not delay all later samples.
- The V4L2 adapter uses the buffer timestamp only when its clock flag is `V4L2_BUF_FLAG_TIMESTAMP_MONOTONIC` and it is at most 1 s before the arrival. The source flag (`TSTAMP_SRC_SOE` or `TSTAMP_SRC_EOF`) and the exposure read-back (`exposure_time_absolute`, read at most once per second) give the mid-exposure correction.
- If the driver gives no usable timestamp, the frame time is `t_arrival_us`. The frame gets the timestamp-fallback flag, and the diagnostics count it (`timestamp_fallbacks`). If the exposure time is not known, the frame time is the uncorrected driver time, and the diagnostics count it (`exposure_unknown`).

## 2. Luma extraction

| Format | Extraction |
|---|---|
| GREY8 | Use the plane directly |
| Y16 | `y8 = y16 >> (bits − 8)`, where bits is the setting `camera.y16_bits` (default 10 → shift 2). Values above the declared depth saturate at 255. |
| YUYV / UYVY | Take every Y byte (stride 2) |
| NV12 / I420 | Use the Y plane |
| MJPEG | Decode **luma only**, with the library zune-jpeg, into the reused frame buffer. Budget ≤ 1.5 ms at 640×480 (p50 0.67 ms, 2026-12-27). See the checks below. |

**Damaged MJPEG frames** (FR-CAP-004; `oosst-codec`, `mjpeg.rs` and `jpeg_scan.rs`). A frame can lose data on the way from the camera, for example one USB packet. The blocks after the loss are then at a wrong position, or the decoder fills the missing rows with grey. In a test (2026-12-26), about 4 % of the frames with a lost packet moved the aim point by more than 0.3 mm. So the station refuses a frame with missing image data:
- The strict mode of the decoder finds a loss before the end marker. One decode is sufficient for a usual frame. In a test with 640 complete frames and 160 000 random losses of 180 to 3060 bytes, the station refused no complete frame and accepted no loss (`mjpeg-one-decode`, 2026-12-27).
- A frame with restart markers (`DRI`) needs a different check, because the decoder continues at the next marker after a loss. `jpeg_scan.rs` reads the Huffman codes of each restart interval without the calculation of pixels, and counts the blocks. The scan takes about 40 % of the decode time.
- A frame without an end marker, which some cameras send, gets the same scan. A frame that the strict mode refuses gets it too, because the strict mode also refuses a few complete frames. Unusual headers and padding are accepted.
- The driver can also mark a damaged frame (`V4L2_BUF_FLAG_ERROR`, `MFSampleExtension_FrameCorruption`).
- A frame with one scan for each component, and a progressive frame, have only the check of the decoder. One wrong byte that keeps the number of blocks is not visible.

The performance counter `decode_errors` counts the refused frames. The station measures the part of the damaged frames in each 5 s (FR-CAP-013, `oosst_core::devices::damage`). The warning starts at 5 % and ends below 2 %.

Colour cameras are supported through the same path: only luma is used.

## 3. Search strategy

The detector works in one of three modes:

| Mode | When | Search area |
|---|---|---|
| **Acquire** | No valid detection in the last `acquire_after_ms` (default 100 ms) | Full frame, in two steps (see below) |
| **Track** | Recent valid detection | ROI = square centred on the predicted centre, with side `roi_factor × r_expected × 2`. Default `roi_factor` = 2.0 (ROI side = 4 radii). Clipped to the frame. |
| **Re-acquire** | Track mode failed on this frame | Full-frame search on the same frame |

The predicted centre comes from a constant-velocity predictor, the Kalman filter in §6.4, using the frame's own timestamp.

**Full-frame search in two steps** (FR-DET-015, `full-frame-search`, 2026-12-28; `vision/search.rs`). A detector run on a full 1920×1080 frame with much noise needed up to 65 ms. That is slower than the camera, so the frame queue filled and the tracker did not find the disc again.

1. **Find.** Reduce the frame by f = 1, 2, 4 or 8 with block means. f is the largest value that keeps the smallest disc at r ≥ 3.5 px and the reduced width at 320 px or more. The noise filter (§4.4) filters the reduced image. Run D1 on the reduced image with Otsu and, with a known radius, also with the local threshold. The minimum circularity is 0.6 here. The minimum contrast is 6 grey levels, because noise in blank paper makes dark areas with less. Run Otsu also on the pixels below its first threshold: with a wall that is brighter than the paper, the card and the disc are one dark object below the first threshold. Keep the 4 candidates with the best look score that are not the same disc. Two candidates are the same disc when their centres are near and the smaller radius is more than 0.7 of the larger one. The card and its disc have the same centre, but they are two candidates.
2. **Confirm.** Run the configured detector in a square of `roi_factor` · r around each candidate in the full-resolution frame. Order the results by the look score. The results that the gates (§6.1) refuse come last. A search for an unknown disc stops at the first result that the gates accept, because the candidates are already in the order of the look score.

**Look score** (FR-DET-018, `round-object-search`, 2026-12-29). This is the selection score of §5 with the look in place of the confidence: look = axis_ratio^16 · √(contrast / 255). Both values come from D1 on the reduced image. axis_ratio is the shortest axis divided by the longest axis of the blob, from its second moments. A blob at the frame border has no axis ratio, and 0.5 replaces axis_ratio^16. The confidence of D2 cannot select, because it is near 1 for each clean edge, also for a weak elliptical shadow. The camera looks along the barrel, so the disc is almost a circle: a tilt of 5° gives a factor of 0.94, and an object with an axis ratio of 0.9 gets 0.19. The contrast has less weight, because an object in the room can be darker than a disc in dim light. An object that is an exact circle can still win without a calibration. Then `d1.radius_limits` (§4.1) excludes it by its size.

In a camera stream, the possible discs take turns after a frame without an accepted disc (`quiet-confirm`, 2027-01-01). Each frame then confirms the best candidate and one of the others. Reason: while the gun does not point at the target, each frame shows the same wrong objects, and the gates refuse them again and again. On a Raspberry Pi 4, the search of a drawn dim room with noise (640×480, locked scale) needed 15.9 ms for a frame with the default settings, and 10.1 ms with D1 only and `roi_factor` 3. A frame at 100 fps has 10 ms. With the turns, it needs 9.6 ms and 7.6 ms. The disc usually has the best look score, so the search finds it in its first frame. A disc with a lower score comes at most two frames later. The first search after a loss, the survey, single images and a stream with an open debug view confirm all 4 candidates.

With f = 1, the first step uses the full-resolution frame. When the two steps find nothing in a frame below 960 px in width, the detector searches the full frame. In a camera stream, this direct search runs only on each third frame after a miss (`quiet-search`, 2026-12-31). When it finds a disc, it runs on each frame again. Without a disc in the image, it was up to 70 % of the search time, and it almost never finds a disc that the two steps do not find. Such a disc comes at most two frames later. The survey for a wrong object (§6.1), single images and a stream with an open debug view (FR-DET-012) always use the direct search. The search does not use a threshold when the mean grey levels of its two classes differ by less than 6 or by less than 2 times the noise level, because it then only divides the noise of blank paper (a threshold in Gaussian noise gives 1.7 times). The block mean divides the noise by up to f, and the histogram of a small area shows a disc that is lost in the histogram of the full frame. `tracking.acquire_downscale` is the reduction in D3 (§4.3), not in this search.

**Threshold in a search** (FR-DET-019, `search-threshold`, 2026-12-29). D1 smooths its Otsu threshold from call to call (§4.1). This is correct only for frames of the same disc. In a search, each area starts with the mean of the paper level and the black level that the first step measured for the candidate. D1 does not store the threshold of an area. When the tracker accepts a disc from a search, track mode starts with the threshold of this disc. `hints.purpose` gives the reason of the call: `follow` (track mode), `find` (unknown disc) or `survey` (search for a better disc during track mode). Before this change, the threshold of a bright wall or a lamp stayed for many frames.

**Change from a wrong disc** (FR-TRK-008, `wrong-disc-change`, 2026-12-29; `vision/rival.rs`). Track mode sees only the area around the present disc. When the gun comes up, this disc can be a lamp or the target of the next lane. So the tracker searches the full frame every 100 ms while the aim point is more than 3 disc radii from the present disc. The aim point is the raw position of the target centre for an aim at the centre, or the centre of the image without a calibration. When it finds another disc, it searches again in the next frame. The tracker changes to another disc when both searches find the same one, the gates (§6.1) accept it, it is nearer to the aim point, and its look is at least 0.8 of the look of the present disc. The nearest disc to the aim point wins. The samples of the next `gap_break_ms` are rejected with `REJ_JUMP`, so the trace breaks (§6.3). An aim inside 3 radii, which includes all scoring rings, has no such search: the tracker cannot leave the target while the shooter aims. The counters `rival_searches` and `rival_changes` are in the diagnostics.

## 4. Detection methods

All methods implement the same interface:

```
detect(luma, roi, hints) -> Vec<Candidate>
Candidate { u, v, r, confidence ∈ [0,1], method, quality: { circularity?, residual_px?, coverage?, contrast?, border_touch } }
```

`hints` carries `r_expected` (from the locked scale and R_ref), the predicted centre, the reason of the call, and the threshold state (§3).

Methods **D1** and **D2** are mandatory. **D3** is mandatory for acquisition. A fourth detector (D4, a disc template) was removed on 2026-12-15 (FR-DET-004, docs/21 §12).

**Lengths in % of the image width** (change `detection-relative-units`, owner decision 2026-12-16). The settings `d1.r_min_pct`, `d1.r_max_pct`, `d2.inlier_tol_pct` and `gate.jump_pct` are in % of the image width W, not in px. The core converts each value to px with the width of each frame: px = pct · W / 100 (`settings::pct_of_width`). One value thus fits all camera modes. The first defaults kept the former px values at the reference width 1280 px; the change `robust-detection` raised `d1.r_max_pct` and `gate.jump_pct`. Settings → Detection shows the unit "% of image width" next to each of these fields and the px value of the active camera mode, for example "6.4 px in the active camera mode (1280 px wide)". The station converts stored px values (appendix A, `settings::migrate_units`).

### 4.1 D1 — Threshold blob with weighted moments (fast; default primary)
1. **Threshold value T** (`d1.threshold_mode`):
   - `fixed`: T = `d1.threshold` (0–255, default 80).
   - `otsu` (**default**): Otsu's method on the ROI histogram. The value is held with hysteresis: T updates only when the new Otsu value differs by > 3, and it is smoothed with EMA α = 0.2. Only track mode stores the value for the next frame (§3). If no candidate with confidence > 0 results, D1 retries once with Otsu of the darker class (pixels < T); this rescues full-frame acquisition under uneven light, where the disc is a tiny fraction of the histogram (Q-DET-6).
   - `adaptive`: T(p) = local mean over a box of side `2·r_expected` − `d1.adaptive_c` (default 7). Without a known scale, `otsu` is used (Q-DET-4), except with manual radius limits: then the box has a side of 2·r_max (FR-DET-017, below).
2. Binary mask M = (I < T). Dark pixels are 1.
3. **Morphological close** with a disc of diameter `k_close`. This fills the white ring lines and numbers inside the black area.
   - `auto` (**default**): k_close = max(3, ceil(2.5 × ring_line_width_px)), where ring_line_width_px = ring line width in nominal mm (from the target definition) × s.
   - Fallback when the scale is unknown: 5 px.
4. **Morphological open** with a disc of diameter `k_open` (default 3) to remove specks.
5. **Connected components** (8-connectivity) with stats: area A, bounding box, first and second moments, perimeter P (from the contour) and a border-touch flag.
6. **Candidate filters.** All thresholds are configurable:
   - A within [π·r_min², π·r_max²]. r_min and r_max come from `d1.r_min_pct`/`d1.r_max_pct` (default 0.8 % and 45 % of the image width: 10.24 px and 576 px at 1280 px, 5.12 px and 288 px at 640 px), or **automatically ±25 % around r_expected** once the scale is locked.
   - `d1.radius_limits = manual` (FR-DET-017, change `search-radius-limits`, 2026-12-28) always uses `d1.r_min_pct` and `d1.r_max_pct`, also with a locked scale. D1, D3 and the full-frame search (§3) use the same limits. The adaptive threshold without r_expected then uses a box of side 2·r_max. When the calibrated radius is outside the limits, the tracker does not expect it: the radius gate is off and the samples get `SCALE_UNLOCKED`. The scale in px per mm stays. `auto` is the default.
   - Circularity 4πA/P² ≥ `d1.min_circularity` (default 0.75). Border-touching blobs are exempt; see step 8.
   - Eccentricity from second moments ≤ `d1.max_eccentricity` (default 0.6).
7. **Sub-pixel centre (weighted moments).**
   - Fill the blob's holes (background regions not connected to the outside), so ring lines, pellet holes and a white centre dot that closing left open still count as black.
   - Estimate the background level I_bg(p) as a robust plane over the annulus [1.2r, 1.5r] and the foreground level I_fg(p) as a robust plane over the disc [0, 0.6r]. The plane's constant term starts from the median; its slope removes the bias of a linear illumination gradient (Q-DET-1).
   - For pixels within 3 px of the filled blob, compute the weight w(p) = clamp((I_bg(p) − I(p)) / (I_bg(p) − I_fg(p)), 0, 1). This is the fractional coverage of each pixel by the black disc.
   - Pixels more than 3 px inside the filled blob get w = 1. This prevents white ring lines from reducing the area.
   - Coordinates are raw image coordinates (`10` §2): the centre of pixel (x, y) is (x, y). Centre = Σ w·p / Σ w, and r = sqrt(Σw / π).
8. **Border handling.** If the blob touches the ROI or frame border, D1 marks `border_touch = true`, exempts it from the circularity and eccentricity filters and multiplies its confidence by 0.5 (Q-DET-2). The final centre is then taken from **D2 with a fixed radius** (§4.2), which is unbiased for partial circles.
9. **Confidence** = circularity_score × contrast_score × size_score. Each factor is in [0, 1]:
   - circularity_score = min(1, circularity), with the perimeter from the 8-connected outer contour (Kulpa estimator); 1 for border blobs (Q-DET-2).
   - contrast_score = clamp((I_bg − I_fg)/60, 0, 1).
   - size_score = 1 for a relative radius error e = |r − r_expected| / r_expected of at most 0.10, then linear to 0 at e = 0.30, or 1 if r_expected is unknown. The shooter moves towards and away from the target, so a small radius error is normal.

### 4.2 D2 — Radial edge sampling with robust circle fit (precise; default refinement)
1. **Initial estimate** (c0, r0) from D1, the predictor, or D3.
2. Cast `d2.rays` rays (default 90) at angles θ_k = 2πk/N from c0. Sample the intensity profile along each ray from r0·(1−δ) to r0·(1+δ), with δ = `d2.search_band` (default 0.35), in 0.5 px steps using bilinear interpolation.
3. **Edge point per ray.** Compute the profile derivative. Find the **dark→light** transition (positive gradient going outward) with the **largest magnitude nearest to r0**. Refine it to sub-sample precision with parabolic interpolation of the gradient peak.
   - Reject the ray if the peak magnitude < `d2.min_gradient` (default 4 levels/px). *Added 2026-12-29 (FR-DET-020, change `dim-light-edge`):* in very dim light the complete contrast can be 10 to 20 levels, and a soft edge then has less than 4 levels/px. When the result is not valid or its confidence is below 0.7, D2 fits a second time with the limit 0.1 · contrast per px, if this is less than `d2.min_gradient`. The contrast is that of the initial estimate, and it must be at least 3.5 noise levels (§4.4), because noise also makes dark areas. This noise level has fractions: it is the interpolated median, because a noise of 2 or 3 whole levels let the condition change from frame to frame. The better of the two results counts.
   - *Added 2026-12-29 (FR-DET-021, change `soft-edge`):* the blur of an edge is a part of the disc radius, so with more pixels the same edge has a smaller gradient per pixel. When the result is not valid or its confidence is below 0.7, the edge is not sharp and r0 ≥ 56 px, D2 fits on a smaller image. One pixel of it is the mean of f × f pixels, with f = floor(r0 / 28), at most 16. The edge is then f times steeper, and the noise is f times smaller. An edge is sharp when the median gradient of its edge points is at least 0.14 of the contrast per px, which is a blur of σ = 2.5 px. The fit counts only when its RMS residual is at most 2.5 % of the radius, because a room has many soft shadows that are not round. Its confidence uses the residual in pixels of the camera image, so the comparison with the first fit is fair. This fit comes before the fit for dim light (FR-DET-020).
   - Reject the ray if it leaves the frame.
   - Reject the ray if its profile has two peaks within 70 % of each other's magnitude and closer together than 0.15·r0. These are ambiguous: ring lines, pellet holes or printing defects.
4. **Robust fit.**
   - RANSAC with `d2.ransac_iters` (default 40) random 3-point circle hypotheses. A point is an inlier if its residual is ≤ `d2.inlier_tol_pct` · W / 100 + 0.05·r0 px (default 0.08 % of the image width: 1.024 px at 1280 px, 0.512 px at 640 px). The second term is the shape allowance: a camera that is not square to the target sees an ellipse, and its difference from a circle grows with the disc size. Ring lines are at least 0.15·r from the edge, so they stay outliers.
   - Then refine with an algebraic Taubin fit on the inliers.
   - Then 3 Gauss–Newton iterations of geometric least squares that minimise Σ(‖p_i − c‖ − r)².
   - If the fitted centre is more than max(1 px, 0.1·r0) from c0, D2 casts the rays one more time from the fitted circle. *Refined 2026-12-25 (NFR-PERF-016):* it does not do this for a free radius above the width plus the height of the search area. Points on a straight edge can fit a circle with a radius of millions of pixels, and such a circle cannot have the necessary coverage. D2 also casts no rays when the band starts farther from the centre than the farthest corner of the search area: no sample is then in the area.
   - **Fixed-radius mode** (`d2.fixed_radius`, default `auto`): fit only the centre, with r = r_expected. This is required for partial circles. With `auto` and a locked scale, D2 first makes a free fit. A valid free fit with a coverage of at least 0.75 is the result. Else D2 holds r = r_expected. *Changed 2026-12-22 (`robust-detection`):* before, `auto` held the locked radius for each disc. A distance change of 1 % then moved the centre by up to 1 px and cut the confidence to 0.26 to 0.48.
5. **Quality.**
   - inlier_fraction.
   - residual_px (RMS).
   - coverage: the fraction of the 360° angular range that has inliers, in 10° bins.
   - Confidence = inlier_fraction × clamp(coverage/0.6, 0, 1) × clamp(1 − residual_px/(1.5 + 0.06·r), 0, 1).
6. **Minimum requirements** for a valid D2 result: ≥ 12 inliers, and coverage ≥ 0.35 in fixed-radius mode (≥ 0.6 with a free radius). A coverage of 0.35 needs inliers in 13 of the 36 bins, so it includes the first limit.

### 4.3 D3 — Gradient Hough circle (acquisition and validation)
- Runs on a frame that is reduced by `tracking.acquire_downscale` (1, 2 or 4; default 2).
- Uses Sobel gradients; only pixels with gradient magnitude ≥ `d3.min_gradient` (default 20) vote.
- Each edge pixel votes along its gradient direction **towards darker intensity** for radii in [r_min, r_max] into a centre accumulator. Without a locked scale, or with `d1.radius_limits = manual`, r_min and r_max are `d1.r_min_pct` and `d1.r_max_pct` of the frame width (§4.1); with a locked scale, r_expected ± 25 %. The accumulator is smoothed with a 3×3 box filter.
- For the top `d3.max_peaks` (default 5) centre peaks, a radius histogram picks the best r.
- **Dark-interior validation:** the median interior intensity must be lower than the median of the annulus [1.1r, 1.4r] by at least `d3.min_contrast` (default 25 levels).
- Output: candidates with confidence = normalised votes × contrast factor.
- Accuracy limit (FR-DET-003): the centre and the radius within 1 px, and within 1.5 px for a disc that the frame edge cuts. D3 gives only the initial estimate; D2 refines it (§4.2), so the limits of §10 apply to the result of the cascade.
- Used as follows:
  1. As the acquisition fallback when D1 finds no candidate.
  2. Optionally as a validator in `consensus` fusion.

### 4.4 Noise filter in front of the detectors
*Added 2026-12-28 (FR-DET-016, change `noise-filter`; `vision/denoise.rs`).* In dim light the camera uses a high gain, and the noise breaks the edge of the disc. The fused detector filters the search area before all methods. `detector.noise_filter` selects the filter:

| Value | Filter |
|---|---|
| `off` | None |
| `light` | Binomial kernel [1 4 6 4 1]/16 in both directions (σ = 1 px) |
| `strong` | Binomial kernel [1 8 28 56 70 56 28 8 1]/256 in both directions (σ = 1.4 px) |
| `auto` (**default**) | The noise level selects: from 8 light, from 16 strong. In dim light the light filter starts earlier: from 1/8 of the median grey level of the search area (FR-DET-020) |

- The noise level is the median of |I(x) − I(x + 4)| in each fourth row of the search area. For Gaussian noise it is 0.95 σ. The distance of 4 px is necessary because the camera and its JPEG encoder smooth the noise of near pixels.
- The kernels are symmetric, so the filter does not move the centre. It uses one frame only: a mean of more than one frame would delay the trace and hide its movement.
- An image with the noise of §10 (σ 4) stays as it is, so its results do not change.
- The preview, the image quality and a recording use the frame without the filter.

Result in dim light (r 85 px, 24 frames, cascade):

| Paper, black, noise σ | Threshold | Accepted, RMS error: off | Accepted, RMS error: auto |
|---|---|---|---|
| 110, 30, 25 | Otsu | 24, 0.37 px | 24, 0.24 px |
| 110, 30, 25 | Adaptive | 17, 0.33 px | 24, 0.24 px |
| 70, 30, 15 | Otsu | 21, 0.47 px | 24, 0.37 px |
| 70, 30, 15 | Adaptive | 2, 0.37 px | 24, 0.37 px |

The filter adds whole rows in 16-bit integers and rounds to a grey level after each direction. `auto` takes 0.14 ms for a disc of 85 px and 0.9 ms for a disc of 216 px (search area 864×864 px).

## 5. Fusion

`detector.fusion` selects how the methods combine. Every output sample records a **method bitmask** and the per-method results, for the debug view. The fused detector also counts, per method, how often it ran, found a candidate and contributed to the output, and its mean time per run (timed with a clock injected by the station; the core reads no clock). The station shows these in Settings → Detection methods so the accuracy/CPU trade-off of a choice is visible.

| Strategy | Behaviour |
|---|---|
| `single` | Run only `detector.primary` (D1, D2 or D3). D2 alone uses the previous result or the prediction as its initial estimate. |
| `cascade` (**default**) | D1 (or D3 if D1 fails) gives the initial estimate. D2 refines it. Output is the D2 centre if D2 is valid; otherwise the D1 centre with reduced confidence (× 0.5). **Cross-check:** when D1 sees the full disc, D2 is less confident than D1, and D2 moves the centre by more than max(1 px, 0.01·r), the output is the D1 result. On a strong ellipse (tilt above 20°) or a very unsharp edge, a circle can fit only one part of the edge. Each stage can be switched off to save CPU: `detector.cascade_fallback` = false never runs D3 (no detection when D1 finds nothing); `detector.cascade_refine` = false skips D2 and outputs the initial estimate at its own confidence (D1 precision only). |
| `consensus` | Run the configured set, for example {D1, D2, D3}. Compute the median centre. Discard candidates farther than τ = max(1.5 px, 0.03·r) from it. Output is the inverse-variance weighted mean of the remaining candidates. Variances: D1 σ² = (0.5/√(2πr))² + 0.01; D2 σ² = residual²/inliers; D3 σ² = 1.0 (all px²). If fewer than 2 candidates agree, the output confidence is halved. |

**Candidate selection when several blobs qualify** (for example target numbers, a frame holder or shadows):

`score = 0.4·confidence + 0.3·size_score + 0.3·proximity_score`

where proximity_score = 1 − min(1, ‖c − c_pred‖ / (2·r_expected)), or 0.5 when there is no prediction. Without `r_expected` the candidate's own radius is used (Q-DET-3). The highest score wins; ties keep detector order.

## 6. Temporal gating, spike suppression and gaps

These rules are the direct fix for the "spikes, lag, missing pieces" defects.

### 6.1 Validity gates (per sample)
A fused detection becomes a **valid sample** only if **all** of these hold:
1. confidence ≥ `gate.min_confidence` (default 0.5).
2. If the scale is locked: |r − r_expected| / r_expected ≤ `gate.radius_pct` (default 20 %).
3. Jump gate: ‖c − c_pred‖ ≤ max(`gate.jump_pct` · W / 100, `gate.v_max_mm_s` (default 2000) × Δt × s), where W is the frame width in px. The default `gate.jump_pct` 3 gives 38.4 px at 1280 px and 19.2 px at 640 px. Without a locked scale only this term applies: the former default of 0.5 % rejected an aim speed above 56 mm/s for a large disc (5.7 px/mm, 100 fps).

A sample that fails any gate is stored with flag `rejected` and the reason bits. It is **never drawn and never used in metrics**.

*Added 2026-12-24 (`quiet-confidence-warning`):* the counter `rej_faint` counts the rejected samples with a confidence below 0.05. The detectors find such a disc in the noise and the light gradient of blank paper (at most 0.02). A black disc with a contrast of only 10 of 255 levels gives 0.08. A faint disc means "no target in view", so it gives no warning about the light or the minimum confidence. It is also a part of `rej_confidence`, and its sample keeps the flag `REJ_CONFIDENCE`.

### 6.2 Spike suppression (one-frame look-ahead)
With `gate.spike_filter` = on (default), sample k is classified using samples k−1 and k+1. Sample k is marked `spike` and treated as rejected when all of these hold:
- ‖c_k − ½(c_{k−1} + c_{k+1})‖ > J (k lies off the path between its neighbours)
- ‖c_{k+1} − c_{k−1}‖ < J (the neighbours agree with each other)

J = max(3 px, 4 × the median inter-frame step over the last 0.5 s).

*Revised 2026-11-03.* The first version required ‖c_k − c_{k−1}‖ > J, ‖c_{k+1} − c_k‖ > J and ‖c_{k+1} − c_{k−1}‖ < J/2. Under steady motion of v px/frame the last test compares 2v with J/2 = 2·median ≈ 2v, so it sat on its own boundary and missed spikes whenever the aim moved faster than ≈ 0.75 px/frame. Measuring k against the midpoint of its neighbours is invariant to steady motion, and a real step that stays is still not a spike because then its neighbours disagree by more than J.

This adds exactly one frame of latency (10 ms at 100 fps). The live view may draw sample k provisionally and **must** retract it when it is reclassified (protocol message `aim.retract`, `17-api-and-protocol.md`). Alternatively, the live view waits one frame (`display.spike_delay`, default on). *Added 2026-12-22:* a next frame without a target also confirms the sample, so the last sample before a loss waits one frame too. The core tracker gives both paths: each call returns the held sample as provisional (`Released::held`), and a released spike carries the `seq` to retract (`TrackedSample::retract_seq`).

### 6.3 Gaps
- `gap_break_ms` (default `max(40, 3.5 × frame_period)`): if consecutive valid samples are farther apart than this, the trace polyline **breaks**. No connecting line is drawn.
- `interp_max_ms` (default `2.5 × frame_period`): gaps up to this length are filled by linear interpolation for **metric** computations only. Filled samples are flagged `interpolated`. The shot metrics count a short gap as covered time with their own limit, 2.5 × the median sample period of the shot (`11` §1). The live and replay views draw them dashed (`display.show_interpolated`, default dashed).
- The tracker marks a released valid sample with `interpolated_join` when it joins the previous valid sample across a gap of at most `interp_max_ms`. The views draw that join dashed. `gaps::metric_samples` fills the same gap for metrics.
- Every gap is counted. The status footer shows `tracking quality = valid_samples / expected_samples` over the last 10 s.
  *Revised 2026-12-30 (`tracking-quality-aim`, FR-TRK-005):* a frame without a valid sample is an expected sample only when valid samples come before and after it, at most `trace.trace_gap_ms` apart (counter `lost_in_aim`). Before, each processed frame was an expected sample. The time with the gun down between two shots then gave a value of 40 % to 60 % at the level `error`, although the tracking had no fault. Without a target for 10 s, the footer shows "--".

### 6.4 Prediction filter
A 2D constant-velocity Kalman filter in **pixel space** predicts the next centre, for ROI placement and the jump gate.
- State [u, v, du, dv].
- Process noise q = `kf.q` (default 50 px²/s³, white acceleration).
- Measurement noise R = (confidence-scaled) 0.05 px².
- **It is not used to smooth the output by default.** Raw positions are the truth. Optional display smoothing (§6.5) is separate.

### 6.5 Optional display smoothing
`display.smoothing` ∈ {`off` (default), `one_euro`}. The One-Euro filter has min_cutoff = 8 Hz and β = 0.02 by default. It affects **only** rendering, never stored or scored data. This keeps metrics comparable across users.

*Implementation (2026-11-18, FR-DET-011, FR-LIVE-002):* the filter is `oosst_core::smoothing::one_euro`. The web calls it through WASM when it styles the trace.
- β is in Hz per mm/s. The speed estimate has a 1 Hz cutoff. The filter uses the speed magnitude for both axes.
- The filter starts again at each path break. It is causal, so the live trace layer can append segments.
- The colour edges are applied after the filter, so the colours do not change the drawn path.
- The parameters are core constants. They have no settings key (`21` A-DISP-1).
- The checkbox "Smooth the drawn trace" is in the display options of the target.

## 7. Aiming state machine

States are evaluated per frame. **t** is the frame time.

```
NO_TARGET ──(valid sample ×acq_frames)──▶ TRACKING
TRACKING ──(no valid sample > gap_break_ms)──▶ HOLD_LOST
HOLD_LOST ──(valid sample)──▶ TRACKING
HOLD_LOST ──(no valid sample > trace_gap_ms)──▶ NO_TARGET   [aiming episode ends]
```

- `acq_frames` (default 3): consecutive valid samples needed to enter TRACKING.
- `trace_gap_ms` (default 1500): invisibility time that ends an aiming **episode**.

*Refined 2026-11-09.* The station sends every released sample of every frame to the session actor, valid or rejected (FR-TRK-001). The rejected samples carry their reject reason in the flag bits. The machine thus leaves TRACKING by frame time. The station reports `tracking_lost` when TRACKING ends, or when the camera stalls.

*Refined 2026-12-28 (FR-TRK-007, `late-samples`).* A **camera stall** is a time longer than `gap_break_ms` in which the camera gives no frame and the tracker releases no sample. A late sample is no stall. A large frame can need more time for its decode than the gap break, and the decode threads release their samples in groups (§9). Thus the station uses the time of the newest frame read and of the newest release. It does not use the time of the frame. Before this change, the station compared the frame time with the present time. At 1920×1080 with a delay of 60 ms, each sample then started a new part of the trace, and the user saw only dots. When the camera gives frames but no sample comes for 1 s, the station also reports a stall. The frame times alone decide where a gap breaks the trace.

**Aiming episode** (the stored "trace"): a continuous period of target visibility, bridged by HOLD_LOST gaps.
- **Starts** at the first valid sample after NO_TARGET.
- **Ends** at whichever comes first:
  1. NO_TARGET.
  2. The end of the post-shot window (`post_shot_ms`, default 1500 ms) after an accepted shot. The live trace of the station and of each client, the follow-through and the History replay use the value of the session creation.
  3. Session pause or end.
- After a shot's post-shot window ends, the episode is held and **shot acquisition does not re-arm while aim remains inside the whole target canvas**. The boundary is the full rectangular 800x800 fit-canvas footprint in nominal coordinates (the outer scoring diameter spans 520 units), not the scoring circle or black disc. Zoom/pan do not change this acquisition boundary. Aim must remain continuously outside that rectangle (or the detected target must remain lost) for `trace.outside_hold_ms`, default 1500 ms, before returning to start another episode/shot. A short return inside cancels an incomplete countdown. The station-wide duration is configurable in Settings → Scoring and display → Trace behaviour and persisted; allowed range 100-10000 ms. It also governs unshot visibility exits; a stream gap alone does not prove a canvas exit. Camera capture/detection continues to observe visibility while the displayed completed trace remains latched. This supersedes the earlier immediate/scoring-area exit rule per the user's 2026-11-03 clarification.
- *Refined 2026-11-16 (FR-TRK-002, ADR-014).* A target loss counts toward `trace.outside_hold_ms` whatever the aiming state is. The held trace makes the aiming state leave TRACKING, so the station sends each camera frame without a target to the held trace as a target loss. A sample inside the canvas cancels an incomplete countdown. A camera stall (no frames) still uses the `tracking_lost` path.
- *Target change (2027-01-01, `episode-at-target-change`, FR-MOD-008).* The end of a target-swap break (`12` §3.4) ends the episode with the reason `target_change`, and the live trace starts again. This is also so when the camera sees a target during the complete break. Without it, the first shot on the new target needed a target exit, or its episode started on the former target.
- *Refined 2027-01-01 (FR-TRK-002).* Each client has a live trace of its own, and it gets no rejected samples. So the station also sends `tracking_lost` for a loss outside TRACKING: while the trace is held, or when the trace is too short for an episode. It sends the event one time for each loss, after the gap break. The time of the event is the time of the first frame without a target, so the station and its clients re-arm at the same time. A trace that is too short for an episode ends after such a loss like each other trace without a shot.
- *Refined 2027-01-01 (FR-TRK-002).* The report of a camera stall has the time of the report, because the station has no frame of the loss yet. On a loaded host, the delayed frames come after the report and have earlier times. A frame without a target, or with the aim outside the canvas, then moves the start of the loss back to its own time. Before this change, the loss counted from the report. The aim could be away for 1.9 s, and the trace stayed held, so the station rejected the next shot with "Move aim outside the target and return before the next shot".
- *Refined 2026-11-16 (FR-TRK-002, ADR-014).* While the trace is held, the core keeps each aim sample inside the canvas in a **held run**. A gap longer than `trace.trace_gap_ms` between held samples starts a new held run. A shorter gap that is longer than the gap break sets a path break. A sample outside the canvas or a target loss adds no sample and sets a path break. The re-arm clears the held runs. The station records the held runs in the `aim.v1` stream (`16` §5.3). The live display does not draw the held runs: the completed trace stays latched.
- *Refined 2026-12-23 (FR-TRK-002).* The decision of a shot comes after the shot (`09` §5). A shot belongs to the live trace when the aim was on the target **at the shot time**. A target loss or an aim outside the canvas that starts later, for example from recoil or a camera stall, does not reject the shot. It still counts toward `trace.outside_hold_ms`. A trace without a shot ends only after a loss of 300 ms or more, also with a shorter `trace.outside_hold_ms`, so the decision comes before the end of the trace.
- *Refined 2026-12-28 (FR-TRK-006, `rapid-fire-series`).* A **rapid-fire window** is a shooting window with 2 or more shots and at most `trace.rapid_fire_shot_s` (default 10 s) for each shot, for example 5 shots in 4 s. The shooter does not lower the gun between these shots. While the window has shots left, an accepted shot does not hold the trace: the trace and its episode stay open to the end of the window plus 300 ms for a late decision, or to the end of the post-shot window when this is later. The next shot belongs to the same trace. The last shot of the window ends the trace after its post-shot window. A target exit for `trace.outside_hold_ms` in the window ends the trace, and the next aim starts a new one. The value 0 switches the rule off.
- Episodes without a shot are **non-shot episodes** (aimed but not fired). They are stored if their duration ≥ `trace_min_duration_ms` (default 2000) and discarded otherwise. Discarded episodes are counted in session statistics.
- **Display rule:** the completed episode remains fully visible until the next episode starts. During that next episode, the previous trace may be drawn as a 30%-opacity ghost, controlled by a per-client checkbox. That ghost is removed when the new episode ends; only one previous episode is retained for the live ghost. Replay of a held trace is non-destructive and is interrupted immediately when a new episode starts.

The **aiming zone** and the **aiming time (T)** start rule are defined in `11-metrics-and-analytics.md`.

## 8. Outputs

### 8.1 Aim sample (per processed frame)
```
AimSample {
  t_us: i64            // session clock, mid-exposure
  seq: u64             // frame sequence
  x_mm, y_mm: f32      // calibrated aim point (nominal mm), NaN if not valid
  u_px, v_px, r_px: f32// fused raw detection in raw-image coords (pre-orientation)
  conf: u8             // confidence × 255
  methods: u8          // bitmask of all methods that made the position: D1=1, D2=2, D3=4; 8 is reserved (removed D4)
  flags: u16           // bit table below
  calib_ver: u32       // calibration version id (stored per chunk, not per sample)
}
```

**Flag bits (normative; persisted in `aim.v1` and sent in the live `aim` channel):**

| Bit | Name | Meaning |
|---|---|---|
| 0 | `VALID` | Sample passed all gates; x and y are set |
| 1 | `REJECTED` | Failed a gate (see bits 8–11). x and y are NaN. |
| 2 | `SPIKE` | Reclassified as a spike (§6.2) |
| 3 | `INTERPOLATED` | Synthesised to fill a short gap (metrics only) |
| 4 | `BORDER` | Detection touched the ROI or frame border |
| 5 | `ACQUIRE` | Produced in acquire (full-frame) mode |
| 6 | `TS_REPAIRED` | Timestamp was repaired (§1) |
| 7 | `SCALE_UNLOCKED` | Scale mode was not `locked` |
| 8 | `REJ_CONFIDENCE` | Gate: confidence |
| 9 | `REJ_RADIUS` | Gate: radius |
| 10 | `REJ_JUMP` | Gate: jump |
| 11 | `REJ_NO_CANDIDATE` | No candidate found (target not visible) |
| 12 | `INTERP_JOIN` | Live `aim` channel only: the valid sample joins the previous valid sample across a short gap (§6.3). The tracker output and `aim.v1` keep this bit 0. |
| 13 | `PROVISIONAL` | Live `aim` channel only, for clients without `spike_delay`: the sample is not yet spike-classified (§6.2). The tracker output and `aim.v1` keep this bit 0. |
| 14 | `OFF_TRACE` | `aim.v1` only: a valid sample that is in no trace and in no held run (`16` §5.3). The tracker output and the live channel keep this bit 0. |
| 15 | reserved | Must be 0 |
Storage encoding: `16-data-model-and-storage.md`.

### 8.2 Preview and debug channel
- Preview frames are produced **only while a client subscribes**.
  - Downscaled to ≤ 640 px wide, JPEG quality 70, at ≤ `preview.max_fps` (default 25).
  - Encoded on a separate low-priority thread from a copy of the latest luma. The vision thread is **never** blocked by preview work.
  - *Implementation (2026-11-27, FR-SET-001):* `preview.max_fps` and `preview.max_width` are limits of each client (scope client). The client sends them as query parameters of the MJPEG stream (`17` §3.5.3). The station sends at most `max_fps` frames per second. It reduces a frame wider than `max_width` with an integer k × k box mean, k = ⌈width / max_width⌉ (`crates/oosst-station/src/camera/preview.rs`). An MJPEG camera frame that is not wider than the limit goes to the client as the camera sent it; a wider MJPEG frame goes as the reduced luma (grey).
- **Overlay data is sent as vectors**, never burned into the image. The client draws the overlay over the preview:
  - Detected circle.
  - ROI.
  - Calibrated centre crosshair (reference pixel p0 adjusted for Z).
  - Optional D2 edge points with inlier/outlier colouring.
  - Optional threshold-mask thumbnail (PNG, on demand, ≤ 5 fps).
- Debug view modes: `raw`, `mask`, `edges+fit`, `roi`, `all`.
- Core interface (FR-DET-012): the station calls `FusedDetector::request_debug(DebugRequest)` before a frame and `take_debug()` after it. The result `DebugFrame` has one entry per detector call (the tracker can search a frame two times). Each entry has the ROI, the prediction, every method's candidates, the fused circle and the method bits. On request, it also has the D2 edge points with the inlier state and the D1 mask as a binary thumbnail (at most `mask_max_side` px, default 160). The station encodes the thumbnail as PNG. Without a request, the detectors do no debug work.
- Station wiring (*refined 2026-11-10*): the union of the client debug modes is one atomic value. The vision thread reads it once per frame and calls `request_debug` and `take_debug` only when it is set. It sends the `DebugFrame` to the preview thread through a bounded drop-oldest queue (4 frames) with a counter. The preview thread sends the newest frame as `preview.debug` (`17` §3.5.3) and encodes the mask PNG at most every 200 ms.

## 9. Performance budgets

These apply to the reference laptop (4-core x86-64, 2018 or newer; for example an Intel i5-8250U), at 640×480 and 100 fps:

| Stage | p50 | p95 |
|---|---|---|
| Luma extraction (MJPEG decode) | 0.8 ms | 1.5 ms |
| Track-mode detection (cascade D1+D2) | 0.5 ms | 1.0 ms |
| Acquire-mode detection (full frame) | 2.5 ms | 6 ms |
| Gating, prediction, transform | < 0.05 ms | 0.1 ms |
| **End-to-end vision per frame (track)** | **1.5 ms** | **2.5 ms** |

The pipeline must sustain the camera rate up to 250 fps at 640×480 without dropping frames in track mode.

**Large MJPEG frames** (NFR-PERF-018, `parallel-mjpeg-decode`, 2026-12-26; `camera/decode_ahead.rs`). The decode time grows with the number of pixels. On a Raspberry Pi 4, the decode and the tracking of a frame take 5.2 ms at 640×480, 13.3 ms at 1280×720, 28 ms at 1920×1080 and 49 ms at 2560×1440 (measured at the full clock rate; the tracking is 1.7 to 7.2 ms of it). One thread then loses frames. So the station measures the mean time for a frame. When this time is more than 80 % of the frame period and at least 2 frames wait, up to 3 helper threads decode the next frames at the same time. One processor stays free for the capture and the sound, so a Raspberry Pi 4 has 2 helper threads. Below 50 %, the vision thread decodes alone again. The vision thread puts the frames in their order before the tracking, so the result does not change. The latency of a frame stays the time of its own decode and tracking.

The decoder and the check for lost image data (§2) are in the crate `oosst-codec`, which a development build also optimises (`late-samples`, 2026-12-28). In the station crate, a development build needed 14 ms for the check of one 1920×1080 frame of 325 kB. A frame with much sensor noise has up to 1 MB and needed three times as long.

Load test on a Raspberry Pi 4 for 20 s (`nfr_perf_018_large_frames_lose_no_frame`, colour MJPEG of a target with sensor noise):

| Mode | Lost frames before | Lost frames now |
|---|---|---|
| 1920×1080 at 60 fps | 575 of 1200 | 0 |
| 1280×720 at 120 fps | 1080 of 2400 | 0 |
| 640×480 at 100 fps | 0 | 0 |

`cargo xtask bench` checks these budgets on other machines. It multiplies each budget by the calibration factor of `19` §2.7, and it allows the p50 of each stage up to 15 % above its scaled budget (NFR-PERF-002). The p95 check has no margin. The ratio of a stage to the calibration kernel changes with the CPU type: on the Nightly runners from 2026-12-09 to 2026-12-16, the p50 of a stage was up to 13.6 % above its scaled budget, and each p95 was at most 0.67 of its scaled budget. The project owner chose the 15 % margin on 2026-12-17.

## 10. Accuracy requirements (verified with synthetic images, `19-testing-and-quality.md`)

| Case | Requirement |
|---|---|
| Full disc r = 50 px, blur σ = 1 px, Gaussian noise σ = 4 levels | Centre RMS error ≤ 0.03 px (cascade), ≤ 0.08 px (D1 only) |
| As above with white ring lines (2 px wide) inside the disc | Bias ≤ 0.05 px |
| 40 % of the disc outside the frame, locked radius | Centre error ≤ 0.2 px |
| MJPEG compression quality 70 | Centre RMS error ≤ 0.1 px |
| One-frame impostor blob 30 px away (spike) | Rejected; never appears in output |
| Uneven illumination (linear gradient of 40 levels across the frame) | Otsu or adaptive mode keeps detection; bias ≤ 0.1 px |
| Pellet hole (white disc r = 0.04R) inside the black area | Bias ≤ 0.05 px (D2 rejects the inner edge; D1 masks it via close) |

**Robust detection** (`robust-detection`, 2026-12-22; `oosst_core::vision::robustness_tests`). The default settings must also give a correct centre and a high confidence in these cases:

| Case | Confidence | Centre error |
|---|---|---|
| Locked radius 0.84 to 1.1 × the real radius, r 30 to 169.5 px | ≥ 0.9 | ≤ 0.05 px |
| Large disc, up to r 450 px at 1920×1080 | ≥ 0.95 | ≤ 0.05 px |
| Camera tilt 5° to 30°, r 30 to 210 px | ≥ 0.6 | ≤ 0.05 px |
| Paper/black levels 120/60 to 50/30 | ≥ 0.8 | ≤ 0.1 px |
| Noise σ 8 to 20 levels | ≥ 0.8 | ≤ 0.05 px |
| Blur σ 2 to 8 px | ≥ 0.7 | ≤ 0.4 px |

The test module `oosst_core::vision::accuracy_tests` checks each row with the default cascade (`LiveD1`, `D2`, `D3` from the default settings) on 640×480 frames, with 20 seeded sub-pixel centres per row. Row 5 runs the tracker with the cascade. The detector unit tests check each method alone.

At s = 1.7 px/mm, 0.05 px equals 0.03 nominal mm. That is well below the 0.1 mm decimal-scoring resolution on the 10 m Air Pistol target.

## 11. Parameters (summary)

A change of these parameters applies to the running camera. `appendix-a-configuration-reference.md` gives the range and the scope of each parameter: detection parameters, `trace.gap_break_ms` and `trace.interp_max_ms` per equipment profile, `trace.outside_hold_ms` for the station, the other `trace.*` parameters per session, and display options per client.

| Key | Default |
|---|---|
| `detector.fusion` | `cascade` |
| `detector.primary` | `D1` |
| `detector.consensus_set` | D1, D2, D3 |
| `detector.cascade_refine` / `detector.cascade_fallback` | true / true |
| `detector.noise_filter` | `auto` |
| `d1.threshold_mode` | `otsu` |
| `d1.threshold` | 80 |
| `d1.adaptive_c` | 7 |
| `d1.k_close` | `auto` |
| `d1.k_open` | 3 |
| `d1.min_circularity` | 0.75 |
| `d1.max_eccentricity` | 0.6 |
| `d1.radius_limits` | `auto` |
| `d1.r_min_pct` | 0.8 (% of image width) |
| `d1.r_max_pct` | 45 (% of image width) |
| `d2.rays` | 90 |
| `d2.search_band` | 0.35 |
| `d2.min_gradient` | 4 |
| `d2.ransac_iters` | 40 |
| `d2.inlier_tol_pct` | 0.08 (% of image width) |
| `d2.fixed_radius` | `auto` |
| `d3.min_gradient` | 20 |
| `d3.max_peaks` | 5 |
| `d3.min_contrast` | 25 |
| `gate.min_confidence` | 0.5 |
| `gate.radius_pct` | 20 |
| `gate.jump_pct` | 3 (% of image width) |
| `gate.v_max_mm_s` | 2000 |
| `gate.spike_filter` | on |
| `trace.gap_break_ms` | auto |
| `trace.interp_max_ms` | auto |
| `trace.trace_gap_ms` | 1500 |
| `trace.trace_min_duration_ms` | 2000 |
| `trace.post_shot_ms` | 1500 |
| `trace.outside_hold_ms` | 1500 |
| `trace.rapid_fire_shot_s` | 10 |
| `tracking.roi_factor` | 2.0 |
| `tracking.acquire_after_ms` | 100 |
| `tracking.acquire_downscale` | 2 |
| `tracking.acq_frames` | 3 |
| `kf.q` | 50 |
| `preview.max_fps` | 25 |
| `preview.max_width` | 640 |
| `preview.jpeg_quality` | 70 |
| `display.smoothing` | `off` |
