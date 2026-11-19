## Context

- `MicSynth::add` (core `simulator/sound.rs`) seeds a neighbour shot with `seed ^ SOUND_SEED ^ onset_us`, and the rustle of handling noise with `seed ^ onset_us`.
- `SimDevices::inject` stores an injected event at `now + t_s`. `now` is the time of the request, so `onset_us` differs in each run.
- Two paths render the sounds. The microphone thread adds each new injected event (`sim/microphone.rs`). `SimDevices::sounds()` renders all events again after a script origin change, and for the ground truth. Both paths must give the same seed.
- The event list of `SimDevices` starts with the scenario file events. Injected events follow in the order of the requests.
- Probe on 2026-11-19 (2000 seeds, 48 kHz, 2nd-order 1000 Hz high-pass, tilt 2000 Hz): a raw `-26` dB neighbour shot has a measured peak from `-31.38` to `-24.35` dBFS (median `-28.08`). The G5 window for the E2E-14 scenario is `-30` to `-23.8` dBFS (own shots `-11.8` dBFS, margin 12 dB).

## Goals / Non-Goals

**Goals:**
- An injected sound has the same samples for the same position in the injected sequence (A15).
- No change to the sounds of scenario files.

**Non-Goals:**
- Less spread of the neighbour waveform. A real neighbour shot varies too.
- A change of the detector or of the gate settings.

## Decisions

### D1. Seed field on the sound event

`SoundEvent` gets a field `variant: u64` with `#[serde(skip)]`, so the ground-truth JSON does not change. `MicSynth::add` uses `variant` where it used `onset_us` for the seed.
- `event_sound(event)` sets `variant = onset_us as u64`, as now. Scenario file events use it.
- The new `injected_sound(event, ordinal)` sets `variant = INJECTED_SEED ^ ordinal`. `ordinal` is the 0-based position of the event in the injected events.

Alternative: seed all events from their list index. Rejected: the scripted neighbour shot of `basic_ap10.json` would change its waveform.

### D2. Ordinal in both render paths

- `SimDevices::sounds()` renders the scenario file events with `event_sound` and the events after them with `injected_sound`, with their ordinal.
- The microphone thread knows the number of scenario file events. For a new event at list index `i`, the ordinal is `i − file events`.
- A non-sound event (for example `camera_disconnect`) also takes an ordinal. Thus the ordinal depends only on the sequence of requests.

### D3. Test levels

After D1, the waveform of the n-th injected sound is fixed. Task 1.3 measures the peak of the injected neighbour shots of E2E-14 (ordinals 0 and 2 in the Playwright test, ordinal 0 in the station test). If a peak is outside `-29.5` to `-24.3` dBFS (0.5 dB from each limit), the task changes the test level of that injection, and records the measured values.

## Risks / Trade-offs

- [All injected neighbour shots of one ordinal sound the same in each run] → This is the purpose. Different ordinals still give different waveforms.
- [A test that injects events in a different order gets other waveforms] → The order is part of the test, so the result stays deterministic.
