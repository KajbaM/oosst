## MODIFIED Requirements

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
