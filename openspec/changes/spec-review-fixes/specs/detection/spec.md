## MODIFIED Requirements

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
- **THEN** without a ring-line ratio `k_close` is 5, the ratio 0.03 gives 5 at r 50 px and 31 at r 1000 px, `d1.k_close` 7 gives 7, r_expected 40 px gives the limits 30 to 50 px, and without a scale the limits are `d1.r_min_px` and `d1.r_max_px`

### Requirement: FR-DET-002 D2 radial edge circle fit
D2 SHALL cast `d2.rays` rays from an initial estimate, take the strongest dark-to-light edge on each ray, reject weak, out-of-frame and ambiguous rays, and fit a circle with RANSAC, a Taubin fit and Gauss-Newton steps. With a locked scale it SHALL fit only the centre. A partial disc with a free radius SHALL not give a valid result.

Priority: M (Must) · Milestone: M2 · Ref: 08 §4.2 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** D2 refines 24 seeded base discs (r 50 px, blur σ 1 px, noise σ 4 levels) in 160×160 frames from an estimate up to 3 px off with a radius up to 2 px off (`crates/oosst-core/src/vision/d2_tests.rs`)
- **THEN** the centre RMS is at most 0.03 px with a free and with a locked radius, 2 px ring lines and pellet holes give a bias and an RMS of at most 0.05 px, MJPEG quality 70 gives an RMS of at most 0.1 px, and a 40-level gradient gives a bias of at most 0.1 px

#### Scenario: Partial disk
- **WHEN** 40 % of the disc is outside the frame (`crates/oosst-core/src/vision/d2_tests.rs`)
- **THEN** with a locked radius the maximum error is at most 0.2 px, also from an estimate 0.25R into the frame with radius 0.8R, the fit is valid with a fixed radius, `border_touch` and out-of-frame rays, and with a free radius the fit is not valid and D2 gives no candidate

#### Scenario: Rays, quality and inputs
- **WHEN** D2 runs on a full disc, a blank frame and without an estimate (`crates/oosst-core/src/vision/d2_tests.rs`)
- **THEN** it casts 90 rays, finds at least 85 inliers, a coverage above 0.99, a residual below 0.2 px, a contrast of 175 ± 15 and a radius within 0.1 px, the confidence is the inlier fraction × (1 − residual/1.5), a blank frame gives no valid fit with each ray weak, out of frame or ambiguous, and a prediction gives a result only together with r_expected

#### Scenario: Outliers and determinism
- **WHEN** D2 meets an extra dark disc on the edge band, a 0.15R pellet hole near the edge, a track ROI that cuts the disc, and the same input two times (`crates/oosst-core/src/vision/d2_tests.rs`)
- **THEN** the extra disc gives an RMS of at most 0.05 px, the large hole gives a bias of at most 0.05 px, the cut ROI gives `border_touch` and an error below 0.2 px, and the two results are equal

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

### Requirement: FR-DET-006 Candidate scoring when several blobs qualify
When several candidates qualify, the detector SHALL select the highest score 0.4·confidence + 0.3·size_score + 0.3·proximity_score. The proximity score SHALL be 0.5 without a prediction and SHALL use the candidate radius as the scale without `r_expected`. Equal scores SHALL keep the detector order.

Priority: M (Must) · Milestone: M2 · Ref: 08 §5 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the score parts are computed (`crates/oosst-core/src/vision/select.rs`)
- **THEN** the size score is 1 for r 50 px of 50 px or without r_expected, 0.5 for 56.25 px and 0 for 70 px, the proximity score is 0.5 without a prediction, 1 − 10/80 for 10 px with r_expected 40 px, 0.9 with the candidate radius 50 px, and 0 at 300 px, and a centred candidate of confidence 0.8 scores 0.4 × 0.8 + 0.3 + 0.3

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

### Requirement: FR-DET-014 Live results and counters per detection method
Settings → Detection methods SHALL show, for each detector, a live result (centre, radius, confidence, time) and how often it ran, found the disc and gave the result. It SHALL show the rejection counters by reason. The station SHALL report the counters of the fused detector and of the tracker gates.

Priority: S (Should) · Milestone: M6 · Ref: 13 §7.3 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the station performance data reports 200 detection calls with 640 µs per call, D1 that ran in 200 calls at 210 µs, D3 that ran in 20 calls at 1500 µs, and 80 % of the new frames that fail the confidence gate (`web/e2e/live.spec.ts`)
- **THEN** the Detection cost panel shows "Measured with cascade D1/D3 → D2 over 200 detection calls" and "640 µs per call", D1 "100 %" and "210 µs", D3 "10 %" and "1.50 ms", no D4 row, and the warning "80 % of frames fail"

#### Scenario: Station detection snapshot
- **WHEN** the station runs its detector 4 times with `cascade_refine` false (`crates/oosst-station/src/camera/platform.rs`)
- **THEN** the snapshot shows 4 calls and 4 fused results, D1 with 4 runs, 4 uses and a mean time above 0, D2 and D3 with 0 runs, D2 available and D4 not available

#### Scenario: Counters per method and per reason
- **WHEN** the fused detector and the tracker gates run (`crates/oosst-core/src/vision/fusion_config_tests.rs`, `crates/oosst-core/src/vision/tracker_tests.rs`)
- **THEN** 3 cascade calls count D1 3 runs and 0 hits, D3 3 runs, hits and uses, and a mean time of 10 µs for each 10 µs tick, the counters reset and restore, and the tracker counts rejections by confidence, radius, jump and no candidate
