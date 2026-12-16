## MODIFIED Requirements

### Requirement: FR-DET-008 Validity gates (confidence, radius, jump), with reasons recorded
A fused detection SHALL be valid only when its confidence is at least `gate.min_confidence`, its radius is within `gate.radius_pct` of r_expected (locked scale only), and its jump from the prediction is at most max(`gate.jump_pct` · W / 100, `gate.v_max_mm_s`·Δt·s), where W is the width of the frame in px. A rejected sample SHALL keep its reason flags and SHALL have no position.

Priority: M (Must) · Milestone: M2 · Ref: 08 §6.1 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** a tracker with a locked scale (r_expected 20 px, 2 px/mm, 40 px jump per 10 ms frame) gets confidence 0.3, radius 24 px, a 45 px jump, no candidate, and radius 30 px with confidence 0.1 (`crates/oosst-core/src/vision/tracker_tests.rs`)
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
- **WHEN** `gate.jump_pct` is 0.5 and the scale is not locked, and the frames are 1280 px wide, then 640 px wide (`crates/oosst-core/src/vision/tracker_tests.rs`)
- **THEN** the jump limit is 6.4 px at 1280 px and 3.2 px at 640 px

#### Scenario: Stored pixel values are converted
- **WHEN** a stored settings file has `gate.jump_px` 6 (the former default), or `gate.jump_px` 12 with a saved camera mode 640 px wide, or `gate.jump_px` 12 with no saved mode (`crates/oosst-core/src/settings/tests.rs`, `crates/oosst-station/src/app_settings.rs`)
- **THEN** `gate.jump_pct` is 0.5, 1.875 and 0.9375, the file loads with its other values, and the station logs each converted key with the old and the new value; `d1.r_min_px`, `d1.r_max_px` and `d2.inlier_tol_px` convert in the same way

