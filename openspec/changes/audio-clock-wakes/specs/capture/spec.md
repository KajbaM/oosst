## MODIFIED Requirements

### Requirement: FR-CAP-010 Capture audio with per-period host timestamps
The station SHALL stamp each audio period with the host time and SHALL map sample indices to the session clock with a robust fit t(n) = a + b·n over the last 10 s, without pairs more than 2 ms from the line. It SHALL use the nominal rate until the fit spans 0.5 s, restart the fit after a host clock jump, and expose the RMS residual and the drift.

Priority: M (Must) · Milestone: M6 · Ref: 09 §2.1 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** 2400 periods of 256 samples at 44 100 Hz and 48 000 Hz have a 50 ppm crystal error, ±1 ms jitter and a 30 ms stall every 100 periods (`crates/oosst-core/src/audio/clock.rs`)
- **THEN** the residual is below 650 µs, at least 10 pairs are outliers, the drift is 50 ± 20 ppm, and the mapped time of the last period is within 100 µs of the true time

#### Scenario: Nominal rate before 0.5 s
- **WHEN** the clock at 48 000 Hz has one pair (0, 5000 µs) (`crates/oosst-core/src/audio/clock.rs`)
- **THEN** sample 48 maps to 6000 µs, no drift and no residual are reported, a non-increasing index is ignored, and the rate 0 is refused

#### Scenario: Host clock jump
- **WHEN** the host clock jumps by 5 s after 500 periods of 10 ms (`crates/oosst-core/src/audio/clock.rs`)
- **THEN** the fit restarts once and follows the new clock, after 2000 more periods the window holds at most 1001 pairs without outliers, and a reset clears the mapping

#### Scenario: Station maps onsets with the clock model
- **WHEN** the audio worker gets periods stamped 2 ms late with ±0.3 ms jitter (`crates/oosst-station/src/audio_tests.rs`)
- **THEN** sample 48 000 maps to 1 002 000 µs within 50 µs, and the published residual is below 400 µs

#### Scenario: Stereo input to one channel
- **WHEN** a stereo input has a louder right channel, and `audio.channel_mode` is `max` or `mix` (`crates/oosst-core/src/audio/channels.rs`, `RELEASING.md`)
- **THEN** `max` uses the right channel after the first 0.1 s block and follows the higher RMS of the last 2 s; `mix` uses the mean; a mono input passes unchanged; the audio status shows the input channels, the mode and the selected channel

#### Scenario: Residual limit
- **WHEN** the host times of the audio periods have a uniform jitter of ±0.4 ms, ±0.8 ms and ±1 ms (`crates/oosst-core/src/audio/clock.rs`)
- **THEN** the residual is the RMS value of the jitter within 5 % (231, 462 and 577 µs), so the first two are within the 0.5 ms limit of docs/09 §2.1 and the third is not

#### Scenario: Periods that come together
- **WHEN** the system gives 1, 2, 3 or 4 periods of 5 ms in each wake, with a jitter of ±0.3 ms and a crystal error of 40 ppm (`crates/oosst-core/src/audio/clock.rs`)
- **THEN** the mapped time is within 200 µs of the true time, the drift is 40 ± 20 ppm and the fit does not restart

#### Scenario: One long stall
- **WHEN** 12 periods of 5 ms come together after a stall of 60 ms (`crates/oosst-core/src/audio/clock.rs`)
- **THEN** 11 pairs are outliers and the fit does not restart
