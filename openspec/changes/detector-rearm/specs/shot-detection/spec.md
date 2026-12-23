## MODIFIED Requirements

### Requirement: FR-SHOT-001 Onset detection
The station SHALL detect sound candidates with the core onset detector: a 2nd-order Butterworth high-pass at `audio.hp_hz`, a peak envelope with τ = 5 ms, a noise floor that is the 20th percentile of 10 ms frames over 2 s, and a trigger at `max(audio.abs_threshold_db, nf_db + audio.snr_margin_db)`. Gaps in the sample index SHALL be filled or restart the detector, and SHALL be counted. A constant noise SHALL NOT keep the detector off.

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
