# Detection Specification

## Purpose
Detection of the black aiming disc in each frame: the detectors, fusion, candidate selection, search modes, validity gates, spikes, gaps, display smoothing, debug outputs and live parameters. Narrative and algorithms: `docs/design/08-vision-pipeline.md`.

## Requirements

### Requirement: FR-DET-001 D1 threshold blob detector
D1 SHALL find dark blobs with a fixed, Otsu (default, hysteresis 3, EMA 0.2) or adaptive threshold, a morphological close and open, and area, circularity and eccentricity filters. It SHALL give the sub-pixel centre from weighted moments with filled holes and plane background levels. It SHALL flag a border blob and halve its confidence.

Priority: M (Must) · Milestone: M2 · Ref: 08 §4.1 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** D1 runs on 24 seeded sub-pixel centres of the base disc (r 50 px, blur σ 1 px, noise σ 4 levels) in a 200×200 frame (`crates/oosst-core/src/vision/d1/tests.rs`)
- **THEN** with a locked scale the centre RMS is at most 0.08 px, the maximum error is at most 0.2 px and the mean radius error is below 0.3 px, and without a scale the RMS is at most 0.08 px

#### Scenario: Ring lines, pellet hole and gradient
- **WHEN** the disc has 2 px white ring lines, a pellet hole of radius 0.04R, or a linear gradient of 40 levels (`crates/oosst-core/src/vision/d1/tests.rs`)
- **THEN** the ring lines (with `k_close` 5 and 3) and the hole give a bias of at most 0.05 px and an RMS of at most 0.08 px, and the gradient gives a bias and an RMS of at most 0.1 px in the Otsu and the adaptive mode

#### Scenario: Threshold modes
- **WHEN** the threshold functions get known inputs (`crates/oosst-core/src/vision/d1/threshold.rs`)
- **THEN** a histogram with spikes at 30 and 200 gives Otsu 115, a one-level histogram gives no threshold, a held level 100 stays for Otsu 103 and 97 and moves to 102 for 110 and to 99 for 96, 40 updates toward 150 end in 147 to 150, and the adaptive mask (half side 5, c 7) marks the 36 pixels of a dark square on a ramp

#### Scenario: Filters, border blob and acquisition under uneven light
- **WHEN** D1 gets a small blob, a dark bar, a blank frame, a disc 30 % outside the frame, and a 22 px disc in 640×480 with a 60-level gradient, blur σ 1.8 and noise σ 5 (`crates/oosst-core/src/vision/d1/tests.rs`)
- **THEN** the r 15 px blob is 1 of 2 components and rejected by size, the bar is rejected by circularity or eccentricity, the blank frame gives nothing, the border blob has `border_touch` and a confidence of at most 0.5 (a full disc above 0.8), and both Otsu and adaptive find the 22 px disc within 0.1 px, a radius within 0.5 px and a confidence above 0.8

#### Scenario: Closing kernel and radius limits follow the settings
- **WHEN** D1 computes `k_close` and the radius limits (`crates/oosst-core/src/vision/d1/tests.rs`)
- **THEN** without a ring-line ratio `k_close` is 5, the ratio 0.03 gives 5 at r 50 px and 31 at r 1000 px, `d1.k_close` 7 gives 7, r_expected 40 px gives the limits 30 to 50 px, and without a scale the limits are `d1.r_min_pct` and `d1.r_max_pct` of the frame width (10.24 px and 576 px at 1280 px with the defaults 0.8 and 45, half of them at 640 px)

### Requirement: FR-DET-002 D2 radial edge circle fit
D2 SHALL cast `d2.rays` rays from an initial estimate, take the strongest dark-to-light edge on each ray, reject weak, out-of-frame and ambiguous rays, and fit a circle with RANSAC, a Taubin fit and Gauss-Newton steps. With a locked scale, it SHALL hold the locked radius only when it cannot measure the radius. A partial disc with a free radius SHALL not give a valid result.

Priority: M (Must) · Milestone: M2 · Ref: 08 §4.2 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** D2 refines 24 seeded base discs (r 50 px, blur σ 1 px, noise σ 4 levels) in 160×160 frames from an estimate up to 3 px off with a radius up to 2 px off (`crates/oosst-core/src/vision/d2_tests.rs`)
- **THEN** the centre RMS is at most 0.03 px with a free and with a locked radius, 2 px ring lines and pellet holes give a bias and an RMS of at most 0.05 px, MJPEG quality 70 gives an RMS of at most 0.1 px, and a 40-level gradient gives a bias of at most 0.1 px

#### Scenario: Partial disk
- **WHEN** 40 % of the disc is outside the frame (`crates/oosst-core/src/vision/d2_tests.rs`)
- **THEN** with a locked radius the maximum error is at most 0.2 px, also from an estimate 0.25R into the frame with radius 0.8R, the fit is valid with a fixed radius, `border_touch` and out-of-frame rays, and with a free radius the fit is not valid and D2 gives no candidate

#### Scenario: Rays, quality and inputs
- **WHEN** D2 runs on a full disc, a blank frame and without an estimate (`crates/oosst-core/src/vision/d2_tests.rs`)
- **THEN** it casts 90 rays, finds at least 85 inliers, a coverage above 0.99, a residual below 0.2 px, a contrast of 175 ± 15 and a radius within 0.1 px, the confidence is the inlier fraction × (1 − residual / (1.5 px + 0.06·r)), a blank frame gives no valid fit with each ray weak, out of frame or ambiguous, and a prediction gives a result only together with r_expected

#### Scenario: Outliers and determinism
- **WHEN** D2 meets an extra dark disc on the edge band, a 0.15R pellet hole near the edge, a track ROI that cuts the disc, and the same input two times (`crates/oosst-core/src/vision/d2_tests.rs`)
- **THEN** the extra disc gives an RMS of at most 0.05 px, the large hole gives a bias of at most 0.05 px, the cut ROI gives `border_touch` and an error below 0.2 px, and the two results are equal

#### Scenario: Measured or held radius
- **WHEN** the scale is locked, `d2.fixed_radius` is `auto`, and D2 sees a disc with a coverage of at least 0.75, then a disc with a lower coverage
- **THEN** D2 measures the radius of the first disc and holds the locked radius for the second one, and the inlier tolerance is `d2.inlier_tol_pct` of the frame width plus 5 % of the radius

#### Scenario: Locked radius that is not exact
- **WHEN** the scale is locked and the locked radius is 0.84 to 1.1 times the real radius of a full disc of r 30, 50, 79.3 and 169.5 px (`crates/oosst-core/src/vision/robustness_tests.rs`)
- **THEN** the cascade gives the real radius within 0.2 px, a centre error of at most 0.05 px and a confidence of at least 0.9

#### Scenario: Coverage limit with a held and a free radius
- **WHEN** D2 refines a noise-free disc with fewer than 36 rays, so that each ray covers its own 10° of the circle (`crates/oosst-core/src/vision/d2_tests.rs`)
- **THEN** with a held radius 12 rays (coverage 0.33) give no valid fit and 13 rays (0.36) give a valid fit, with a free radius 21 rays (0.58) give no valid fit and 22 rays (0.61) give a valid fit, and `detect` gives a candidate only for a valid fit

### Requirement: FR-DET-003 D3 gradient Hough detector
D3 SHALL vote Sobel edge pixels toward the darker side into a centre accumulator on a frame downscaled by `tracking.acquire_downscale`, and SHALL pick the best radius for the top `d3.max_peaks` peaks. It SHALL keep only candidates whose interior is darker than the annulus by `d3.min_contrast`. The cascade SHALL use D3 when D1 finds nothing.

Priority: M (Must) · Milestone: M2 · Ref: 08 §4.3 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** D3 searches 20 seeded discs of radius 30 to 90 px in 640×480 frames without hints (`crates/oosst-core/src/vision/d3_tests.rs`)
- **THEN** each best candidate is within 1 px of the centre and within 1 px of the radius, with a confidence above 0.8 and no `border_touch`, and blank or noise-only frames (noise σ 0, 4 and 10 levels, 40-level gradient) and a ring with a light interior give no candidate

#### Scenario: Edges, partial disks and peaks
- **WHEN** D3 gets a disc with ring lines, a partial disc, three discs and a noise-free disc on pixel (60, 50) (`crates/oosst-core/src/vision/d3_tests.rs`)
- **THEN** it picks the outer edge within 1 px, finds the partial disc with r_expected 50 px within 1.5 px with `border_touch` and no 50 px disc with r_expected 150 px, gives 3 candidates or 1 with `max_peaks` 1, stays within 1 px in an ROI with downscale 1, 2 and 4, and gives (60, 50) within 0.1 px

#### Scenario: D3 starts the cascade when D1 fails
- **WHEN** the cascade runs with D1 absent or without a D1 candidate (`crates/oosst-core/src/vision/fusion_tests.rs`)
- **THEN** D3 gives the initial estimate and D2 refines it, the method bits are D3 and D2, and 20 seeded discs give a centre RMS of at most 0.03 px

### Requirement: FR-DET-005 Fusion modes single, cascade and consensus
The fused detector SHALL support `single` (only `detector.primary`), `cascade` (D1, else D3, refined by D2; `cascade_refine` and `cascade_fallback` switch the stages off) and `consensus` (median, outlier cut, inverse-variance mean). Each output SHALL carry the method bitmask. It SHALL count runs, hits, use and time per method.

Priority: M (Must) · Milestone: M2 · Ref: 08 §5 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the default cascade (`LiveD1`, D2, D3 from the default settings) runs the `08` §10 rows on 20 seeded 640×480 frames (`crates/oosst-core/src/vision/accuracy_tests.rs`)
- **THEN** the method bits are D1 and D2, the full disc gives an RMS of at most 0.03 px (D1 alone at most 0.08 px), ring lines and pellet holes give a bias of at most 0.05 px, a disc 40 % outside with a locked radius gives at most 0.2 px with the D2 bit, MJPEG quality 70 gives an RMS of at most 0.1 px, and a 40-level gradient gives a bias of at most 0.1 px

#### Scenario: Cascade order and fallback confidence
- **WHEN** the cascade runs with test detectors (`crates/oosst-core/src/vision/fusion_tests.rs`)
- **THEN** a D1 candidate gives the bits D1 and D2 and D3 does not run, no D1 candidate gives D3 and D2, a failed D2 gives the D3 estimate with its confidence × 0.5 and only the D3 bit, and no candidate gives no output and the bitmask 0

#### Scenario: Consensus and single
- **WHEN** consensus and single run with test detectors (`crates/oosst-core/src/vision/fusion_tests.rs`)
- **THEN** a candidate 12 px from the others is discarded and the output is the inverse-variance mean with the `08` §5 variances, two candidates 20 px apart keep D1 with the confidence 0.9 halved to 0.45, single runs only the primary, and D2 alone needs the previous result as its initial estimate

#### Scenario: Stage switches and counters
- **WHEN** the fusion settings change and the detector runs (`crates/oosst-core/src/vision/fusion_config_tests.rs`)
- **THEN** `cascade_refine` false runs only D1 and keeps confidence 0.9, `cascade_fallback` false never runs D3, all 7 configurations find a synthetic disc within their tolerance (0.05 px for the cascade), only the methods that ran are counted and timed, an absent D4 is counted as unavailable, and an older document without the switches gives the full cascade

#### Scenario: Detection methods panel
- **WHEN** the user changes the Detection methods panel in Settings (`web/e2e/live.spec.ts`)
- **THEN** the station stores `cascade_refine` false, `cascade_fallback` false, `single` with primary D3, and `consensus` with the set D1, D3 and then D3, the last voter cannot be removed, D4 is not offered, and "Reset to defaults" restores the cascade with D1 and the set D1, D2, D3

#### Scenario: Tilted camera
- **WHEN** the camera is 5° to 30° from the target normal, so the disc is an ellipse, with r 30, 50, 150 and 210 px (`crates/oosst-core/src/vision/robustness_tests.rs`)
- **THEN** the centre error is at most 0.05 px and the confidence is at least 0.6; the cascade keeps the D1 centre when D2 is less confident than a full D1 disc and moves the centre by more than max(1 px, 0.01·r)

#### Scenario: Dark, unsharp and noisy images
- **WHEN** the paper and black levels are 120/60 to 50/30, the noise σ is 8 to 20 levels, or the blur σ is 2 to 8 px (`crates/oosst-core/src/vision/robustness_tests.rs`)
- **THEN** the confidence is at least 0.8, 0.8 and 0.7, and the centre error is at most 0.1 px, 0.05 px and 0.4 px

#### Scenario: Distance change after the scale lock
- **WHEN** the tracker with the default settings has the locked radius 66.8 px and the disc has a radius of 79.3 px in 12 frames (`crates/oosst-core/src/vision/robustness_tests.rs`)
- **THEN** all 12 samples are valid

### Requirement: FR-DET-006 Candidate scoring when several blobs qualify
When several candidates qualify, the detector SHALL select the highest score 0.4·confidence + 0.3·size_score + 0.3·proximity_score. The proximity score SHALL be 0.5 without a prediction and SHALL use the candidate radius as the scale without `r_expected`. Equal scores SHALL keep the detector order.

Priority: M (Must) · Milestone: M2 · Ref: 08 §5 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the score parts are computed (`crates/oosst-core/src/vision/select.rs`)
- **THEN** the size score is 1 for r 50 px of 50 px or without r_expected, 1 up to a radius error of 10 %, 0.5 for 60 px and 0 for 70 px, the proximity score is 0.5 without a prediction, 1 − 10/80 for 10 px with r_expected 40 px, 0.9 with the candidate radius 50 px, and 0 at 300 px, and a centred candidate of confidence 0.8 scores 0.4 × 0.8 + 0.3 + 0.3

#### Scenario: Ranking and ties
- **WHEN** a number blob (confidence 0.95, r 45 px) and the disc (confidence 0.9, r 50.5 px) near the prediction are ranked (`crates/oosst-core/src/vision/select.rs`, `crates/oosst-core/src/vision/fusion_tests.rs`)
- **THEN** the disc wins, equal scores keep the input order, the candidate near the prediction wins over a far and a small candidate, and without hints the highest confidence wins

#### Scenario: D1 picks the disk over a distractor
- **WHEN** D1 sees the disc and a second dark disc in the same ROI (`crates/oosst-core/src/vision/d1/tests.rs`)
- **THEN** with a locked scale the size score selects the disc within 0.2 px, with only a prediction the proximity selects it, and with an equal-size twin the twin near the prediction wins

### Requirement: FR-DET-007 Acquire, track and re-acquire search modes with a predicted ROI
The tracker SHALL search the full frame in acquire mode and a square ROI of side 2·`tracking.roi_factor`·r_expected around the constant-velocity Kalman prediction in track mode. When track mode fails it SHALL search the full frame of the same frame. It SHALL return to acquire mode after `tracking.acquire_after_ms` without a valid sample.

Priority: M (Must) · Milestone: M2 · Ref: 08 §3 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** a 20 px disc moves 3 px and 1.5 px per frame at 100 fps, then leaves the frame, then appears at (250, 60) (`crates/oosst-core/src/vision/tracker_tests.rs`)
- **THEN** frame 0 is acquire mode, frames 1 to 29 are track mode with an ROI narrower than 100 px that holds the disc and a prediction within 1 px after frame 5, the lost frames are track mode with a same-frame re-acquire until 100 ms have passed and then acquire mode, and the return frame is valid with the `ACQUIRE` flag within 1 px

#### Scenario: Kalman prediction
- **WHEN** the Kalman filter gets 300 px/s and −120 px/s motion at 100 fps with ±1 ms time jitter (`crates/oosst-core/src/vision/kalman.rs`)
- **THEN** the next prediction is within 0.05 px and the velocity within 2 px/s, a prediction changes no state and never runs backward in time, a confidence 0 measurement counts less, and a NaN confidence keeps the state finite

### Requirement: FR-DET-008 Validity gates (confidence, radius, jump), with reasons recorded
A fused detection SHALL be valid only when its confidence is at least `gate.min_confidence`, its radius is within `gate.radius_pct` of r_expected (locked scale only), and its jump from the prediction is at most max(`gate.jump_pct` · W / 100, `gate.v_max_mm_s`·Δt·s), where W is the width of the frame in px. A rejected sample SHALL keep its reason flags and SHALL have no position.

Priority: M (Must) · Milestone: M2 · Ref: 08 §6.1 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** a tracker with a locked scale (r_expected 20 px, 2 px/mm, 40 px jump per 10 ms frame) gets confidence 0.3, radius 25 px, a 45 px jump, no candidate, and radius 30 px with confidence 0.1 (`crates/oosst-core/src/vision/tracker_tests.rs`)
- **THEN** the samples have `REJECTED` with `REJ_CONFIDENCE`, `REJ_RADIUS`, `REJ_JUMP`, `REJ_NO_CANDIDATE` and both `REJ_CONFIDENCE` and `REJ_RADIUS`, no x and y, the raw 345 px of the jump, and the counters show 5 rejected, 10 valid and the reasons 2, 2, 1 and 1

#### Scenario: Jump allowance needs the scale
- **WHEN** the scale is not locked, and when a locked-scale jump of 50 px comes after 10 ms and after 30 ms (`crates/oosst-core/src/vision/tracker_tests.rs`)
- **THEN** without a scale only `gate.jump_pct` · W / 100 applies, the radius gate is off and each sample has `SCALE_UNLOCKED`, and with the scale the 50 px jump fails after 10 ms and passes after 30 ms (120 px)

#### Scenario: Each frame gives one ordered sample
- **WHEN** 128 random runs of 1 to 119 frames with random candidates, times and sequence steps go through the tracker (`crates/oosst-core/src/vision/tracker_tests.rs`)
- **THEN** each frame gives exactly one sample in input order with increasing times, a sample is valid or rejected and never both, a valid sample has finite pixels and no reason bits, the reserved bits are 0, and processed equals valid + rejected + spikes

#### Scenario: Rejected samples are not metric data
- **WHEN** the metric samples are made from a stream with rejected samples (`crates/oosst-core/src/vision/gaps.rs`)
- **THEN** only valid samples and `INTERPOLATED` fills come out, and each has a finite position

#### Scenario: Jump tolerance relative to the image width
- **WHEN** `gate.jump_pct` is 3 (the default) and the scale is not locked, and the frames are 1280 px wide, then 640 px wide (`crates/oosst-core/src/vision/tracker_tests.rs`)
- **THEN** the jump limit is 38.4 px at 1280 px and 19.2 px at 640 px

#### Scenario: Stored pixel values are converted
- **WHEN** a stored settings file has `gate.jump_px` 6 (the former default), or `gate.jump_px` 12 with a saved camera mode 640 px wide, or `gate.jump_px` 12 with no saved mode (`crates/oosst-core/src/settings/tests.rs`, `crates/oosst-station/src/app_settings.rs`)
- **THEN** `gate.jump_pct` is 3, 1.875 and 0.9375, the file loads with its other values, and the station logs each converted key with the old and the new value; `d1.r_min_px`, `d1.r_max_px` and `d2.inlier_tol_px` convert in the same way

### Requirement: FR-DET-009 Spike suppression with one-frame look-ahead
With `gate.spike_filter` on, the tracker SHALL hold each valid sample one frame. It SHALL mark the sample a spike when it lies more than J from the midpoint of its neighbours and the neighbours are closer than J, with J = max(3 px, 4 × median step). The station SHALL give each client the delayed sample or a provisional sample plus `aim.retract`.

Priority: M (Must) · Milestone: M2 · Ref: 08 §6.2 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the aim moves 0.5 px per frame and one frame is 30 px off the path, inside the 40 px jump allowance (`crates/oosst-core/src/vision/tracker_tests.rs`)
- **THEN** that sample has `SPIKE` and `REJECTED` and no x, no valid sample is at the spike position, the prediction stays within 1 px of the path, and the counters show 1 spike, 22 valid and 0 rejected

#### Scenario: Spike-delay client sees continuous sequence numbers
- **WHEN** a client subscribes to the aim channel with spike_delay true and the tracker reclassifies a one-frame spike
- **THEN** the client receives that sample with x_mm and y_mm set to NaN and the SPIKE and REJECTED flags, and the aim seq has no gap

#### Scenario: Provisional client receives a retraction
- **WHEN** a client subscribes to the aim channel with spike_delay false
- **THEN** the client receives each sample one frame earlier with provisional set to true, and an aim.retract message with seq and t_us for each sample that becomes a spike

#### Scenario: Look-ahead holds one frame only
- **WHEN** the tracker runs with and without the spike filter (`crates/oosst-core/src/vision/tracker_tests.rs`)
- **THEN** each new valid sample is held as provisional for one frame, the released spike carries its seq to retract, a rejected sample is not held, without the filter nothing is held and a one-frame jump stays valid, a step that stays is not a spike, and a 25 px spike in a 3 px per frame sway is caught

#### Scenario: Impostor disk never appears in the output
- **WHEN** the tracker with the default cascade sees a disc that moves 1 px per frame and on frame 10 only an impostor disc 30 px away (`crates/oosst-core/src/vision/accuracy_tests.rs`)
- **THEN** frame 10 is not valid and has `SPIKE` or `REJECTED`, the 19 valid samples are within 0.1 px of the true position, and the 20 frames give 20 samples

#### Scenario: The last sample before a loss waits one frame
- **WHEN** the tracker confirms the held sample with a frame that has no target, so no new `aim` message follows (`crates/oosst-station/src/hub_tests.rs`, `session_actor/tests_runtime.rs`)
- **THEN** a client with `spike_delay` true receives the held sample at that frame, no client receives a message about the confirmation, and the aim seq has no gap

#### Scenario: End of the capture
- **WHEN** a capture ends after its 12th frame with a valid disc (`crates/oosst-station/src/camera/capture_tests.rs`)
- **THEN** the station classifies the sample of the 12th frame without the look-ahead and holds no sample

### Requirement: FR-DET-010 Gap handling
The tracker SHALL break the trace polyline when valid samples are more than `trace.gap_break_ms` apart (auto: max(40 ms, 3.5 frame periods)). It SHALL flag a join across a gap of at most `trace.interp_max_ms` (auto: 2.5 frame periods) for dashed drawing. Metrics SHALL fill only such gaps, by linear interpolation, with the flag `INTERPOLATED`.

Priority: M (Must) · Milestone: M2 · Ref: 08 §6.3 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** at 100 fps the tracker gets a 20 ms gap after frame 5 and a 30 ms gap after frame 7 (`crates/oosst-core/src/vision/tracker_tests.rs`)
- **THEN** only frame 7 has `interpolated_join`, frame 10 has no `interpolated_join` and no `segment_start` because 30 ms is below the 40 ms gap break, and the metric samples fill only frame 6

#### Scenario: Short gap is joined dashed
- **WHEN** the tracker releases a valid sample after a gap of at most interp_max_ms
- **THEN** the aim message carries the interpolated_join flag and the live trace draws that join as a dashed line

#### Scenario: Long gap breaks the polyline
- **WHEN** the gap is longer than gap_break
- **THEN** the sample carries segment_start and the live trace draws no line across the gap

#### Scenario: Metric fill and gap break limits
- **WHEN** the metric samples are made at 100 fps, and the aiming state machine gets rejected frames longer than the gap break (`crates/oosst-core/src/vision/gaps.rs`, `crates/oosst-core/src/vision/aiming.rs`)
- **THEN** one missing frame (20 ms) is filled at the midpoint with only the `INTERPOLATED` flag and two missing frames (30 ms) are not filled, and the next valid sample after the gap break has `segment_start`

#### Scenario: Join flag on the wire and in the trace
- **WHEN** a camera sample with `interpolated_join` reaches the session actor and the live trace (`crates/oosst-station/src/session_actor/tests_runtime.rs`, `crates/oosst-core/src/trace.rs`)
- **THEN** only that `aim` record has `INTERP_JOIN`, the binary record keeps the bit, the trace draws that segment as interpolated, and the flag never joins across a 500 ms break

### Requirement: FR-DET-011 Client-side display smoothing
The client SHALL offer One-Euro display smoothing (`display.smoothing`, default off; minimum cutoff 8 Hz, β 0.02) from the core through WASM. The filter SHALL be causal and SHALL start again at each path break. It SHALL change only the drawn path, never the raw, stored or scored samples.

Priority: S (Should) · Milestone: M5 · Ref: 08 §6.5 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the core renders a trace with fast tremor and one path break with `one_euro` and with `off` (`crates/oosst-core/src/smoothing.rs`)
- **THEN** the smoothed vertices equal the One-Euro output, `off` gives the raw samples, the raw samples do not change, the roughness is below half of the raw roughness, the first sample after the break stays raw, and the filter output of the first 40 samples equals the start of the full output

#### Scenario: Web output equals the core
- **WHEN** the web styles the fixture trace through WASM (`web/src/traceSmoothing.test.ts`)
- **THEN** the `one_euro` vertices equal the core fixture `testdata/display/trace_smoothing.json`, and `off` and the plain render give the raw samples

#### Scenario: Smoothing checkbox
- **WHEN** the user checks "Smooth the drawn trace" during a hold of 151 samples (`web/e2e/ui.spec.ts`)
- **THEN** the canvas shows `data-smoothing` `one_euro`, the client stores `smoothing` `one_euro`, the drawn path covers fewer pixels, and the canvas still has 151 trace points

### Requirement: FR-DET-012 Debug outputs on demand
The station SHALL make debug data only on a client request: per-frame vectors (ROI, prediction, candidates per method, fused circle, method bits, calibrated centre), D2 edge points with their inlier state, and a D1 mask PNG thumbnail at most 5 fps, encoded outside the vision thread. Without a request it SHALL do no debug work.

Priority: M (Must) · Milestone: M6 · Ref: 08 §8.2 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the default cascade runs with `DebugRequest::ALL` (`crates/oosst-core/src/vision/debug_tests.rs`)
- **THEN** the result is the same as without the request, one take ends the request, the call has the ROI, the fused circle, the bits D1 and D2 and the candidates, the mask is at most 160 px and shows the disc, and D2 gives at least 50 edge points, at least 90 % of them inliers within 1.5 px of the radius

#### Scenario: Debug vectors follow the preview
- **WHEN** a client sends preview.config with debug set to roi, edges or all
- **THEN** the station sends per-frame debug vectors (ROI, prediction, candidates per method, fused circle, method bits) and the UI draws them over the preview

#### Scenario: Mask thumbnail is rate limited
- **WHEN** a client requests debug mask
- **THEN** the station sends a threshold-mask PNG thumbnail at no more than 5 fps, encoded outside the vision thread

#### Scenario: No debug cost without a request
- **WHEN** no client requests debug data
- **THEN** the vision thread does no debug collection and the debug frame counter stays at zero

#### Scenario: Station debug channel
- **WHEN** the station runs the simulated camera and a client sends `preview.config` with `all` and then `raw` (`crates/oosst-station/tests/debug_channel.rs`, `crates/oosst-station/src/camera/debug.rs`)
- **THEN** the debug frame counter is 0 before the request, at least 10 `preview.debug` messages come in 2 s with the ROI, the candidates, the edge lists and the centre (319.5, 239.5), at most 11 mask PNGs come, `raw` stops the counter, and at 100 fps for 2 s the preview sends 50 messages with 10 masks

#### Scenario: Debug overlay in the UI
- **WHEN** the user selects the debug views on the simulated 160×120 camera preview (`web/e2e/devices.spec.ts`)
- **THEN** the debug frame counter does not grow before the selection, `all` draws the ROI, the mask and the centre (79.5, 59.5), `edges+fit` draws inlier edge points and the fit without a mask, `mask` draws the mask, and `raw` removes the overlay

### Requirement: FR-DET-013 All detection parameters adjustable live, with immediate effect
Each detection parameter of `08` §11 SHALL have a Settings control that takes its range and default from the settings schema. The station SHALL use a changed value from the next frame without a restart and SHALL keep the tracking state. The detection counters SHALL restart only when the detection settings change.

Priority: M (Must) · Milestone: M6 · Ref: 08 §11 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the station builds its detector from changed settings (`crates/oosst-station/src/camera/platform/tests.rs`)
- **THEN** `d2.rays` 24 gives 12 to 24 D2 edge points instead of more than 24, `d3.min_contrast` 255 makes the D3 probe find nothing, a fixed D1 threshold of 20 makes the D1 probe find nothing, and a change of `trace.gap_break_ms` only does not restart the detection counters

#### Scenario: Each parameter has a control
- **WHEN** the settings coverage and parameter tests read the schema (`web/src/settingsCoverage.test.ts`, `web/src/detectorParameters.test.ts`)
- **THEN** each schema key has a control or a listed exemption, there is one field for each `d2.*` and `d3.*` key, and the fields take the kind, range and default from the schema (for example `d2.rays` 24 to 360, default 90)

#### Scenario: Parameters are applied from the Settings page
- **WHEN** the user changes D2 and D3 parameters, the tracking tolerances and the fixed dark threshold in Settings (`web/e2e/live.spec.ts`)
- **THEN** an out-of-range rays value 400 is not sent, "Apply parameters" shows "Applied. The station uses these values from the next frame." and the station holds rays 120, `fixed_radius` on and `min_contrast` 40, the radius tolerance 15 and the gap break 150 ms are stored, the threshold 999 is clamped to 255, and each reset restores the defaults

#### Scenario: Changed gate in a running pipeline
- **WHEN** the simulated camera runs and the user changes `gate.min_confidence` to 1 and then back to the default (`web/e2e/devices.spec.ts`)
- **THEN** the station rejects the next frames for their confidence, then accepts frames again, and the frame counter continues

#### Scenario: A changed gate keeps the tracking state
- **WHEN** the tracker gets a `gate.min_confidence` of 0.7 after 10 valid samples with the confidence 0.6, and then the default again (`crates/oosst-core/src/vision/tracker_tests.rs`)
- **THEN** the state and the counters do not change with the settings, the next sample has the flag `REJ_CONFIDENCE`, the first sample after the default is valid, and the episode stays open without a second start

### Requirement: FR-DET-014 Live results and counters per detection method
Settings → Detection methods SHALL show, for each detector, a live result (centre, radius, confidence, time) and how often it ran, found the disc and gave the result. It SHALL show the rejection counters by reason and a graph of the disc radius of the last 10 s with its spread. The station SHALL report the counters of the fused detector and of the tracker gates.

Priority: S (Should) · Milestone: M6 · Ref: 13 §7.3 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the station performance data reports 200 detection calls with 640 µs per call, D1 that ran in 200 calls at 210 µs, D3 that ran in 20 calls at 1500 µs, and 80 % of the new frames that fail the confidence gate (`web/e2e/live.spec.ts`)
- **THEN** the Detection cost panel shows "Measured with cascade D1/D3 → D2 over 200 detection calls" and "640 µs per call", D1 "100 %" and "210 µs", D3 "10 %" and "1.50 ms", no D4 row, and the warning "80 % of frames fail"

#### Scenario: Station detection snapshot
- **WHEN** the station runs its detector 4 times with `cascade_refine` false (`crates/oosst-station/src/camera/platform/tests.rs`)
- **THEN** the snapshot shows 4 calls and 4 fused results, D1 with 4 runs, 4 uses and a mean time above 0, D2 and D3 with 0 runs, D2 available and D4 not available

#### Scenario: Counters per method and per reason
- **WHEN** the fused detector and the tracker gates run (`crates/oosst-core/src/vision/fusion_config_tests.rs`, `crates/oosst-core/src/vision/tracker_tests.rs`)
- **THEN** 3 cascade calls count D1 3 runs and 0 hits, D3 3 runs, hits and uses, and a mean time of 10 µs for each 10 µs tick, the counters reset and restore, and the tracker counts rejections by confidence, radius, jump and no candidate

#### Scenario: Radius history of the station
- **WHEN** the station gets 12 s of valid samples at 250 fps with the radius 50 px and one frame with 60 px (`crates/oosst-station/src/camera/radius_tail.rs`)
- **THEN** the answer has 500 bins of 20 ms for the last 10 s, the median 50 px, the spread 0 and the limit 0.02, the bin of the wrong frame has the smallest radius 50 px and the largest radius 60 px, and the samples leave the answer after 10 s

#### Scenario: Radius graph of a running camera
- **WHEN** the preview of the simulated camera runs and the user opens Settings → Detection (`web/e2e/devices.spec.ts`, `web/src/radiusRenderer.test.ts`)
- **THEN** the graph names the median radius and the spread with the limit 2 %, it shows the band of a stable radius, and D1 and D2 show the same radius within 1 px

#### Scenario: Live result of each method
- **WHEN** the fused detector runs a cascade in which D1 finds the disc in two calls, then only D3 finds it, then no method finds it (`crates/oosst-core/src/vision/fusion_config_tests.rs`), and the station makes a snapshot of 4 calls with D1 only (`crates/oosst-station/src/camera/platform/tests.rs`)
- **THEN** each method has the selected candidate of its newest run and the number of calls since that run, a run without a disc has no candidate, a method that did not run has no result, a reset removes the results, and the snapshot of a disc at (48, 48) with the radius 20 px shows this result for D1 within 0.5 px

#### Scenario: Live results and rejection rates on the page
- **WHEN** the performance data has a D1 run without a disc, a D2 result of the last call, a D3 result that is 12 calls old, and the tracker counters (`web/e2e/live.spec.ts`)
- **THEN** D1 shows "No disc", D2 shows its centre, radius and confidence, D3 shows its result with "12 calls ago", and the tracking diagnostics show the rate of valid frames and the rejection rates for no disc, confidence, radius and jump

#### Scenario: Image without a target
- **WHEN** the cascade runs on blank paper with a light gradient of 0 to 80 levels, and on a black disc with a contrast of 10 levels, and the tracker gets discs with the confidences 0, 0.02, 0.08, 0.4 and 0.9 (`crates/oosst-core/src/vision/robustness_tests.rs`, `crates/oosst-core/src/vision/tracker_tests.rs`), and then all frames of the performance data have only a faint disc (`web/e2e/live.spec.ts`)
- **THEN** the paper gives a confidence below 0.025 and the disc above 0.075, the tracker counts 4 confidence rejections of which 2 are faint, and the page shows "No target in view" and no confidence warning

### Requirement: FR-DET-020 Detection in very dim light
When the noise level is at least 1/8 of the median grey level of the search area, `detector.noise_filter = auto` SHALL use at least the light filter. When a D2 result is weak and the disc contrast is at least 3.5 noise levels, D2 SHALL fit again with a minimum edge gradient of 0.1 of the contrast per px, if this is less than `d2.min_gradient`, and SHALL use the better result.

Priority: M (Must) · Milestone: - · Ref: 08 §4.2, §4.4

#### Scenario: Very dim target
- **WHEN** a 640×360 frame shows a disc with the paper level 20 or 28 and the black level 8 or 11, with noise σ 2 to 8, and the edge is sharp or has a blur of 1.5 px (`crates/oosst-core/src/vision/dim_light_tests.rs`)
- **THEN** track mode and the full-frame search accept the disc within 1.5 px in each frame, without a calibration

#### Scenario: Noise near the limit
- **WHEN** 40 frames show a disc with the paper level 20, and the noise has σ 4 and the grain of a camera that smooths its image
- **THEN** track mode accepts the disc in each frame
- **AND** with the paper level 18 and σ 4.5 it accepts the disc in at least 28 of 40 frames

#### Scenario: Dim wall without a target
- **WHEN** a frame shows only a wall with the level 15 to 50 and noise
- **THEN** no detection is accepted

#### Scenario: Automatic noise filter
- **WHEN** the noise σ is 6 levels, and the paper level is 110 or 35
- **THEN** `auto` uses no filter for the first image and the light filter for the second one

### Requirement: FR-DET-015 Full-frame search in two steps
A full-frame search SHALL find possible discs in an image of block means, and confirm at most 4 with the configured detector in the full frame. The reduction SHALL keep the smallest permitted disc and 320 px of width. Below 960 px in width, a search that finds nothing SHALL search the full frame. A camera stream without an accepted disc SHALL do this, and confirm each possible disc, at least each third time. The scale lock SHALL use this search.

Priority: M (Must) · Milestone: - · Ref: 08 §3

#### Scenario: Dim room with noise
- **WHEN** a 1920×1080 frame shows a disc of 85 px or 40 px on a card in a dim room with dark and light objects and noise σ 15, with and without a locked scale (`crates/oosst-core/src/vision/search_tests.rs`)
- **THEN** the search finds the disc within 0.6 px with a confidence of at least 0.7, and the detector searches at most 4 areas

#### Scenario: Disc at the frame edge and no disc
- **WHEN** 30 % of the disc is outside the frame, and then the room has no disc
- **THEN** the search finds the disc within 1 px with `border_touch`, and gives no candidate above `gate.min_confidence` for the room without a disc

#### Scenario: Small frame
- **WHEN** a 640×480 frame shows the disc, and then a blank 640×480 frame follows
- **THEN** the centre of the disc has the accuracy of the detector on the full frame, and the detector searches the full blank frame

#### Scenario: Camera stream without a disc
- **WHEN** a 640×480 camera stream shows no disc, and then a disc that only the direct search finds (`crates/oosst-core/src/vision/search_tests.rs`)
- **THEN** the direct search runs on each third frame, it finds the disc at most two frames after its first frame, and it then runs on each frame until the next miss
- **AND** with an open debug view, the direct search runs on each frame without a find (`crates/oosst-station/tests/debug_channel.rs`)

#### Scenario: Camera stream with wrong objects
- **WHEN** a 640×480 camera stream with a locked scale shows four round objects that the gate refuses, and then a disc with less contrast takes the place of one of them (`crates/oosst-core/src/vision/search_tests.rs`)
- **THEN** the search confirms 4 areas in the first frame and 2 areas in each later frame, it finds the disc at most two frames after its first frame, and the first search after the next loss confirms 4 areas

### Requirement: FR-DET-016 Noise filter in front of the detectors
The fused detector SHALL filter the search area with a symmetric kernel before all methods, as `detector.noise_filter` selects: `off`, `light`, `strong` or `auto` (default). `auto` SHALL measure the noise in the search area and SHALL leave an image with a noise σ of 4 levels unchanged. The filter SHALL use one frame only. The preview, the image quality and a recording SHALL use the frame without the filter.

Priority: M (Must) · Milestone: - · Ref: 08 §4.4

#### Scenario: Dim light
- **WHEN** 24 frames show a disc of 85 px with paper 110, black 30 and noise σ 25, or paper 70, black 30 and σ 15 (`crates/oosst-core/src/vision/denoise_tests.rs`)
- **THEN** `auto` gives an accepted detection in each frame with the Otsu and the adaptive threshold, with an RMS error below 0.3 px or 0.4 px, and without the filter the adaptive threshold accepts fewer than 12 of 24 frames of the second case

#### Scenario: Automatic selection
- **WHEN** the noise σ is 4, 11 and 25 levels
- **THEN** `auto` uses no filter, the light filter and the strong filter

#### Scenario: Setting on the Detection page
- **WHEN** the user opens Settings → Detection in the advanced mode and selects a noise filter (`web/src/settingsField.test.tsx`)
- **THEN** the form "Target search" sends `detector.noise_filter` to the station at once

### Requirement: FR-DET-017 Radius limits of the user
With `d1.radius_limits` = `manual`, all searches SHALL accept only discs with a radius from `d1.r_min_pct` to `d1.r_max_pct`, also with a locked scale. With `auto` (default), a locked scale SHALL give the limits. A calibrated radius outside the manual limits SHALL not be used by the tracker, and the Detection page SHALL show a note. The user SHALL be able to enter the limits in px or in % of the image width.

Priority: M (Must) · Milestone: - · Ref: 08 §4.1

#### Scenario: Two dark discs
- **WHEN** a 1920×1080 frame has a disc of 60 px and a disc of 150 px with more contrast, and the manual limits are 2.6 % and 3.6 % of the image width (`crates/oosst-core/src/vision/search_tests.rs`)
- **THEN** the search finds the disc of 60 px and not the disc of 150 px

#### Scenario: Wrong calibration
- **WHEN** the calibrated radius is 85 px and the manual limits exclude it
- **THEN** the tracker uses no expected radius, its samples get `SCALE_UNLOCKED`, and the Detection page shows the calibrated radius and the limits in a note

#### Scenario: Input in px
- **WHEN** the user clicks "Use px" with a camera mode of 1920 px width and enters 60 (`web/src/frameWidth.test.tsx`)
- **THEN** the station gets 3.125 % of the image width

#### Scenario: Circles on the preview
- **WHEN** the mode is `manual` and the camera preview of the Detection page is on (`web/src/radiusLimits.test.tsx`)
- **THEN** the preview shows two circles with the minimum and the maximum radius

### Requirement: FR-DET-019 Threshold of a searched area
In a full-frame search, D1 SHALL start in each area with the threshold that found the possible disc, and SHALL NOT store the result. Track mode SHALL start with the threshold of the accepted disc. A search for an unknown disc SHALL stop at the first disc that the tracker gates accept. The search SHALL NOT use a threshold that only divides noise.

Priority: M (Must) · Milestone: - · Ref: 08 §3

#### Scenario: Change of the light
- **WHEN** the tracker follows a target in bright light, then sees a bright wall for 300 ms, and then a target in dim light (`crates/oosst-core/src/vision/search_threshold_tests.rs`)
- **THEN** the first frame with the dim target has a valid sample, and each sample is within 0.3 px without a second search in track mode

#### Scenario: Search during track mode
- **WHEN** a search for a better disc (FR-TRK-008) measures areas with other light
- **THEN** the threshold of the tracked disc does not change

#### Scenario: Three equal targets
- **WHEN** a frame shows three equal targets
- **THEN** the search for an unknown disc measures one of them, and the search for a better disc measures all three

#### Scenario: Noise in blank paper
- **WHEN** a frame shows only paper with noise σ 30
- **THEN** the search has no possible disc

### Requirement: FR-DET-021 Large disc with a soft edge
When a D2 result is weak, the disc radius is at least 56 px and the edge is not sharp, D2 SHALL fit again on an image in which each pixel is the mean of a block of pixels and the radius is at least 28 px. D2 SHALL use the better result. It SHALL use the second result only when its RMS residual is at most 2.5 % of the radius.

Priority: M (Must) · Milestone: - · Ref: 08 §4.2

#### Scenario: More pixels
- **WHEN** a frame shows a disc with the paper level 60, the black level 18, noise σ 4 and an edge blur of 5 % of the radius, and the radius is 40, 80, 120 or 170 px (`crates/oosst-core/src/vision/soft_edge_tests.rs`)
- **THEN** track mode accepts the disc within 1 % of the radius, without a calibration

#### Scenario: Camera out of focus
- **WHEN** a disc with a radius of 170 px, the paper level 200 and the black level 40 has an edge blur of 18 % of the radius
- **THEN** track mode accepts the disc within 1 % of the radius

#### Scenario: Soft shadow
- **WHEN** a dark ellipse has a soft edge and an axis ratio of 0.7 to 0.88
- **THEN** track mode does not accept it

### Requirement: FR-DET-018 Selection of the disc among other objects
The full-frame search in two steps (FR-DET-015) SHALL order the possible discs by their shape and contrast, with more weight for the shape. It SHALL also search below a second threshold that divides the darker class. A result that the tracker gates refuse SHALL come after each result that they accept.

Priority: M (Must) · Milestone: - · Ref: 08 §3

#### Scenario: Round objects in the room
- **WHEN** a 1920×1080 frame shows the disc on a card and 8 dark objects with an axis ratio of 0.75 to 0.92, on a wall that is as bright as the paper (`crates/oosst-core/src/vision/search_clutter_tests.rs`)
- **THEN** the first result is the disc within 1 px, with and without a locked scale

#### Scenario: Wall brighter than the paper
- **WHEN** the wall has the level 160 and the paper has the level 110
- **THEN** the first result is the disc, and not the card

#### Scenario: Object that the gate refuses
- **WHEN** the scale is locked, and a round object with the highest contrast has a radius that is 21.5 % too large
- **THEN** the first result is the disc

#### Scenario: Card and disc with the same centre
- **WHEN** the wall has the level 200, the paper 58 and the black 22, so the card and its disc are one dark object below the first threshold (`crates/oosst-core/src/vision/search_threshold_tests.rs`)
- **THEN** the first result has the radius of the disc within 0.5 px
