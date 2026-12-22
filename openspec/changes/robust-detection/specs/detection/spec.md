# Detection: delta of robust-detection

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
- **THEN** without a ring-line ratio `k_close` is 5, the ratio 0.03 gives 5 at r 50 px and 31 at r 1000 px, `d1.k_close` 7 gives 7, r_expected 40 px gives the limits 30 to 50 px, and without a scale the limits are `d1.r_min_pct` and `d1.r_max_pct` of the frame width (10.24 px and 576 px at 1280 px with the defaults 0.8 and 45, half of them at 640 px)

### Requirement: FR-DET-002 D2 radial edge circle fit
D2 SHALL cast `d2.rays` rays from an initial estimate, take the strongest dark-to-light edge on each ray, reject weak, out-of-frame and ambiguous rays, and fit a circle with RANSAC, a Taubin fit and Gauss-Newton steps. The inlier tolerance SHALL be `d2.inlier_tol_pct` of the frame width plus 5 % of the radius. With `d2.fixed_radius` = `auto` and a locked scale, it SHALL measure the radius of a disc with a coverage of at least 0.75, and SHALL hold the locked radius only below that coverage. A partial disc with a free radius SHALL not give a valid result.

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

#### Scenario: Locked radius that is not exact
- **WHEN** the scale is locked and the locked radius is 0.84 to 1.1 times the real radius of a full disc of r 30, 50, 79.3 and 169.5 px (`crates/oosst-core/src/vision/robustness_tests.rs`)
- **THEN** the cascade gives the real radius within 0.2 px, a centre error of at most 0.05 px and a confidence of at least 0.9

#### Scenario: Coverage limit with a held and a free radius
- **WHEN** D2 refines a noise-free disc with fewer than 36 rays, so that each ray covers its own 10° of the circle (`crates/oosst-core/src/vision/d2_tests.rs`)
- **THEN** with a held radius 12 rays (coverage 0.33) give no valid fit and 13 rays (0.36) give a valid fit, with a free radius 21 rays (0.58) give no valid fit and 22 rays (0.61) give a valid fit, and `detect` gives a candidate only for a valid fit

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
