# NFR Accuracy Specification

## Purpose
Accuracy limits for the shot time, detection, scoring, phase timers and shot detection. Each requirement names the design document with the limits; the test methods are in `docs/design/19-testing-and-quality.md`.

## Requirements

### Requirement: NFR-ACC-001 Shot-time error after A/V calibration
The shot-time error after A/V calibration SHALL be p95 ≤ 3 ms against ground truth (synthetic and golden datasets). The synthetic regression tests SHALL hold each shot time within ±0.5 ms of the ground truth (`19` §3.3).

Priority: M (Must) · Milestone: - · Origin: `docs/archive/05-non-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the station runs `accuracy_ap10.json` with `--simulate` (GREY 640×480 at 100 fps, dry-fire clicks at −12 dBFS, audio offset 0 ms) and records a camera session
- **THEN** the session has one shot for each planned shot, each shot time is within 500 µs of the ground truth, each position is within 0.05 mm, and each `score_tenths` is within 1 tenth of the ground truth

#### Scenario: Shot time with neighbour and handling sounds
- **WHEN** the station runs `e2e_neighbour_handling.json` with an injected neighbour shot and handling noise (E2E-14)
- **THEN** each recorded shot time is within 500 µs of the ground truth

### Requirement: NFR-ACC-002 Detection accuracy of docs/08 §10
The default detection cascade SHALL meet each accuracy row of `08` §10 on synthetic 640×480 frames, for example a centre RMS error ≤ 0.03 px for a full disc of r = 50 px.

Priority: M (Must) · Milestone: - · Origin: `docs/archive/05-non-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the core accuracy tests render 20 seeded sub-pixel centres of a full disc with r = 50 px, blur σ = 1 px and noise σ = 4 levels
- **THEN** the centre RMS error is at most 0.03 px for the cascade D1 + D2 and at most 0.08 px for D1 only

#### Scenario: Other rows of 08 §10
- **WHEN** the same tests render white ring lines in the disc, 40 % of the disc outside the frame with a locked radius, MJPEG quality 70, a linear gradient of 40 levels, and a pellet hole of r = 0.04R
- **THEN** the bias is at most 0.05 px, the maximum error is at most 0.2 px, the RMS error is at most 0.1 px, the bias is at most 0.1 px with Otsu and adaptive thresholds, and the bias is at most 0.05 px

#### Scenario: One-frame impostor
- **WHEN** the tracker gets 20 frames and one frame has an impostor blob 30 px away
- **THEN** the impostor sample is not valid and has the `SPIKE` or `REJECTED` flag, and the other 19 samples are valid with an error below 0.1 px

### Requirement: NFR-ACC-003 Accuracy from a 60 px black disc
Detection SHALL meet the accuracy of `08` §10 row 1 for each black disc with a diameter of at least 60 px that fits in the image. There SHALL be no upper limit. The scale lock of the camera page and of the calibration wizard SHALL report the diameter and SHALL warn below 60 px.

Priority: M (Must) · Milestone: - · Origin: `docs/archive/05-non-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the default cascade detects 20 seeded synthetic discs of r = 30 px and of r = 125 px (`crates/oosst-core/src/vision/accuracy_tests.rs`)
- **THEN** the centre RMS error is at most 0.03 px for both radii

#### Scenario: Warning outside the range
- **WHEN** the camera scale lock finds a disc of 40 px or 339 px, or the wizard scale lock has a median radius of 29 px, 30 px or 169.5 px (`crates/oosst-station/src/camera/platform/tests.rs`, `crates/oosst-core/src/wizard/scale.rs`)
- **THEN** the camera page warns "Detected black disc is 40 px; at least 60 px is recommended" for 40 px and gives no warning for 339 px, and the wizard result has `in_range` false only for 29 px

#### Scenario: Wizard range check
- **WHEN** the wizard scale lock runs with a 119 px disc (`web/e2e/wizard.spec.ts`)
- **THEN** the step lists "Black disc 119 px wide (60 px or more)" as Pass

#### Scenario: Large disc
- **WHEN** the default cascade detects discs of r 169.5 and 210 px at 640×480, r 300 px at 1280×720 and r 450 px at 1920×1080, with and without a locked scale (`crates/oosst-core/src/vision/robustness_tests.rs`)
- **THEN** the centre error is at most 0.05 px and the confidence is at least 0.95

### Requirement: NFR-ACC-004 Exact scoring of the test vectors
The core scorer SHALL give exactly the integer score, the score in tenths and the inner-ten flag of each scoring vector of `07` Appendix B, on the native build and on the WASM build.

Priority: M (Must) · Milestone: - · Origin: `docs/archive/05-non-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the core test scores each of the 71 vectors of `data/scoring-test-vectors.json` (air rifle, air pistol, 25 m precision, 25 m rapid fire and 50 m rifle targets)
- **THEN** `score_int`, `score_tenths`, `inner_ten` and `distance_um` are equal to the vector for each vector

#### Scenario: Floating-point trap
- **WHEN** the scorer scores air rifle d = 19.75 mm and d = 21.0 mm, and air pistol d = 63.2 mm (Appendix B.2)
- **THEN** the scores are 31, 26 and 31 tenths

#### Scenario: WASM build
- **WHEN** `cargo xtask crosscheck` runs the scoring section on all bundled targets
- **THEN** the wasm32 digest is equal to the native digest

### Requirement: NFR-ACC-005 Phase timers accurate to ±10 ms over 90 minutes
Phase timers SHALL be accurate to ±10 ms over 90 minutes. The session engine SHALL count time in integer µs of the session clock and SHALL end a timed phase at its exact deadline, also when the next tick comes later.

Priority: M (Must) · Milestone: - · Origin: `docs/archive/05-non-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the session engine starts the `issf_50m_pistol_qualification` preset (15 min preparation, 90 min match) and gets one tick at 6300 s
- **THEN** the preparation phase ends at exactly 900 s, the match phase ends at exactly 6300 s, both with reason `time`, and the session is `ended`

### Requirement: NFR-ACC-006 Shot detection, own shots (golden datasets, clean conditions)
Shot detection SHALL have a recall of own shots ≥ 99 % and handling-noise false accepts ≤ 1 % on golden datasets in clean conditions. On the synthetic corpus, the gates SHALL accept each own shot and no handling noise.

Priority: M (Must) · Milestone: - · Origin: `docs/archive/05-non-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the core corpus test decides a 32 s session with the dry-fire gate settings, at 44.1 kHz and at 48 kHz, with a pink-noise bed at −60 dBFS, 10 own shots, quieter neighbour shots, thumps, rustle and a reload click while not aiming
- **THEN** exactly the 10 own shots are accepted, each onset is within 2 samples of the truth, and each other candidate is rejected with `relative_level`, `not_aiming`, `rise` or `level`

#### Scenario: Station pipeline
- **WHEN** the station runs `e2e_neighbour_handling.json` with an injected neighbour shot and handling noise (E2E-14)
- **THEN** the session has one shot for each own shot, the handling noise is a sound event `rejected` with reason `rise`, and the number of accepted sound events is the number of own shots

#### Scenario: Quiet and clipped shots
- **WHEN** quiet dry-fire clicks at −45 dBFS play with the `ultra_sensitive` preset, and a clipped shot plays with the standard settings
- **THEN** each click is accepted, and the clipped shot is accepted with its onset within 2 samples of the truth

### Requirement: NFR-ACC-007 Neighbour-shot rejection (live .22 with G7 on)
Neighbour-shot rejection SHALL be ≥ 95 % in live .22 with G7 on, and ≥ 80 % (best effort) in air and dry fire with G4 and G5 (default on) and G6. On synthetic data, G7 SHALL reject a bang without recoil motion, and G5 or G6 SHALL reject quieter or different neighbour shots.

Priority: S (Should) · Milestone: - · Origin: `docs/archive/05-non-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** with the default gates a candidate labelled `live` on a cartridge equipment profile arrives while the aim stays steady in the confirmation window (AT-SHOT-09)
- **THEN** the candidate is rejected with `no_recoil`, and an own shot whose target leaves the frame 8 ms after the shot is accepted (AT-SHOT-10)

#### Scenario: Quieter neighbours without G7
- **WHEN** the core corpus test plays a neighbour shot 16 dB below and 1.3 s after each of the own shots 4 to 10, with the default gates, at 44.1 kHz and at 48 kHz
- **THEN** no neighbour shot is accepted, and at least 5 are rejected with `relative_level`

#### Scenario: Different sound with a fingerprint
- **WHEN** a fingerprint is trained on 5 own shots, `shot.gates.fingerprint` is on, and a neighbour of the same level but a different sound arrives with G5 off
- **THEN** a new own shot is accepted with a similarity of at least 0.6, and the neighbour is rejected with `fingerprint`
