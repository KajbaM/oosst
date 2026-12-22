## MODIFIED Requirements

### Requirement: FR-SHOT-006 Decision timing within NFR-LAT-004
The station SHALL decide a candidate when an aim sample with `t ≥ t_shot` arrives (with G7 on: `t ≥ t_shot + shot.confirm_window_ms`), or at the timeout `t_shot + max(interp_max, confirm_window if G7) + 50 ms`. It SHALL send `shot.created` at the decision and `shot.updated` after the post-shot window.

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

### Requirement: FR-SHOT-009 Store audio snippets of candidates (configurable)
The station SHALL keep a 16-bit PCM snippet of [t_onset − 200 ms, t_onset + 400 ms] of each candidate as `audio.save_snippets` sets (`accepted+rejected` by default, `accepted` or `off`), SHALL store at most 300 rejected snippets per session, and SHALL count the snippets that the cap drops.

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

#### Scenario: Scrolling envelope plot
- **WHEN** the Microphone page is open
- **THEN** the meter shows a 5 s scrolling envelope with the noise floor, the threshold, peak-hold and candidate markers

#### Scenario: The meter has 20 updates each second
- **WHEN** the Sound page is open and the input runs (`web/e2e/audio.spec.ts`)
- **THEN** the page reads the level every 50 ms, and the time of a read does not make the period longer
