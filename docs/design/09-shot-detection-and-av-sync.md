# 09 — Shot Detection and Audio/Video Synchronisation

This document specifies how the system decides that a shot was fired and determines its **exact time**. It also covers how that time is aligned with the camera's aim samples to find the **shot position**.

User context:
- In v1, the shot trigger is **audio only**. The microphone is normally the webcam's built-in microphone, which is mounted on the gun.
- Detection worked well in earlier prototypes. However, **handling noise while off target** (reloading, cocking, putting the gun down) and **shots from neighbouring lanes** must be filtered, and the filtering must be configurable.
- Fire modes are dry fire (click), live air gun (click/pop) and live .22 rimfire (bang plus recoil).

---

## 1. Pipeline overview

```
mic ─▶ capture adapter ─▶ ring buffer (5 s) ─▶ high-pass ─▶ envelope ─▶ trigger ─▶ onset refine
                                      │                                             │
                                      └──────────── snippet extraction ◀────────────┤
                                                                                    ▼
                         features ─▶ classifier (rules + fingerprint) ─▶ context gates ─▶ decision
                                                                                    │
                       aim samples ring buffer ─▶ interpolation at t_shot ◀─────────┘
```

## 2. Audio capture contract

| Item | Requirement |
|---|---|
| Device | Any input device. Selectable by stable id, with the human-readable name shown. Default: the input that belongs to the selected camera (same USB device) if it can be identified, otherwise the system default. |
| Sample rate | The station asks for 48 000 Hz. The audio library converts the rate of a device that has another one. All parameters are given in ms and converted to samples. |
| Channels | Mono processing. For stereo input use the channel with the higher RMS of the sample changes over the last 2 s, or average them (`audio.channel_mode` = `max`\|`mix`, default `max`). |
| Period/buffer | ≤ 5.4 ms per period. The station asks for 3 periods of 256 frames (5.3 ms each). Total input latency ≤ 20 ms (NFR-LAT-003). |
| Processing | System audio effects (AGC, noise suppression, echo cancellation) must be **off** where the OS or API allows it. |
| Timestamps | Each period carries the host-clock time of its first sample. The audio library (miniaudio, ADR-009) gives no capture time of the driver, so this time is the arrival of the callback minus the length of the period. The clock model (§2.1) removes the jitter. |

*Implementation (2026-11-27, FR-CAP-010):* the station opens the native input with 2 channels; miniaudio copies a mono input to both. The audio callback runs `oosst_core::audio::channels::ChannelSelector`. `max` sums the squared changes between the samples of each channel in blocks of 0.1 s and takes the channel with the larger sum over the last 20 blocks (2 s). *2026-12-31 (`channel-without-hum`):* before, it summed the squares of the samples, so an input without a microphone, with a constant offset or mains hum, could win against the microphone. The choice changes only at a block end, and a tie keeps the lower channel. `mix` takes the mean of the channels. The mode is read from the settings for each callback, so a change applies at once. The audio status has `input_channels`, `channel_mode` and `selected_channel`; Settings → Sound shows the choice of a stereo input. The simulated microphone is mono.

*Implementation (2026-12-23, FR-CAP-009, `microphone-with-session`):* a camera session opens the selected input when no capture runs. The input loop only sets the wish (`AudioService::want_for_session`), and the supervisor of the microphone opens the input within 250 ms and tries again each second (FR-CAP-008). A capture that the user stopped stays stopped.

*Implementation (2026-12-16, FR-CAP-009):* the station resolves `auto` when it opens the input. The microphone presence check (each 1 s) also applies `oosst_core::devices::identity::auto_reopens`. When `auto` runs on the system default (`NoCameraMicrophone`) and the camera microphone is listed again, the station opens the camera microphone. This is the case after a replug of the camera, or when the user selects the camera after the capture started.

*Added 2026-12-24 (FR-CAP-009, `idle-cost`):* a list of the inputs needs a new audio context. So on Linux the presence check lists them only after a change of the sound cards (`/proc/asound/cards`), of the selection or of the camera, then each second for 5 s, because a sound server shows a new card later. Without a change, it lists them each 5 s: a sound server can add an input without a card, for example a Bluetooth microphone.

*Added 2026-12-24 (FR-CAP-009, `real-device-lists`):* the input list does not have the ALSA device `null`. A Linux system without a sound server lists it, also when no microphone is connected, and it gives only zero samples.

*Added 2026-12-30 (FR-CAP-014, `microphone-name`):* the station opens the system default input without a name, and the sound server selects the microphone. PulseAudio and PipeWire can move this stream at any time, for example when a headset becomes the default. The audio library does not report the move. So the capture worker reads the input of its stream from the PulseAudio client library each second (`pa_stream_get_device_name`), and the presence check finds its name in the input list. On Windows, the audio library follows the default input, so the station takes the default input of the list. ALSA without a sound server gives no name. When the microphone changes, G5 (§5) starts again, as for another selected input. A banner of the running session then names the former and the present microphone. The former one is the microphone at the start of the capture, also after a loss, so the banner ends when the system uses it again. A selected input has the flag `PA_STREAM_DONT_MOVE`: PipeWire 1.6.8 refuses the move, and the capture ends when the input goes away.

*Added 2026-12-30 (FR-CAP-015, `speaker-monitor`):* a monitor source records the sound of an output. PulseAudio and PipeWire use it as the default input when the computer has no microphone, and PipeWire also after the removal of the default microphone. The station would then hear its own beeps. So `auto` and `default` are missing when each input is a monitor, and a capture whose stream has a monitor ends as a loss.

*Added 2026-12-25 (FR-CAP-009):* the microphone list of the Settings page has an entry "<name> · not connected" for a selected input that is not connected. So the page never shows another input as the selected one.

*Implementation (2026-12-23, FR-CAP-009):* the same check follows a change of the selection. When `audio.device_id` changes while a capture runs or is lost, for example because another equipment profile became current, the station closes the former input and opens the selected input. When `auto` runs on the microphone of a camera and the user selects another camera, the station resolves `auto` again: it opens the microphone of the new camera, or the system default when the new camera has no microphone.

### 2.1 Audio clock model
The adapter maintains a linear mapping from sample index n to the session clock:

`t(n) = a + b·n`

It is fitted by robust least squares over a sliding window of the last 10 s of (period start index, host timestamp) pairs. Outliers more than 2 ms from the line are excluded. This removes scheduling jitter and tracks drift between the sound-card crystal and the host clock. **Model fit residual** (RMS) is exposed as a diagnostic and should be ≤ 0.5 ms.

*Periods that come together (2026-12-23):* the stamp of a period is its arrival minus its length, so a stamp can be late but not early. Some audio systems give k periods in one wake. Then only the last period of the wake has the correct stamp, and the others are late by one, two or more periods. Two rules keep the line on the correct stamps:
- The first line of the fit goes through the earliest group of stamps. A group is all pairs in a range of 4 ms about the nominal rate, with at least half of the pairs of the largest group. The median of all pairs was used before. With k = 2 it was between two groups, so all pairs were outliers: in a simulation the fit restarted every 8 periods, and the drift was never available.
- A jump of the host clock needs 8 or more consecutive outliers that span 0.1 s or more. The late periods after one long stall do not restart the fit.

*A sound near lost sound (2027-01-02, `shot-after-lost-sound`):* when sound is lost before the station gets it, the sample index goes on, and all later stamps are late by the lost time. The model needs about 0.1 s to know it. Before this change, a shot in this time got the line before the hole: after a loss of 167 ms its time, and so its position, was 167 ms too early. Now two rules apply:
- While the newest stamps are not on the line, the worker keeps a complete candidate. It gives the candidate to the decision at the first stamp on the line, or after the restart of the fit. A normal late period costs only one or a few periods.
- The model keeps the line before the last jump. A sound before the hole uses this line, and a sound after the hole uses the new line.

## 3. Onset detection

1. **High-pass filter:** 2nd-order Butterworth at `audio.hp_hz` (default 1000 Hz; 0 disables it). This suppresses low-frequency handling thumps and wind.
2. **Envelope:** e[n] = max(|y[n]|, e[n−1]·exp(−1/(τ·fs))) with τ = 5 ms. This is a peak follower with instantaneous attack.
3. **Noise floor:** the 20th percentile of 10 ms envelope frames over the last 2 s, excluding frames within 300 ms after any candidate. It is expressed in dBFS (`nf_db`).
   - The value of a frame is the mean of e[n] in the frame. The percentile uses the nearest rank.
   - The frame that contains a trigger, and each frame that starts ≤ 300 ms after the trigger, is excluded.
   - No trigger occurs before the first frame is complete (10 ms warm-up after a start or a restart).
4. **Trigger:** a candidate starts when `20·log10(e[n]) ≥ max(audio.abs_threshold_db, nf_db + audio.snr_margin_db)`.
   - Defaults: `abs_threshold_db` = −30 dBFS, `snr_margin_db` = 20 dB.
   - The UI shows the threshold as a line on the level meter, and also as the familiar 0–1 linear "threshold" (0.03 ≈ −30 dBFS).
   - After a candidate is complete (n0 + 60 ms), the trigger arms again when e[n] is below max(L_c − 6 dB, L_now − min(6 dB, `snr_margin_db` / 2)). L_c is the trigger level of that candidate, and L_now is the trigger level of now. Thus a noise that starts and stays (a fan) does not keep the trigger off: the noise floor, and with it L_now, follows the noise in about 2 s *(2026-12-23)*. A wait of more than 500 ms counts in `late_rearms`. Each later trigger makes a new candidate, which G3 can reject.
5. **Onset refinement:**
   - Take the peak P of |y| at sample n_peak, within 10 ms after the trigger sample n_trig.
   - The onset n0 is the **first sample in [n_trig − 5 ms, n_peak]** where |y| ≥ `audio.onset_fraction` × P (default 0.3).
   - The window starts before the trigger because, for weak shots near the threshold, 0.3·P can be below the trigger level. Resolution is one sample (≈ 21 µs).
6. **Onset time:** t_onset = t(n0) from the clock model (§2.1).
7. **High-pass change:** a change of `audio.hp_hz` starts the filters and the noise floor again, with the warm-up of a start. An open candidate is aborted.
8. **Gaps:** dropped samples (a gap in the sample index) of ≤ 1 s are filled with silence, so the filters stay continuous. A longer gap restarts the detector and abandons a candidate that is not complete. Both are counted (A10).

## 4. Candidate features

Computed over the window [n0 − 5 ms, n0 + 60 ms]:

| Feature | Definition |
|---|---|
| `peak_db` | 20·log10(max \|y\|) |
| `rise_ms` | Time from 10 % to 90 % of peak on the envelope. In noise the start is a = clamp(2·nf / peak, 0.1, 0.5) of the peak, and the time is multiplied by 0.8 / (0.9 − a) *(2026-12-23)* |
| `decay_ms` | Time from the peak until the envelope falls 20 dB below the peak (capped at 60 ms) |
| `crest` | peak / RMS over the window |
| `bands_db[5]` | Energy in octave-ish bands 0.5–1, 1–2, 2–4, 4–8 and 8–16 kHz (bands above Nyquist are omitted), relative to the total in dB |
| `centroid_hz` | Spectral centroid |
| `zcr` | Zero-crossing rate per ms |
| `snr_db` | peak_db − nf_db |

Implementation details: the spectrum is the power spectrum of the Hann-windowed window, zero-padded to the next power of two. `centroid_hz` uses power weights. A band is omitted when its upper edge is above Nyquist. When the envelope does not fall 20 dB below the peak inside the window, `decay_ms` is the time from the peak to the window end.

## 5. Classification and gating

A candidate becomes an **accepted shot** only if it passes every **enabled** stage, in order. Each stage has one switch `shot.gates.<name>` with the default below. The first failing enabled stage is recorded as the **rejection reason**.

*Changed 2026-12-17 (change `simple-shot-trigger`, FR-SHOT-004).* Before this change, each fire mode (`dry`, `air`, `cartridge`) had its own set of seven switches, and the session had one fire mode. Now one gate set applies to all candidates, and the station labels each candidate live or dry (§5.1b). The switches are advanced settings (FR-UI-008). The UI shows them with the plain names of the table, and the code G1 to G7 is not a switch label. The simple mode hides all switches; G4 and G5 still apply there. The decision, the `sound` message and the `sound_event` row keep the map `gates` with the codes G1 to G7, and the reason codes of §5.3 do not change.

| # | Key | Plain name (UI) | Rule | Default |
|---|---|---|---|---|
| G1 | `shot.gates.session` | Only during a running session | A session is running, not paused, not in **preview mode** (FR-PAR-008; reason `preview`), and not in a "no shooting" timer phase (for example a match preparation phase, if configured) | on |
| G2 | `shot.gates.level` | Sound is loud and sharp | Passes §3 step 4 (`peak_db` ≥ the trigger level at the trigger). Also `rise_ms` ≤ `audio.max_rise_ms` (default 3 ms; impulsive sounds only) | on |
| G3 | `shot.gates.refractory` | Wait the refractory time after a shot | t_onset − t_last_accepted ≥ `audio.refractory_ms` (default 500 ms). Repeated echoes of one shot are merged. In a rapid-fire window (`08` §7), the time is at most 500 ms, also with a longer setting (FR-TRK-006, *2026-12-28*): the 0.8 s of `live_cartridge` is longer than the time between two shots of a 4 s series. | on |
| G4 | `shot.gates.aiming` | Gun aims at the target | The aiming state was TRACKING with valid samples for ≥ `shot.min_tracking_before_ms` (default 300 ms) before t_shot, and the target is still visible at t_shot (± `interp_max_ms`). **This rejects handling noise** (reloading while the gun points away from the target). | on |
| G5 | `shot.gates.relative_level` | Not much quieter than my shots | After ≥ 3 accepted shots in the session: `peak_db` ≥ median(peak_db of the last 5 accepted shots) − `audio.rel_margin_db` (default 12 dB). **This rejects quieter neighbour shots.** *(2026-12-23)* The accepted shots are those with the same fire kind (§5.1b) when 3 of them exist. Else G5 is `skipped` for a candidate with a similarity ≥ `audio.fingerprint_min` to a taught shot, and compares each other candidate with the accepted shots of both fire kinds. *(2026-12-25, `microphone-change-levels`)* A sound from another input than the accepted shots before it starts the comparison again, because each microphone has its own level. The what-if replay (§5.3) does not know the input, so it does not start again. *(2026-12-31, `own-shot-levels`)* The user corrects the list: a shot that the user deletes leaves it, a restored shot comes back, and a rejected sound that the user promotes joins it at its time. An excluded shot stays: it is an own shot. | on |
| G6 | `shot.gates.fingerprint` | Sounds like a taught shot | When at least one fingerprint of the current equipment profile exists: the best similarity to a taught fire kind ≥ `audio.fingerprint_min` (default 0.6) (§5.1). Without a fingerprint G6 is `skipped`. **This rejects sounds that are not your shot.** With one fingerprint only, G6 rejects the shots of the other fire kind, so the Sound page tells the user to teach both fire kinds first. | off |
| G7 | `shot.gates.recoil` | Target moves after the shot (recoil) | Only for a `live` candidate with the fire mode `cartridge` (§5.1b); a `dry` or an `air` candidate gets G7 `skipped`. Within [t_shot, t_shot + `shot.confirm_window_ms` (default 60 ms)] **either** (a) the maximum **raw** detection speed exceeds `shot.confirm_speed_mm_s` (default 300 mm/s), **or** (b) ≥ 2 consecutive frames are rejected or lost after ≥ 100 ms of continuous tracking. Raw means pre-gate: the jump gate of `08` §6.1 rejects samples moving faster than 2000 mm/s, and recoil can reach 10–30 m/s. Both are recoil signatures (the target jumps or leaves the frame). **This strongly rejects neighbour shots in live fire.** | on |

*Decided 2026-12-30 (project owner, FR-SHOT-017, `shot-after-missing-frames`).* G4 looks at the cause of a gap longer than `gap_break_ms`. Frames without the target show that the gun left it, so the tracking time starts again. Missing frames show nothing, for example when the computer is busy. A gap without frames of at most `trace.trace_gap_ms` thus does not start the time again, but its time does not count as tracking.

*Added 2027-01-01 (FR-SHOT-017, `shot-in-missing-frames`).* The same rule applies when the camera gives no frame at the shot itself. Before, G4 passed, but the shot had no position within `interp_max_ms`, so the station rejected it with "Target not visible at trigger". Now the shot counts with the last position before it (§7 step 4). With G7 on, a cartridge shot still needs the recoil in the frames after the shot.

*Decided 2026-12-16 (project owner, `21` Q-SHOT-8).* G4 and G5 stay on by default, so the default rejects handling noise and quieter neighbour shots. G6 is off by default, because the fingerprints now give the live or dry label (§5.1b). G7 keeps the former behaviour: it checks only cartridge shots.

### 5.1 Shot fingerprints and teach runs (FR-SHOT-005)
- **Teach run:** the user selects "Teach live shot" or "Teach dry shot" on the Sound page (`POST /api/v1/audio/fingerprint/teach {fire_kind}`, `17` §4). The capture must run, and only one teach run can be active (else 409). During the run, each candidate that passes G2 and G3 is a sample, also outside a session. Outside a session a sample makes no shot. In a session the candidate is also decided as usual. The Sound page shows the count, for example "Live shot: 2 of 5 shots".
- **Save:** `POST /api/v1/audio/fingerprint/teach/finish` trains the template from the last 10 samples. It needs at least 5 samples, else 409. `DELETE /api/v1/audio/fingerprint/teach` cancels the run. `DELETE /api/v1/audio/fingerprint/{fire_kind}` deletes a template.
- **Template:** the per-feature mean μ and standard deviation σ, using `peak_db` (optional), `rise_ms`, `decay_ms`, `crest`, `bands_db[*]` and `centroid_hz`. σ floor: max(σ, 1 dB) for dB features (`peak_db`, `bands_db`); max(σ, 0.1·|μ|) for all others. For `rise_ms` and `decay_ms` the floor is at least 0.5 ms (Q-SHOT-4). A band that is missing in a training shot is not in the template.
- **Similarity** = exp(−0.5 · mean_i(((f_i − μ_i)/σ_i)²)), which falls in (0, 1]. Each event gets the similarity to each taught fire kind (`similarity_dry`, `similarity_live`), and the event log shows them.
- Fingerprints are stored per **equipment profile × fire kind** (`dry`, `live`), in `fingerprints_json` of the profile (`16` §4.1). They can be retrained or deleted.
- A teach run writes to the current equipment profile. The label (§5.1b) and G6 read the fingerprints of the current profile only. They do not use the fingerprint of another profile or of the default profile.
- A change to another equipment profile loads its fingerprints and cancels the teach run. The samples of one profile do not train the fingerprint of another profile.

*Changed 2026-12-17 (change `simple-shot-trigger`).* "Learn my shot" trained one fingerprint per fire mode from the last accepted shots (`POST /api/v1/audio/fingerprint {fire_mode, n_shots}`). The route is removed. The database migration moves the stored templates (`16` §4.1).

### 5.1a Audio presets
`audio.preset` selects a bundle of threshold defaults:

| Preset | Bundle |
|---|---|
| `standard` (default) | §10 values |
| `ultra_sensitive` | For very quiet dry-fire clicks ("ultra-sensitive trigger mode"; FR-PAR-009): `abs_threshold_db` −50, `snr_margin_db` 12, `max_rise_ms` 5. G4 (`shot.gates.aiming`) and G6 (`shot.gates.fingerprint`) are forced on. G6 is `skipped` without a fingerprint. |
| `live_cartridge` | `abs_threshold_db` −20, `refractory_ms` 800, `shot.gates.recoil` on |

Editing any value switches the preset to `custom`. The station applies this rule to each settings patch and to the live threshold (`gates::leaves_preset`, *2026-12-27*), so each page has it. A forced gate shows as on and cannot be changed while its preset is selected.

### 5.1b Fire kind and fire mode of a shot (FR-SHOT-015)
The core function `oosst_core::audio::classify` labels each candidate with a **fire kind**, `live` or `dry`. It uses the candidate features and the fingerprints of the current equipment profile:

1. No fingerprint: the label is `shot.untaught_fire_kind` (default `live`, decided 2026-12-16, `21` Q-SHOT-9).
2. One fingerprint of fire kind K: the label is K when its similarity ≥ `audio.fingerprint_min`, else the other fire kind.
3. Two fingerprints: the fire kind with the higher similarity. A tie gives `dry`.

Rules 2 and 3 are a default to verify with recorded dry and live shots (`21` Q-SHOT-12).

- The rule has no state and no randomness (A1, A15). The live decision and the what-if replay give the same label for the same fingerprints.
- The decision thread labels the candidate after the features and before the shot time, because the shot delay depends on the fire kind (§6.1). The audio callback does not change (A4).
- **Fire mode of a shot.** A `dry` label gives the fire mode `dry`. A `live` label gives the fire mode of the gun type of the current equipment profile: `air_pistol`, `air_rifle` and `other` give `air`; `pistol_22`, `rifle_22` and `pistol_cf` give `cartridge` (`GunType::live_fire_mode`, `21` Q-SHOT-10). Without an equipment profile a live shot has the fire mode `air`. The equipment form shows "Live shots: air" or "Live shots: cartridge" next to the gun type.
- Each shot stores its fire mode (`shot.fire_mode`, `16` §4.3). The session actor derives the session fire mode from the accepted shots: one value when all shots have it, `mixed` when they differ, `null` without a shot (A5).
- The New session dialog and `POST /api/v1/audio/start` have no fire mode. A request with `fire_mode` gets 400 `invalid_args` that names the removed field (A10).
- A wrong label stays on the stored shot. The user can change the shot delay of one fire kind of a stored session (FR-PAR-014, §6.1). A manual relabel is not possible (`21` Q-SHOT-11).

### 5.2 Decision timing
With `t_shot = t_onset + av_offset_us + shot_delay_us` (§6.1), the decision is made at whichever comes first:
- **(a)** an aim sample with `t ≥ t_shot` has arrived. When G7 checks the candidate (G7 on, a `live` candidate with the fire mode `cartridge`), it must be `t ≥ t_shot + confirm_window_ms`. This guarantees that the bracketing frame for interpolation (§7) and the data for G4 and G7 exist.
- **(b)** a timeout at `t_shot + max(interp_max_ms, confirm_window_ms if G7 checks the candidate) + 50 ms` (for example when tracking was lost). The decision then uses the data available.

*Added 2026-12-29 (change `late-shot-samples`).* The decode of a large frame can need more time than the timeout, mainly on a slow computer. The sample of the frame after the shot then came after the decision, and the shot got the position of a frame before it (`pos_approx`), or no position. So when the camera already gave a frame at or after the time of (a), the timeout is 500 ms later: the sample of that frame is still in the pipeline. A camera that stopped before the shot keeps the timeout of (b). A replay does not use this rule, because its clock follows the samples (FR-DATA-009). The shot is then later than the limit of NFR-LAT-004, but its position is correct.

The shot event reaches the UI ≤ 100 ms after **t_shot** (≤ 150 ms with G7) (NFR-LAT-004).

When no camera session runs, no aim sample can arrive. The decision is then immediate (G1 rejects the candidate).

**G7 frame rules.** Condition (a) uses each pair of consecutive frames whose later frame is in [t_shot, t_shot + `confirm_window_ms`]; both frames must have a raw detection (valid or rejected). Condition (b) counts rejected frames and missing frames. A missing frame is inferred from a time gap of more than one frame period, also after the last frame up to the window end. "Continuous tracking" before the first lost frame means valid samples without a gap longer than `gap_break_ms`, for ≥ 100 ms, ending ≤ `gap_break_ms` before that frame.
- *Added 2026-12-23 (Q-SES-3).* The camera and the microphone stay on for 300 ms after the end of a camera session, and until each waiting sound has its decision. Thus the last shot before the end gets its frame after the shot. Gate G1 and the calibration use the phase and the target at the shot time.

### 5.3 Event log, rejection reasons and manual override (FR-SHOT-010..012)

**Rejection reasons** (normative enum stored in `sound_event.reason`):

| Stage / cause | Codes |
|---|---|
| G1 | `no_session`, `paused`, `preview`, `phase_closed` (only for phases with `accept_shots=false`) |
| G2 | `level`, `rise` |
| G3 | `refractory` |
| G4 | `not_aiming` |
| G5 | `relative_level` |
| G6 | `fingerprint` |
| G7 | `no_recoil` |
| Policy / other | `out_of_window` (any shot rejected by the `reject` out-of-window policy, including when no window is open), `device_lost` (camera lost at decision time), `manual_reject` (an accepted shot later rejected by the user) |

Every candidate is stored as a `SoundEvent` with its features, similarity, decision and reason, plus an optional audio snippet (§8). During a camera session, the station stores each decision as a `sound_event` row (`16` §4.3) and the snippet as an `audio_snippet` attachment. `GET /api/v1/audio` `recent_events` keeps the last 20 decisions (`17` §4). The UI event log shows the recent events. In it the user can:
- **Promote** a rejected event to a shot. The position is computed as in §7 if aim samples exist; otherwise the shot is marked `unscored` and the user can place it by clicking.
  *Refined 2026-11-16 (FR-TRK-002).* A promoted shot gets the aiming run (a live trace or a held run, `08` §7) that contains its time. If no run contains it, the shot gets the latest earlier run that ended not more than `trace.trace_gap_ms` before it. If no run is found, the trace start is the shot time. The shot takes the run start as `episode_start_us`. It goes to the open or stored episode of the run. A run without a stored episode gets a new stored shot episode from the run start to the end of the run or of the post-shot window, whichever comes first. The station computes the metrics from the recorded samples of the run that it keeps in memory (the last 120 s). For an older run, the metric values are `null` and the shot has `low_coverage`. A promoted shot does not latch the live trace.
- **Reject** an accepted shot. This is the same as delete/undo: a soft delete with an audit entry.
- **Tune** the thresholds. A "what-if" replay of the session's recent events shows which would be accepted with the new settings.

*Refined 2026-11-18 (FR-SHOT-010, FR-SHOT-011).*
- **Envelope.** Each audio decision has an envelope window: 250 values of `audio.env.v1` (`16` §5.3, 500 Hz) from 250 ms before to 250 ms after the onset. The decision thread copies the values from the envelope records that go to the session store, so the audio callback does not change. Value k is the record whose bin time is nearest to the window start + k · 2 ms. A bin without a record is `null`. The station stores the window in `sound_event.features_json` as `envelope: {rate_hz, t0_us, values}`. `t0_us` is the session time of the first value. The decision thread keeps the records of the last 7 s: 2 s and the 5 s of the queue. So the window is complete also after a pause of some seconds of the decision thread, for example because of a slow disk.
- **Timing of the window.** The decision does not wait for the window, because the shot must reach the UI in time (NFR-LAT-004). The decision thread sends the window when the record of its last bin exists, or 750 ms after the onset with the records that it has.
- **Gate input.** The session actor keeps the gate inputs of each of the last 200 decisions of the session in memory: the fire mode of the live decision, G1 session state, candidate features, onset, G4 aiming context and G7 motion evidence. A what-if replay gives them to the core gate function again. The accepted-shot history, the label and the fingerprints are not part of the record.
- **Reject is delete.** When `shot.delete` or `shot.undo` deletes the shot of an accepted sound event, the event gets decision `rejected` with reason `manual_reject`. `shot.restore` gives the event decision `accepted` again. Promote of a `manual_reject` event restores its shot, so one sound never gives two shots. The event of a promoted shot keeps its gate reason.
- **Aim of a rejected event.** A gate-rejected audio event keeps the aim at its shot time (§7) when the camera has samples. Thus Promote scores the event at that aim. Without samples the event has no aim, and Promote refuses it (Q-SHOT-6).
- **Below the trigger level.** A sound below the trigger level (§3 step 4) is not a candidate and has no sound event. For example, a neighbour shot at −30 dBFS is below the default trigger level of −30 dBFS after the high-pass filter, while the own shots peak at −12 dBFS.

*Refined 2026-11-18 (FR-SHOT-012).*
- **What-if.** `POST /api/v1/audio/what-if` (`17` §4.1) takes a settings patch. The settings validator checks the patch. The session actor replays the recorded gate inputs of the audio events of the session with the patched settings, through the core function `audio::what_if`. The settings and the session do not change.
- **Replay order.** The replay evaluates the records in onset order with a fresh accepted-shot history, because G3 and G5 depend on the earlier accepted shots. A record that the replay accepts goes into this history. The replay does not use the deletes and the promotions of the user: it shows what the gates alone decide. Each record keeps its G1 session state, its G4 aiming context and its G7 motion evidence. The replay labels each record again with the current fingerprints (§5.1b) and takes the live fire mode of the current equipment profile. G6 and G7 use this label.
- **Events that are not re-evaluated.** The replay evaluates an event again only when its recorded reason is the result of the gates. An event that the decider or the session actor rejected after the gates passed (for example the re-arm rule, an engine refusal or a stopped capture) is not re-evaluated. A `manual_reject` event is not re-evaluated. These events keep their recorded decision and do not go into the history of the replay. A promoted event keeps its gate reason as the recorded decision, and the replay evaluates it again.
- **Limit.** Only detected candidates are re-evaluated. A sound below the trigger level was never a candidate, so it has no record. The replay cannot test `hp_hz`, `snr_margin_db`, `onset_fraction` or the trigger level, and the what-if panel states this limit.
- **Apply.** The panel sends the tested patch to `PATCH /api/v1/settings/app`. A changed value switches the preset to `custom` (§5.1a), in the what-if and in Apply, so that a preset that forces a gate on has the same effect in both. The later decisions use the new values.

## 6. A/V synchronisation

### 6.1 Time base
- All timestamps are on one **monotonic session clock**, in µs (`14-system-architecture.md` §4).
- Video frames are stamped at **mid-exposure** (`08-vision-pipeline.md` §1).
- Audio samples are mapped by the clock model in §2.1.
- Residual constant delays differ between the two paths (USB isochronous scheduling, driver buffering, camera readout, mic acoustic path). They are corrected by one calibrated constant, **`av_offset_us`**, which is added to audio times:

`t_shot = t_onset + av_offset_us + shot.delay_us[fire_kind]`

The fire kind (`dry` or `live`) is the label of the candidate (§5.1b, FR-SHOT-007). `shot.delay_us.dry` and `shot.delay_us.live` model a deliberate offset per fire kind. The default is 0 for both; the click or bang marks the release. They are user-adjustable (advanced), for example to approximate barrel time.

Each shot has its own old delay (*2026-12-23*, `history-delay-per-shot`): `t_shot − t_onset − av_offset_us`, or `delay_us` of the shot in a session without stored onsets. Thus a shot that an earlier change skipped moves correctly at the next change. History shows the number of moved and skipped shots. After the session, the owner can change the delay of a stored session (FR-PAR-014, `POST /api/v1/sessions/{id}/shot-delay {delay_us, fire_kind?}`). With `fire_kind`, only the audio shots of that fire kind move; without it, all audio shots move. Each moved shot moves by the change of the delay, its position comes from the stored samples at the new time (a shot without a sample there keeps its time), and the recompute job rescores it and derives the totals and metrics again with an audit entry. The session stores the delays in `shot_delays_us {dry, live}`. A session stored before the change `simple-shot-trigger` has one `shot_delay_us`; it reads as the delay of both fire kinds. History shows one "Shot delay" input for each fire kind of the session.

### 6.2 Tap-test calibration (FR-CAL-006)
1. The user aims at the target and **taps the gun or camera body** sharply with a hard object, 6–10 times, at least 1 s apart. Each tap produces a sharp sound and, **at the same physical instant**, a small, sudden image shake.
2. **Video onset per tap:**
   - The still aim is the 200 ms that end 50 ms before the audio onset. Compute the mean speed of the aim and the standard deviation σ of the speed, from frame to frame.
   - The shake is the first motion between two frames, from 50 ms before to 200 ms after the audio onset, whose speed differs from the mean by more than max(6σ, 0.3 px per frame interval), and that moves 0.3 px or more. The second condition is for two frames with a short interval: there, the noise of the detection alone gives a high speed. The interval before it is a part of the shake when it is faster than half of this limit in the same direction.
   - The search starts before the sound, because the sound of a slow audio input is late. Then the offset is negative.
   - The rule uses the speed and not the position. The sway of a shooter moves the aim further than the shake does, but slowly. In a simulation with a sway of 2 mm (SD) and a shake of 2.5 mm, a rule on the position (6σ of the position, used until 2026-12-23) found 22 to 24 % of the shakes with a median error of more than 50 ms. The rule on the speed found 85 % at 60 fps, 98 % at 100 fps and 100 % at 250 fps. Without a tap, it gave a wrong shake in 0 to 4 % of the cases, and the rule on the position in 19 to 22 %.
   - The onset is the start of the shake. t0 is the last frame before the shake, and t1 and t2 are the next two frames. d1 and d2 are their distances from the position at t0, without the mean motion of the aim.
     - The motion continues (d2 − d1 ≥ 0.5 · d1): the onset is t1 − d1 ÷ v. v is the larger one of the two frame-to-frame speeds.
     - The motion does not continue: the shake is shorter than the frame period. The onset is the middle of t0 and t1.
   - A line from t0 to t1 is not correct for a sudden shake: it always gives a time near t0. In a simulation with six shapes of the shake, its mean error was −2.4 to −6.5 ms at 60 fps and −0.6 to −3.8 ms at 100 fps.
   - One tap still has an error of up to half a frame period. At 60 fps this gives a MAD of 3 to 4 ms, so the rule MAD ≤ 3 ms often rejects a correct tap test. At 100 fps the MAD is usually 2.5 ms or less, but the rule still rejects up to 22 % of the correct tap tests (*measured 2027-01-02*, see Q-CAL-3). Use 100 fps or more for the tap test (Q-CAL-3 in `21`).
   - Do not interpolate in a gap. When the bracketing frames are more than 12 ms and more than 2.5 frame intervals apart (the 10 % quantile of the intervals of the still aim), the sound has no video onset (`frames_lost`). The same applies to each gap between the start of the search and the shake, and to a gap at the end of the search when no shake is found. The shake can start at each time in the gap, so an interpolated time can be wrong by the length of the gap (measured on a loaded computer on 2026-12-23: −4.7 ms and −11.6 ms where 12 ms is correct).
   - A sound without a video onset is not a tap: it does not count, and it does not block the next tap. The list keeps the last 10 of these sounds with the reason: `no_still_aim`, `frames_lost` or `no_shake`. A sound from before the first detection of the step is ignored.
3. **Audio onset per tap:** §3.
4. **Estimate:** Δ_i = t_video_i − t_audio_i, and `av_offset_us` = median(Δ_i).
   - Quality is reported as the MAD.
   - The result is accepted only with N ≥ 5 taps and MAD ≤ 3 ms. Otherwise the wizard asks the user to repeat.
5. The result is stored in the calibration profile with a timestamp. It applies to each target of the equipment profile, and Settings → Sound shows it (§6.3).

### 6.3 Manual adjustment
- The offset belongs to the camera and the microphone, not to a target. Thus all targets of the equipment profile and the selected camera have the same offset, and the setting `av_offset_us` shows it *(2026-12-23)*:
  - A write of the setting stores a calibration version (`manual`) for each target with another offset. Before, the setting had no effect on a target with a calibration version.
  - An accepted tap test and a restored version also give their offset to the other targets and to the setting. Before, a tap test applied to one target only.
  - After a start of the station, a change of the camera or a change of the equipment profile, the versions give the offset. When they differ (versions of an older station), the newest version with an offset other than 0 gives it. A camera without versions keeps the setting.
- An A/V offset slider covers −200 to +200 ms in 0.5 ms steps.
- While the slider is being moved, the **last shot is re-interpolated live** with the candidate offset. The user sees the shot marker move along the trace.

### 6.4 Live-fire drift monitor (.22 and air, informative)
- The core module `audio::drift` finds the start of the recoil of each accepted `live` audio shot in the aim samples (FR-SHOT-014).
- The reference time is `t_onset + av_offset_us`. It does not include `shot.delay_us`, because the user selects that delay.
- **Recoil start:**
  - The search window is ±50 ms about the reference time. An offset that is too large gives a recoil before the reference time.
  - The still aim is the mean of the 200 ms before the window.
  - The recoil starts before the first frame that is displaced by more than max(6σ, 1 mm) and that moved faster than `shot.confirm_speed_mm_s` (G7 condition (a)), or before 2 or more missing frames (the target left the frame).
  - The result is the middle between the last still frame and the next frame. §6.2 interpolates the displacement of a tap. Recoil is too fast for that: at 100 fps the target can be out of the frame in the next frame. The frames of different shots have different phases, so the median has no bias.
  - A shot without a still aim, without recoil, or with a frame period above 20 ms does not count.
- The recoil of a correct offset starts 0 to 10 ms after the shot. When the median of the last 10 shots is more than 5 ms outside this range (below −5 ms or above 15 ms), the session gets the warning `av_drift`. The session summary shows the median and asks for a new tap test.
- One offset gives one suggestion in a session. A new offset starts the monitor again.
- Before the user teaches the shots, a dry shot can have the label `live` (§5.1b). Its motion is slower than the G7 speed, so it does not count.

## 7. Shot position

1. Find the valid aim samples s_a and s_b with t_a ≤ t_shot ≤ t_b.
2. **Normal case**, both present and t_b − t_a ≤ `gap_break_ms`: linear interpolation `p = s_a + (s_b − s_a)·(t_shot − t_a)/(t_b − t_a)`, computed on the **raw detections** (u, v), then transformed (`10-coordinates-and-calibration.md` §4.7).
   **Recoil** (*added 2026-12-28, FR-SHOT-016*). With `trace.recoil_correction` on, a live shot can take its position from the path of the samples before the shot. See "Recoil between two frames" below.
3. **Edge case**, a gap or only one side present: use the nearest valid sample within `interp_max_ms`. The shot gets the flag `pos_approx`.
4. **No valid sample** within `interp_max_ms`: the shot is stored as `unscored` (normally prevented by G4). The UI prompts the user to delete it or place it manually.
   **No camera frame at the shot** (*added 2027-01-01, FR-SHOT-017*). This case applies when the camera gave no frame between the last valid sample and t_shot. Then the position is this last sample, when it is at most 250 ms old (`MISSING_FRAMES_MAX_US`, `21` Q-SHOT-16). The shot gets the flag `pos_approx`. The sample after the gap is not used, because it can show the recoil. A recompute uses the same rule for a stored shot with `pos_approx`.
5. The shot record stores t_shot, t_onset, av_offset_us, the bracketing sample sequence numbers and the interpolation weight. This makes the result reproducible.

**Recoil between two frames** (*added 2026-12-28, FR-SHOT-016*). The shot leaves the gun before the muzzle flips. At 100 fps, the next frame is up to 10 ms after the shot, and the target can then be tens of millimetres away. An interpolation to this frame moves the shot in the direction of the recoil. The setting `trace.recoil_correction` corrects this:

- The path of the aim is the line through the last sample s_a and the oldest sample at most 25 ms before it (at least the sample before s_a).
- The path error of a sample is its distance from the path of the samples before it. The usual error is the median of the path errors for each µs over the last 400 ms.
- s_b shows a sudden movement when its path error is more than 6 × the usual error for the time t_b − t_a, and more than 1 nominal mm.
- The position is then the path at t_shot. The shot record has the two samples of the path, and the weight is 1 or more.
- With fewer than 8 path errors (a short trace, or a gap longer than `gap_break_ms`), the linear interpolation stays.
- The recompute job and a change of the shot delay (FR-PAR-014) use the same rule, with the stored setting of the session.

The setting is off by default, and a shot with the label dry never uses the correction. Without a taught gun sound, the label is `shot.untaught_fire_kind` (§5.1b), so a dry shot can then have the label live. The camera cannot tell recoil from a trigger jerk that starts between s_a and the shot: both give a sudden movement in s_b. The correction then hides a real error of the shooter. A jerk that starts before s_a stays in the position, because s_a is on the path.

Measured with the core tests on the simulated muzzle flip of `19` §4.2 at 100 fps: the median error is 0.07 mm with the correction and 9 mm without it.

The limit of 6 × the usual error grows with the hold and with the frame period. A small muzzle flip below it stays in the position. Measured on 1200 simulated shots with a hold of σ = 15 mm (*2027-01-02*): 1 % of the shots have an error above 17 mm at 30 fps, 4.8 mm at 60 fps and 2.6 mm at 100 fps. So use 60 fps or more for a gun with recoil.

Measured on 478 recorded shots of an air pistol at 83 fps: the correction would change 3 shots, by 0.7 to 5.6 mm. One of them is a dry shot, which has no recoil. In 103 live shots with a frame at least 8 ms after the shot, the median movement is 1.9 mm, and only 2 shots are far above it, in different directions. Recoil repeats at each shot of a gun. So these movements are probably trigger jerks or detection errors, and an air pistol does not need the correction. Its use is for guns with a large muzzle flip, for example .22 pistols (`21` Q-SHOT-15).

## 8. Audio snippets (diagnostics and learning)
- With `audio.save_snippets` = `accepted+rejected` (default; options `off`, `accepted`), a snippet of [t_onset − 200 ms, t_onset + 400 ms] is stored as 16-bit PCM for each candidate.
- Rejected snippets are capped at 300 per session.
- *Added 2026-12-30 (`quiet-ended-session`).* The microphone can stay on after a session, for example with `--simulate` or on the Sound page. A sound at that time belongs to no session: its snippet does not change `snippets_dropped`, and the station does not write the ended session again.
- The API gives a snippet as a WAV file (`17` §4.1, §4.7). No page plays it yet. Use it to find out which sound made a candidate. The fingerprints (§5.1) and the what-if replay (§5.3) use the stored features, not the snippets.

## 9. Live audio indicators (UI)
- Level meter (peak dBFS, 20 Hz updates). The Sound page reads `GET /api/v1/audio` every 50 ms while the input runs, and every 250 ms while it is stopped. The period counts from the start of each read. The `audio.level` channel (`17` §3.5) is not produced yet.
- Without a running capture, the Sound page stores each change (microphone, threshold, refractory time, A/V offset) at once. A camera session opens the microphone itself, with the stored values.
- Noise-floor marker, threshold line and peak-hold marker. A reset button clears the peak-hold.
- A dot for each candidate, coloured by decision (green accepted, grey rejected, with a tooltip giving the reason).
- In the Settings view, a 5 s scrolling envelope plot with markers at candidate onsets.

*Refined 2026-11-19 (FR-SHOT-013).*
- **Source.** The plot shows the `audio.env.v1` records (`16` §5.3) of the last 5 s. The input loop of the station copies each record into a 5 s tail when it takes the records for the session store. The audio callback and the worker thread do not change. `GET /api/v1/audio/envelope` (`17` §4) gives the tail as dBFS. The core function `amplitude_db` converts each level. A stop or a new capture clears the tail.
- **Plot.** The x axis is the 5 s before the newest record. The y axis is the range of `audio.abs_threshold_db` in the settings schema. The plot has horizontal lines for the noise floor, the threshold, the effective trigger level and the peak hold. A line is not drawn when its value is not known.
- **Candidate markers.** Each decision in `recent_events` whose `onset_us` is in the window has a vertical line and a dot at its onset. The colour shows the decision (accepted or rejected). The tooltip gives the reason.
- **Cost.** The page reads the envelope every 100 ms and draws it only while capture runs and the plot is visible.

## 10. Configuration summary

Full ranges are in `appendix-a-configuration-reference.md`.

| Key | Default | Notes |
|---|---|---|
| `audio.device_id` | auto | Stable id |
| `audio.channel_mode` | `max` | `max` \| `mix` |
| `audio.hp_hz` | 1000 | 0 = off |
| `audio.abs_threshold_db` | −30 | dBFS |
| `audio.snr_margin_db` | 20 | |
| `audio.onset_fraction` | 0.3 | |
| `audio.max_rise_ms` | 3 | |
| `audio.refractory_ms` | 500 | |
| `audio.rel_margin_db` | 12 | |
| `audio.fingerprint_min` | 0.6 | |
| `audio.save_snippets` | `accepted+rejected` | |
| `shot.min_tracking_before_ms` | 300 | |
| `shot.confirm_window_ms` | 60 | |
| `shot.confirm_speed_mm_s` | 300 | |
| `shot.gates.session` … `shot.gates.recoil` | see §5 | One gate set (G1 to G7), advanced |
| `shot.untaught_fire_kind` | `live` | Fire kind before teaching (§5.1b), basic |
| `shot.delay_us.dry`, `shot.delay_us.live` | 0 | Per fire kind (§6.1), advanced |
| `av_offset_us` | 0 | Per calibration profile |

## 11. Acceptance tests (excerpt)

| ID | Scenario | Expected |
|---|---|---|
| AT-SHOT-01 | Synthetic click (1 ms rise, −10 dBFS) at a known sample, 48 kHz. The reference onset is the first sample where the **high-passed** synthetic waveform reaches 0.3·peak. | Onset error ≤ 1 sample |
| AT-SHOT-02 | Low-frequency thump at 200 Hz, −10 dBFS | Rejected (hp + rise) |
| AT-SHOT-03 | Click while the aiming state is NO_TARGET (reloading) | Rejected, reason `not_aiming` |
| AT-SHOT-04 | Neighbour click 15 dB quieter than the median of the last 5 accepted shots | Rejected, reason `relative_level` |
| AT-SHOT-05 | Second click 120 ms after an accepted shot | Rejected, reason `refractory` |
| AT-SHOT-06 | Tap test with 8 synthetic taps (video onset = audio onset + 12.0 ms ± 1 ms jitter) | av_offset = 12.0 ± 0.5 ms |
| AT-SHOT-07 | Shot time halfway between two samples at (0,0) and (1,0) mm | Position (0.5, 0) |
| AT-SHOT-08 | Promote a rejected event | Shot created and scored, audit entry, statistics updated |
| AT-SHOT-09 | Live .22 mode, bang without recoil motion (neighbour) | Rejected, reason `no_recoil` |
| AT-SHOT-10 | Live .22 mode, own shot whose recoil throws the target out of the frame 8 ms after t_shot | Accepted (G7 condition b) |
| AT-SHOT-11 | av_offset +14 ms, 100 fps: decision waits for the frame after t_shot | Shot not `pos_approx`; interpolated position error ≤ 0.05 mm on the synthetic trace |
| AT-SHOT-12 | 200 shots with the simulated muzzle flip at 60, 100 and 200 fps, and five shots with a 40 mm flip through the simulated devices | With `trace.recoil_correction`: median position error ≤ 0.3, 0.15 and 0.1 mm; live shots through the devices ≤ 1 mm each and ≤ 0.2 mm median |
