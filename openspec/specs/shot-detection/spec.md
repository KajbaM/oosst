# Shot Detection Specification

## Purpose
Detection of shots from the audio: onset detection, features, gates G1 to G7, decision timing, shot time and position, snippets, the audio meter, fingerprints and the sound event log. Narrative and algorithms: `docs/design/09-shot-detection-and-av-sync.md`.

## Requirements

### Requirement: FR-SHOT-001 Onset detection
The core onset detector SHALL find the sound candidates: a 2nd-order Butterworth high-pass at `audio.hp_hz`, a peak envelope with τ = 5 ms, a noise floor that is the 20th percentile of 10 ms frames over 2 s, and a trigger at `max(audio.abs_threshold_db, nf_db + audio.snr_margin_db)`. Sample gaps SHALL be filled or restart the detector, and be counted. Constant noise SHALL NOT stop the detector.

Priority: M (Must) · Milestone: M3 · Ref: 09 §3 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** a 1000 Hz high-pass filters sines at 44.1 kHz and at 48 kHz
- **THEN** the gain is −3.01 dB ± 0.05 dB at 1000 Hz, −24.1 dB ± 0.3 dB at 250 Hz, below −27 dB at 200 Hz and 0 dB ± 0.05 dB at 8000 Hz, and `audio.hp_hz` 0 passes the input unchanged

#### Scenario: Envelope and noise floor
- **WHEN** the envelope follows a sample of 0.5 and then 240 samples of silence at 48 kHz
- **THEN** the envelope is 0.5 at once and 0.5 × e⁻¹ after 5 ms, and a 2 s bed of 80 % frames at −40 dBFS gives a noise floor of −40 dBFS that the 300 ms after a candidate do not change

#### Scenario: Trigger follows the noise floor
- **WHEN** a 4 kHz bed at −40 dBFS plays with `audio.abs_threshold_db` −60
- **THEN** the trigger level is the noise floor + 20 dB, a click 15 dB above the bed gives no candidate, and a click 30 dB above the bed gives one candidate

#### Scenario: Low-frequency thump (AT-SHOT-02)
- **WHEN** a 200 Hz thump at −10 dBFS plays at 44.1 kHz or 48 kHz
- **THEN** no candidate is accepted (reason `level` or `rise`), and with `audio.hp_hz` 0 the candidate is rejected with reason `rise`

#### Scenario: Gaps are filled or restart the detector
- **WHEN** the sample index jumps by 4000 samples, and later by 2 s during a candidate
- **THEN** the first gap is filled with silence and the candidate completes, the second gap restarts the detector and aborts the candidate, and `gaps`, `gap_samples`, `restarts`, `aborted`, `stale` and `non_finite` count each case

#### Scenario: A noise that starts and stays
- **WHEN** a noise with an envelope of about −28 dBFS starts after a quiet time and does not stop, and 3 s later three clicks at −1 dBFS play, with an SNR margin of 20 dB, 12 dB and 3 dB (`crates/oosst-core/src/audio/onset.rs`)
- **THEN** each click is a candidate, and with 20 dB and 12 dB the noise counts one late re-arm

#### Scenario: Change of the high-pass
- **WHEN** `audio.hp_hz` changes while the microphone signal has a DC offset of 0.2
- **THEN** the detector gives no candidate

### Requirement: FR-SHOT-002 Sample-accurate onset refinement and the session-clock onset time
The detector SHALL refine each onset to the first sample in [n_trig − 5 ms, n_peak] where |y| reaches `audio.onset_fraction` × the peak within 10 ms after the trigger. The station SHALL map the onset sample to the session clock with the audio clock model `t(n) = a + b·n`.

Priority: M (Must) · Milestone: M3 · Ref: 09 §3 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** a synthetic click with a 1 ms rise at −10 dBFS plays at a known sample in pink noise at −70 dBFS, at 44.1 kHz and at 48 kHz (AT-SHOT-01)
- **THEN** the detector gives one candidate, its onset is at most 1 sample from the first sample where the high-passed waveform reaches 0.3 × the peak, and `peak_db` is −10 dB ± 0.6 dB

#### Scenario: Re-arm after a candidate
- **WHEN** two clicks at 0.3 amplitude play 20 000 samples apart at 48 kHz
- **THEN** the detector gives two candidates, each onset is 0 to 4 samples after the click start, and the trigger and peak samples are not before the onset

#### Scenario: Onset time on the session clock
- **WHEN** the clock model gets 2400 periods of 256 samples with a 50 ppm crystal drift, ±1 ms callback jitter and a 30 ms stall every 100 periods
- **THEN** the stalls are outliers, the fitted drift is 50 ppm ± 20 ppm, and the mapped time of a sample is within 100 µs of the true time

### Requirement: FR-SHOT-003 Candidate feature extraction
The detector SHALL compute the features of each candidate over [n0 − 5 ms, n0 + 60 ms]: `peak_db`, `rise_ms`, `decay_ms` (capped at the window end), `crest`, `bands_db` of 5 octave bands (a band above Nyquist is omitted), `centroid_hz`, `zcr` and `snr_db`. The spectrum SHALL be the power spectrum of the Hann-windowed, zero-padded window.

Priority: M (Must) · Milestone: M3 · Ref: 09 §4 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** a 3 kHz tone of amplitude 0.5 with a 1 ms attack starts at the onset at 48 kHz, with a noise floor of −60 dBFS
- **THEN** the window has 3120 samples with 240 before the onset, `peak_db` is 20·log10(0.5) ± 0.01 dB, `snr_db` is `peak_db` + 60, `rise_ms` is between 0.5 ms and 1.2 ms, `decay_ms` is above 58 ms and at most 60 ms, `centroid_hz` is 3000 Hz ± 200 Hz, and the 2–4 kHz band is above −0.5 dB

#### Scenario: Impulse at a low sample rate
- **WHEN** a single impulse of 0.8 is at the onset at 16 kHz
- **THEN** `rise_ms` is 0, `decay_ms` is 11.5 ms ± 0.2 ms (20 dB below the peak), the 4–8 kHz band is present and the 8–16 kHz band is omitted

#### Scenario: FFT
- **WHEN** the core FFT transforms a test signal
- **THEN** the result matches a direct DFT

#### Scenario: Rise time in noise
- **WHEN** 40 sharp clicks, and then 40 sounds with an attack of 20 ms, play about 16 dB above the noise with the thresholds of `ultra_sensitive` (`crates/oosst-core/src/audio/onset.rs`)
- **THEN** at least 90 % of the clicks have a `rise_ms` of at most 3 ms, and at least 90 % of the slow sounds have a `rise_ms` above 5 ms

### Requirement: FR-SHOT-004 Gates G1–G7 with plain names
The core SHALL decide each candidate with the stages G1 to G7 in order. Each stage SHALL have one switch `shot.gates.<name>` (default: G1 to G5 and G7 on, G6 off). G7 SHALL check only a live candidate with the fire mode `cartridge`. The decision SHALL keep each stage status, and the first failing enabled stage SHALL be the rejection reason. Audio presets SHALL force their stages on.

Priority: M (Must) · Milestone: M3/M4 · Ref: 09 §5 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** a candidate with a rise of 6 ms arrives while the session is paused and the aim is not on the target, with the default gates
- **THEN** the reason is `paused`, the statuses of G2 and G4 are also `fail`, and with `shot.gates.session` off the reason is `rise` with a detail that contains "Rise 6.00 ms"

#### Scenario: Clean shot
- **WHEN** a clean candidate labelled `dry` at −10 dBFS arrives with the default gates, without accepted shots, and then a clean candidate labelled `live` with the fire mode `air`
- **THEN** each is accepted with the statuses `pass` for G1 to G4, `skipped` for G5 (fewer than 3 accepted shots), `off` for G6 and `skipped` for G7

#### Scenario: Synthetic acceptance tests
- **WHEN** the station decider with the default gates gets a click with less than 300 ms of tracking (AT-SHOT-03), a click 120 ms after an accepted shot (AT-SHOT-05), and a click 15 dB below the median of the accepted shots after three accepted shots (AT-SHOT-04)
- **THEN** the reasons are `not_aiming`, `refractory` and `relative_level`; with `shot.gates.aiming` and `shot.gates.relative_level` off only the click after 120 ms is rejected (`refractory`)

#### Scenario: Relative level margin
- **WHEN** the median `peak_db` of the last 5 accepted shots is −10.5 dBFS with the default gates
- **THEN** a candidate 14.5 dB below the median is rejected with `relative_level`, a candidate 11 dB below is accepted (margin 12 dB), and with `shot.gates.relative_level` off the first candidate is accepted

#### Scenario: Deleted loud sounds
- **WHEN** two sounds of a neighbour at −2 dBFS and one own shot at −15 dBFS are accepted, the next own shot is rejected with `relative_level`, and the user deletes the first two shots and counts the rejected sound as a shot
- **THEN** the next own shots at −15 dBFS are accepted, and a sound at −29 dBFS is rejected with `relative_level`

#### Scenario: Motion confirmation G7
- **WHEN** with the default gates a candidate labelled `live` with the fire mode `cartridge` has a steady aim (AT-SHOT-09), the target leaves the frame 8 ms after the shot (AT-SHOT-10), or a raw detection jumps faster than 300 mm/s in the confirmation window; and a `dry` candidate and a `live` candidate with the fire mode `air` have a steady aim
- **THEN** the first is rejected with `no_recoil` and G7 `fail`, the next two are accepted with G7 `pass`, the dry and the air candidates are accepted with G7 `skipped`, and with `shot.gates.recoil` off the first is accepted with G7 `off`

#### Scenario: Presets
- **WHEN** the user selects the `ultra_sensitive` preset, then `live_cartridge`, then `standard`
- **THEN** `ultra_sensitive` forces G4 and G6 on and writes −50 dBFS, 12 dB and 5 ms, `live_cartridge` writes −20 dBFS, 800 ms and `shot.gates.recoil` on, and `standard` restores the default audio and shot settings

#### Scenario: Fire mode comes from the session
- **WHEN** a session with an `air_pistol` equipment profile has accepted shots labelled `dry` and `live` (`crates/oosst-station/src/session_actor/tests_sound.rs`)
- **THEN** each decision uses the one gate set `shot.gates.*`, each shot stores its own fire mode (`dry` or `air`), and the session stores the fire mode `mixed` (FR-SHOT-015)

#### Scenario: Stored gate settings are converted
- **WHEN** a stored settings document has `shot.gates.dry`, `shot.gates.air` and `shot.gates.cartridge`, the newest session of the library has the fire mode `air`, `shot.gates.air.G4` is true (the former and the new default), `shot.gates.air.G5` is false `shot.gates.air.G6` is true (the former default) and `shot.gates.cartridge.G7` is false (`crates/oosst-core/src/settings/tests.rs`, `crates/oosst-station/src/app_settings.rs`)
- **THEN** the document loads with `shot.gates.aiming` true (the default), `shot.gates.relative_level` false (kept) `shot.gates.fingerprint` false (the new default) and `shot.gates.recoil` false (from the `cartridge` set, whatever the source set is; a stored `true` keeps the default), the per-fire-mode keys are gone, and the station logs each converted key with the old and the new value; without a session the `dry` set is the source

#### Scenario: Plain names in the advanced mode
- **WHEN** the browser is in the simple mode, then in the advanced mode, and opens Settings → Sound (`web/e2e/audio.spec.ts`)
- **THEN** the simple mode shows no gate switch, and the gates G1 to G5 still apply; the advanced mode shows seven switches with plain names, for example "Gun aims at the target" for G4, and no switch label is a code such as "G4"

#### Scenario: Dry clicks after live shots
- **WHEN** 5 live shots at −2 dBFS are accepted, and then a dry click at −16 dBFS comes with a similarity of 0.9 to the taught dry shot, and then the same sound with a similarity of 0.2
- **THEN** the click is accepted with the status `skipped` for G5, and the other sound is rejected with `relative_level`; after 3 accepted dry clicks, a dry click at −29 dBFS is rejected with `relative_level`

#### Scenario: Another microphone in a session
- **WHEN** a session has 3 accepted shots at −3 dBFS from one microphone, the same microphone reconnects and gives a sound at −16 dBFS, and then another microphone gives a sound 100 ms after the last accepted shot, three shots near −16 dBFS and a sound at −29 dBFS (`crates/oosst-station/src/shot_decision.rs`)
- **THEN** the first sound is rejected with `relative_level`, the second with `refractory`, the three shots are accepted (G5 `skipped` for the first), and the last sound is rejected with `relative_level`

### Requirement: FR-SHOT-006 Decision timing within NFR-LAT-004
The station SHALL decide a candidate when an aim sample with `t ≥ t_shot` arrives (with G7 on: `t ≥ t_shot + shot.confirm_window_ms`), or at the timeout `t_shot + max(interp_max, confirm_window if G7) + 50 ms`. When the camera already gave such a frame, the timeout SHALL be 500 ms later. The station SHALL send `shot.created` at the decision and `shot.updated` after the post-shot window.

Priority: M (Must) · Milestone: M4 · Ref: 09 §5.2 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** a candidate has `t_shot` 1 000 000 µs with `interp_max` 25 ms and a confirmation window of 60 ms
- **THEN** without G7 an aim sample at 1 004 000 µs decides at once and the timeout is 1 075 000 µs, and with G7 the decision needs an aim sample at 1 060 000 µs or the timeout at 1 110 000 µs

#### Scenario: Timeout without the bracketing frame
- **WHEN** the camera frames stop 10 ms before the shot at 30 fps
- **THEN** the decider does not decide at the first poll, and after 150 ms it accepts the shot with `timing` `timeout` and `pos_approx` true

#### Scenario: Bracketing frame present
- **WHEN** a camera frame after the shot is present
- **THEN** the decider decides at once with `timing` `aim_sample` and `pos_approx` false

#### Scenario: Created and updated
- **WHEN** the simulator session records a shot
- **THEN** `shot.created` has the shot time and `followthrough_complete` false, and `shot.updated` comes after the post-shot window with `followthrough_complete` true and `followthrough_mm`

#### Scenario: No camera session
- **WHEN** a candidate arrives and no camera session runs
- **THEN** the decision is immediate with reason `no_session`

#### Scenario: The decision waits for the frame after the shot time
- **WHEN** a sound comes at a frame time, the A/V offset is +14 ms, the camera gives 100 fps and the trace moves with at most 25 mm/s (AT-SHOT-11, `crates/oosst-station/src/shot_decision.rs`)
- **THEN** the frame 10 ms after the sound does not decide, the frame 20 ms after the sound decides with `timing` `aim_sample` and `pos_approx` false, and the position error is at most 0.05 mm

#### Scenario: Late sample of a slow pipeline
- **WHEN** 250 ms after the shot the camera gave frames after the shot, but the newest aim sample is 20 ms before the shot (`crates/oosst-station/src/shot_decision.rs`)
- **THEN** the decider waits, and the first aim sample after the shot decides with `timing` `aim_sample` and `pos_approx` false; without a sample the timeout is 500 ms later

### Requirement: FR-SHOT-007 Shot time = onset + A/V offset + per-fire-kind delay
The station SHALL compute the shot time as `t_shot = t_onset + av_offset_us + shot.delay_us[fire_kind]` with the core function `shot_time_us`, where the fire kind (`dry` or `live`) is the label of the candidate (FR-SHOT-015). The A/V offset SHALL be the same for all targets of the equipment profile and camera, in their calibration versions and in the app setting.

Priority: M (Must) · Milestone: M3 · Ref: 09 §6.1 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** a candidate labelled `dry` arrives with `av_offset_us` 14 000, `shot.delay_us.dry` 1000 and `shot.delay_us.live` 3000, and then a candidate labelled `live`
- **THEN** the shots that the decider sends to the session actor are 15 000 µs ± 1 µs and 17 000 µs ± 1 µs after their onsets

#### Scenario: Core shot time
- **WHEN** `shot_time_us` gets an onset of 1 000 000 µs, an offset of 12 050 µs and a delay of −500 µs
- **THEN** the result is 1 011 550 µs, and an overflow saturates at `i64::MAX`

#### Scenario: Offset of the calibration version
- **WHEN** the session target gets a calibration version with an A/V offset of 9 ms while the app setting is 14 ms
- **THEN** later shots are 9000 µs ± 1 µs after their onset, and `t_shot_us` of the event is `onset_us` + 9000

#### Scenario: Stored delays are converted
- **WHEN** a stored settings document has `shot.delay_us.dry` 1000, `shot.delay_us.air` 2000 and `shot.delay_us.cartridge` 5000, and the current equipment profile is `pistol_22` (`crates/oosst-core/src/settings/tests.rs`)
- **THEN** the document loads with `shot.delay_us.dry` 1000 and `shot.delay_us.live` 5000, and the station logs each converted key; without an equipment profile `live` takes the `air` value

#### Scenario: One offset for all targets
- **WHEN** an older station stored an offset of 12 ms for one target and 0 for another target, the station starts, the user writes 5 ms and then 0 in the settings, and then accepts a tap test of 9 ms (`crates/oosst-station/src/ws_calibration_tests.rs`)
- **THEN** both targets and the setting have 12 ms, then 5 ms, 0 and 9 ms, the other values of the versions stay, and a second start stores no version

### Requirement: FR-SHOT-008 Shot position by interpolation of raw detections at the shot time
The station SHALL interpolate the shot position at `t_shot` linearly between the bracketing valid raw detections (u, v) when they are at most `gap_break` apart, and SHALL then transform it. With a gap or one side only, it SHALL use the nearest valid sample within `interp_max` with `pos_approx`. With no valid sample within `interp_max`, the core result SHALL be `Unscored` (see also FR-SHOT-017).

Priority: M (Must) · Milestone: M4 · Ref: 09 §7 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** valid samples are at (0, 0) at 100 ms and (1, 2) at 110 ms, with `gap_break` 40 ms and `interp_max` 25 ms
- **THEN** a shot at 105 ms is at (0.5, 1.0) with weight 0.5, and a shot at 107.5 ms is at (0.75, 1.5) with weight 0.75 and the bracketing seqs 0 and 1

#### Scenario: Gap and no sample
- **WHEN** valid samples are at 100 ms and 200 ms
- **THEN** a shot at 120 ms is `Approx` at the sample of 100 ms (`pos_approx`), and a shot at 150 ms is `Unscored`

#### Scenario: Properties
- **WHEN** a shot time is equal to a sample time, or is between two samples within `gap_break` without the recoil correction (FR-SHOT-016)
- **THEN** the position is that sample with weight 0, or a point on the segment between the samples with a weight in [0, 1]

#### Scenario: Camera history
- **WHEN** the station finds the aim of a trigger 305 ms after the first of 41 frames at 10 ms intervals
- **THEN** it interpolates between the frames 30 and 31 with weight 0.5 and `pos_approx` false, isolated rejected frames do not change the result, and a target lost 145 ms before the trigger gives "not visible"

#### Scenario: No position
- **WHEN** G4 is off and the target is not visible at the shot time
- **THEN** the station rejects the candidate with `not_aiming`, because the session cannot store `unscored` shots yet (`21` Q-SHOT-6)

#### Scenario: Interpolation record is persisted
- **WHEN** the station stores a shot
- **THEN** the shot row stores the bracketing frame seqs, the interpolation weight, pos_approx and timing_approx

#### Scenario: Onset and A/V offset of the decision
- **WHEN** two shots use the A/V offsets 14 000 µs and 9 000 µs, and later the shot delay changes or the session state no longer has the sound event
- **THEN** each shot row has the offset of its own decision and its onset, and `t_shot_us` is the new shot time

### Requirement: FR-SHOT-009 Store audio snippets of candidates (configurable)
The station SHALL keep a 16-bit PCM snippet of [t_onset − 200 ms, t_onset + 400 ms] of each candidate as `audio.save_snippets` sets (`accepted+rejected` by default, `accepted` or `off`), SHALL store at most 300 rejected snippets per session, and SHALL count and show the snippets that it does not store.

Priority: S (Should) · Milestone: M4 · Ref: 09 §8 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** a candidate is detected at 48 kHz
- **THEN** its snippet has 9600 samples before and 19 200 samples after the onset as PCM16, the window is zero-padded near the stream start, and after 5 s the window is lost

#### Scenario: Policy and cap
- **WHEN** a camera session logs 301 rejected decisions with snippets under the default policy
- **THEN** each decision is a sound event, the session keeps 300 snippets, `snippets_stored` is 300 and `snippets_capped` is 1, and with `accepted` the station keeps no rejected snippet

#### Scenario: Snippet as WAV
- **WHEN** a client reads the snippet of a candidate with `GET /api/v1/audio/snippets/{id}`
- **THEN** the answer is a WAV file of the candidate at 48 000 Hz, and an unknown id gives 404

#### Scenario: Stored snippet
- **WHEN** a session with the snippet of a rejected decision is stored (`crates/oosst-station/src/history/tests.rs`)
- **THEN** the session has one attachment of the kind `audio_snippet` with the onset time and the sample rate, and the sound event has the id of the attachment

#### Scenario: Snippets that are not stored
- **WHEN** 17 snippets wait for a decision that does not come, or the session has more rejected snippets than the limit (`crates/oosst-station/src/session_actor/tests_storage.rs`, `web/src/coach/SoundLogPanel.test.tsx`)
- **THEN** `snippets_dropped` or `snippets_capped` counts each lost snippet, each client gets the new count, and the sound event log panel shows each count that is not 0

#### Scenario: Rejection counts of gates and engine
- **WHEN** the sound gates refuse 5 sounds with `preview` and the engine then refuses a manual camera shot with `preview`
- **THEN** the session has 6 sound events and the count 6 for `preview`

#### Scenario: Sound that belongs to no session
- **WHEN** 40 snippets come after the end of a camera session, or during a simulator session (`crates/oosst-station/src/session_actor/tests_storage.rs`)
- **THEN** `snippets_dropped` stays 0, the station does not write the session again, and `updated_utc` does not change

### Requirement: FR-SHOT-013 Live audio meter
The Settings view SHALL show a live audio meter with the level, the noise floor, the effective trigger level, a peak hold of 1.5 s with a reset button, and a dot for each recent decision coloured by decision with the reason in the tooltip. Under the meter it SHALL show a 5 s scrolling envelope plot.

Priority: M (Must) · Milestone: M6 · Ref: 09 §9 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the audio status has a noise floor of −48 dBFS, a trigger level of −28 dBFS, one accepted decision and one decision rejected with `relative_level`
- **THEN** the meter shows "Noise floor −48.0 dBFS" and "Trigger −28.0 dBFS" with their markers, and two dots: one accepted and one rejected with the reason in its title

#### Scenario: Peak hold and reset
- **WHEN** a transient at −6 dBFS is followed by quiet samples
- **THEN** the peak hold keeps −6 dBFS for 1.5 s and then shows the quiet level, and "Reset peak" clears the peak hold and the maximum (409 without a running capture)

#### Scenario: Live threshold
- **WHEN** the user changes the threshold while the capture runs
- **THEN** the station applies it without a restart of the capture, and refuses a value outside the schema range
- **AND** when the station cannot store the threshold, the user gets the error, and the capture uses the former threshold (`crates/oosst-station/src/ws_settings_race_tests.rs`)

#### Scenario: Scrolling envelope plot
- **WHEN** the Microphone page is open
- **THEN** the meter shows a 5 s scrolling envelope with the noise floor, the threshold, peak-hold and candidate markers

#### Scenario: The meter has 20 updates each second
- **WHEN** the Sound page is open and the input runs (`web/e2e/audio.spec.ts`)
- **THEN** the page reads the level every 50 ms, and the time of a read does not make the period longer

#### Scenario: Changes while the capture is stopped
- **WHEN** the capture is stopped and the user changes the microphone, the threshold, the refractory time and the A/V offset to −12.5 ms (`web/src/AudioSettings.test.tsx`)
- **THEN** the station stores each value at once, the next camera session opens the microphone with these values, and a refused value shows the value of the station again

#### Scenario: Late answer with old values
- **WHEN** the page reads the audio status, the user changes the threshold to −25 dBFS, and the answer with the old threshold −30 dBFS comes after the station stored the change (`web/src/AudioSettings.test.tsx`)
- **THEN** the page keeps −25 dBFS

### Requirement: FR-SHOT-005 Teach a live shot and a dry shot (fingerprints)
The user SHALL teach a live shot and a dry shot. A teach run SHALL keep the candidates that pass G2 and G3, also outside a session, and SHALL train the fingerprint of that fire kind in the current equipment profile from the last 5 to 10. When a fingerprint exists, each sound event SHALL get a similarity in (0, 1] to each taught fire kind.

Priority: S (Should) · Milestone: M7 · Ref: 09 §5.1 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Training from accepted shots
- **WHEN** the user selects "Teach live shot", fires 7 shots outside a session and selects "Save" (`crates/oosst-station/src/fingerprint_tests.rs`, `web/e2e/audio.spec.ts`)
- **THEN** the station stores a template of per-feature mean and standard deviation for the fire kind `live` from the 7 samples, the 7 shots create no session shot, and the teach run ends

#### Scenario: Fingerprint per equipment profile
- **WHEN** the user trains a fingerprint with equipment profile A, then selects profile B
- **THEN** profile B has no fingerprint for that fire kind, and the label and G6 use the fingerprints of the current profile only

#### Scenario: Similarity on every event
- **WHEN** a fingerprint exists and a sound event is decided
- **THEN** the event has a similarity in (0, 1] for each taught fire kind, and the event log shows them

#### Scenario: Too few samples
- **WHEN** a teach run has 4 samples and the user selects "Save", or a second client starts a teach run while one is active
- **THEN** the station answers 409 with the reason, stores no fingerprint, and the UI shows "4 of 5 shots"

#### Scenario: The library refuses a fingerprint
- **WHEN** the library cannot store a new or a deleted fingerprint (`crates/oosst-station/src/fingerprint_tests.rs`)
- **THEN** the station answers with an error and continues to use the former fingerprint

#### Scenario: Stored fingerprints are converted
- **WHEN** an `air_pistol` equipment profile has stored fingerprints for `dry`, `air` and `cartridge` (`crates/oosst-station/src/history/tests.rs`)
- **THEN** after the migration the profile has `dry` from `dry` and `live` from `air`, the `cartridge` template is kept under `retired` and is not used, and the station logs each moved and each retired template

#### Scenario: A coach cannot teach
- **WHEN** a client with the role `coach` opens Settings → Sound (`web/e2e/role.spec.ts`, `web/src/ShotTeaching.test.tsx`)
- **THEN** the page shows the state of each fingerprint and the text "Only an owner device can teach a shot.", and it has no button to teach, save, cancel or forget

### Requirement: FR-SHOT-010 Sound event log with decisions, reasons and a waveform
The station SHALL log each decided sound candidate of a session with its decision, its reason code (docs/09 §5.3), its level, its fire kind, its similarities and its envelope from 250 ms before to 250 ms after the onset.

Priority: M (Must) · Milestone: M7 · Ref: 09 §5.3 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Decision with reason and features
- **WHEN** the station decides a sound candidate during a session
- **THEN** the `sound` message has the decision, the reason code of docs/09 §5.3, the level, the fire kind, the similarity of each taught fire kind and the envelope of 250 ms before to 250 ms after the onset

#### Scenario: Envelope after a slow disk
- **WHEN** the input loop of the station stops for up to 4 s after a sound, for example because the disk is slow, and then gets all envelope records at once (`crates/oosst-station/src/shot_decision.rs`)
- **THEN** the envelope of the sound has all its values

#### Scenario: E2E-14 neighbour shots and handling noise
- **WHEN** a simulator session with the default gates has own shots, a quieter neighbour shot and handling noise
- **THEN** only the own shots become shots, and the log shows each neighbour shot and each handling noise as rejected with its reason code of docs/09 §5.3, for example `relative_level` or `not_aiming`

### Requirement: FR-SHOT-011 Promote a rejected event to a shot
A client SHALL promote a rejected sound event to a shot, and SHALL reject an accepted shot. Each action SHALL write an audit entry. A restore SHALL never make a second shot.

Priority: M (Must) · Milestone: M7 · Ref: 09 §5.3 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Promote
- **WHEN** a client runs `shot.promote` with the id of a rejected sound event
- **THEN** the engine creates a shot at the event time and aim, the shot has source `promoted`, and the audit log has a `promote` entry

#### Scenario: Reject an accepted shot
- **WHEN** a client rejects the shot of an accepted sound event
- **THEN** the shot is soft-deleted with an audit entry, and the sound event gets decision `rejected` with reason `manual_reject`

#### Scenario: Restore a rejected shot
- **WHEN** a client restores the shot of a `manual_reject` event, or promotes that event
- **THEN** the shot is valid again, no second shot exists, and the sound event gets decision `accepted` without a reason

#### Scenario: Promote after the end of the session
- **WHEN** a client promotes a rejected sound event of the ended session in Live, and the event time is before the end
- **THEN** the engine creates the shot at the event time, on the target of the phase at that time

### Requirement: FR-SHOT-012 What-if re-evaluation of recent events with modified thresholds
The what-if panel SHALL re-evaluate the detected candidates of the recent sound events with changed thresholds through the core gate function, and SHALL show the old and the new decisions. The settings SHALL change only when the user presses Apply.

Priority: S (Should) · Milestone: M7 · Ref: 09 §5.3 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: What-if with a changed relative margin
- **WHEN** the user sets `audio.rel_margin_db` to a new value in the what-if panel
- **THEN** the panel shows the old and the new decision of each recent event of the session, from the core gate function, and the settings do not change

#### Scenario: Apply the tested values
- **WHEN** the user presses Apply after a what-if
- **THEN** the station stores the tested values through the settings API, and later decisions use them

#### Scenario: Limit of the re-evaluation
- **WHEN** a lower trigger level would detect a sound that was never a candidate
- **THEN** the what-if does not show it, and the panel states that only detected candidates are re-evaluated

#### Scenario: Result of a former session
- **WHEN** a new session starts before the what-if of the former session answers (`web/src/lateAnswers.test.tsx`)
- **THEN** the panel does not show the events of the former session

#### Scenario: Settings change in another place
- **WHEN** the what-if panel is open, and another browser changes a gate value
- **THEN** the panel shows the new value, and a value that the user typed stays

#### Scenario: Refused value
- **WHEN** the station refuses the values of Apply
- **THEN** the panel shows the problem as a sentence, and the typed values stay

### Requirement: FR-SHOT-015 Live or dry label of each shot
The core SHALL label each candidate `live` or `dry` (the fire kind) from its features and the fingerprints of the current equipment profile, with a deterministic rule. Without a fingerprint, the label SHALL be `shot.untaught_fire_kind` (default `live`). A live shot SHALL get the fire mode of the equipment profile, `air` or `cartridge`, or `air` without a profile.

Priority: S (Should) · Milestone: M9 · Ref: 09 §5.1b

#### Scenario: No fingerprint
- **WHEN** no fingerprint exists and a candidate is decided, first with the default settings and a `pistol_22` profile, then with the default settings and no equipment profile, then with `shot.untaught_fire_kind` `dry` (`crates/oosst-core/src/audio/classify_tests.rs`)
- **THEN** the first label is `live` with the fire mode `cartridge`, the second label is `live` with the fire mode `air`, and the third label is `dry` with the fire mode `dry`

#### Scenario: One fingerprint
- **WHEN** only the `live` fingerprint exists, `audio.fingerprint_min` is 0.6, and the similarities of two candidates are 0.8 and 0.4
- **THEN** the first label is `live` and the second label is `dry`

#### Scenario: Two fingerprints
- **WHEN** both fingerprints exist and a candidate has the similarities live 0.7 and dry 0.5, and another candidate has equal similarities
- **THEN** the first label is `live`, and the tie gives `dry`

#### Scenario: Deterministic label
- **WHEN** 1000 seeded random feature sets and fingerprints (`ChaCha8Rng`) go through the core label function twice, and through the what-if replay (`audio::what_if`)
- **THEN** each run gives the same labels, and the what-if replay gives the label of the live decision for the same fingerprints

#### Scenario: Fire mode of the equipment profile
- **WHEN** the core maps each gun type to the fire mode of a live shot
- **THEN** `air_pistol` and `air_rifle` give `air`, `pistol_22`, `rifle_22` and `pistol_cf` give `cartridge`, and `other` gives `air`

#### Scenario: Session fire mode
- **WHEN** a session has only dry shots, a session on a `rifle_22` profile has only live shots, a session has both, and a session has no accepted shot
- **THEN** the session fire modes are `dry`, `cartridge`, `mixed` and none

#### Scenario: G6 with fingerprints
- **WHEN** `shot.gates.fingerprint` is on, both fingerprints exist, a candidate has the best similarity 0.4 with `audio.fingerprint_min` 0.6, and no fingerprint exists for another candidate
- **THEN** the first candidate is rejected with `fingerprint`, and G6 is `skipped` for the second

#### Scenario: Labels in History and older sessions
- **WHEN** a session has 30 dry and 10 live shots, and an older session with the fire mode `air` has 20 shots without a stored label (`crates/oosst-station/src/history/tests.rs`)
- **THEN** the progress entries have `dry_shots` 30 and 0, the training volume counts 30 dry and 30 live shots, and the older session opens with each shot labelled `air`

### Requirement: FR-SHOT-014 Live-fire A/V drift monitor with a re-calibration suggestion
For each live audio shot, the station SHALL measure the time from the shot sound on the camera clock (t_onset + av_offset_us) to the start of the recoil. When the median of the last 10 shots with one A/V offset is outside −5 ms to 15 ms, the session SHALL get one warning `av_drift` that asks for a new tap test. The monitor SHALL NOT change the offset or a score.

Priority: C (Could) · Milestone: M10 · Ref: 09 §6.4 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Wrong offset
- **WHEN** the recoil of live shots starts 22 ms after the shot sound
- **THEN** the session has no warning after 9 shots, and one warning `av_drift` with a median of 22 ms ± 1.5 ms after 13 shots

#### Scenario: Correct offset
- **WHEN** the recoil of 12 live shots starts 5 ms after the shot sound
- **THEN** the session has no warning

#### Scenario: Simulated recoil
- **WHEN** the offset is wrong by 0, 20 or −15 ms and the simulator gives shots with recoil at 100 fps
- **THEN** the median is the error, at most 5 ms later, and only the errors 20 and −15 ms give a suggestion

#### Scenario: Shots without recoil do not count
- **WHEN** a shot is dry, or a shot with the label `live` has only the motion of a dry shot, or the frame period is more than 20 ms
- **THEN** the shot does not count

#### Scenario: New offset
- **WHEN** a tap test gives a new A/V offset after a suggestion
- **THEN** the monitor needs 10 new shots, and it can suggest again

### Requirement: FR-SHOT-017 Missing camera frames do not reject a shot
A gap without camera frames of at most `trace.trace_gap_ms` SHALL NOT start the tracking time of G4 again, and its time SHALL NOT count as tracking. A gap longer than `trace.gap_break_ms` with frames that show no target SHALL start it again. A shot for which FR-SHOT-008 gives `Unscored` SHALL have the last valid sample before it with `pos_approx`, when this sample is at most 250 ms old and no frame came between them.

Priority: M (Must) · Milestone: M9 · Ref: 09 §5

#### Scenario: Missing frames before the shot
- **WHEN** the aim is on the target for 600 ms, the camera then gives no frame for 400 ms (longer than `trace.gap_break_ms`), and a sound comes after 200 ms more with the aim on the target (`crates/oosst-station/src/shot_decision.rs`)
- **THEN** the station accepts the shot

#### Scenario: Frames without the target
- **WHEN** the same 400 ms have frames, and the frames show no target
- **THEN** the station rejects the sound with `not_aiming`

#### Scenario: Limits
- **WHEN** a gap without frames is longer than `trace.trace_gap_ms`, or the time with a visible target before and after the gap is less than `shot.min_tracking_before_ms` (`crates/oosst-core/src/audio/context.rs`)
- **THEN** G4 fails

#### Scenario: No frame at the shot
- **WHEN** the frames stop 200 ms before a sound and come again 120 ms after it, with the target at another place because of the recoil
- **THEN** the station accepts the shot with the position of the last frame before it and `pos_approx` true, and the shot table and the last-shot card show the mark "Approx." (`web/src/shotNumbering.test.ts`)

#### Scenario: No position at the shot
- **WHEN** the last frame is 300 ms before the sound, or the frames in the gap show no target
- **THEN** the station rejects the sound with `not_aiming`

#### Scenario: A later calibration
- **WHEN** the scale of a stored session changes from 2 to 4 px/mm, and its last shot has no frame near its time (`crates/oosst-station/src/history/recalibration.rs`)
- **THEN** the shot has the position of the same frame with the new scale

### Requirement: FR-SHOT-016 Optional recoil correction of the shot position
With `trace.recoil_correction` on (default off), a live shot SHALL take its position from the path of the samples before the shot when the next valid sample is more than 6 × the usual distance of the last 400 ms from this path, and more than 1 nominal mm. A dry shot, or fewer than 8 usual distances, SHALL use FR-SHOT-008 without change.

Priority: S (Should) · Milestone: M4 · Ref: 09 §7

#### Scenario: The correction is off
- **WHEN** the setting has its default value, a shot is 5 ms after the last frame, and the next frame is 60 mm higher
- **THEN** the position is the linear interpolation between the two frames with the weight 0.5

#### Scenario: Muzzle flip in the next frame
- **WHEN** the setting is on, the aim moves 0.1 mm for each frame of 10 ms, a shot is 5 ms after the last frame, and the next frame is 60 mm higher
- **THEN** the position is on the path of the frames before the shot, and the record has these frames with the weight 1.25

#### Scenario: Dry shot
- **WHEN** the setting is on and the station labels the shot dry
- **THEN** the position is the linear interpolation, also with a sudden movement in the next frame

#### Scenario: Normal motion
- **WHEN** the setting is on and the next frame is less than 1 mm from the path
- **THEN** the position is the linear interpolation between the two frames with the weight 0.5

#### Scenario: Restless hold
- **WHEN** the setting is on, the aim moves some millimetres between the frames of the hold, and the next frame is 8 mm from the path
- **THEN** the position is the linear interpolation

#### Scenario: Simulated recoil
- **WHEN** the simulator gives 200 shots with a muzzle flip at 60, 100 and 200 fps
- **THEN** the median position error with the correction is at most 0.3, 0.15 and 0.1 mm, and the same shots without the flip keep the interpolated position

#### Scenario: Change of the shot delay
- **WHEN** the user changes the shot delay of a stored session with the setting on, and the first frame after the new time of a live shot shows the recoil
- **THEN** the new position is on the path of the frames before the new shot time

#### Scenario: Series through the devices
- **WHEN** the setting is on and five live shots 0.7 s apart have a flip of 40 mm each
- **THEN** the session has five shots, each within 0.5 ms and 1 mm of the ground truth, and the median position error is at most 0.2 mm
