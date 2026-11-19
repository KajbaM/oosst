## Why

The station test `e2e_14_simulator_neighbour_and_handling_are_rejected_with_reasons` fails at random. It failed in 2 of 2 full `cargo xtask ci` runs on `main`, and in 1 of 8 runs alone. This blocks task 2.5 of `m7-modes-coach-network`.

The cause is not CPU load. The simulator seeds the waveform of an injected neighbour shot or handling noise with the onset time of the sound. That time depends on the arrival time of the `POST /api/v1/simulator/events` request, so each run gets a different waveform. After the 1000 Hz detector high-pass, the peak of a `-26` dB neighbour shot spreads by approximately 7 dB over the seeds. 93 of 2000 seeds (4.7 %) stay below the `-30` dBFS trigger. A failing run had 6 triggers, 0 dropped samples and 0 gaps: the neighbour shot did not trigger. This breaks the determinism rule A15: the same injected events must give the same sounds.

## What Changes

- The simulator seeds the waveform of each injected sound from the ordinal of the event in the list of injected events, not from its onset time. Thus the same injected sequence gives the same PCM, at any request time.
- The sounds of the scenario file keep their current seeds. Their waveforms do not change.
- New tests check that an injected sound does not depend on its injection time, and that the injected neighbour shots of E2E-14 trigger and get rejected by G5.
- Docs 19 §4.3 and 17 §4 state the seed rule.
- Requirement ids: FR-SIM-003 (MODIFIED).

Out of scope:
- The detector, the gates and their settings. The `-30` dBFS trigger and the 12 dB G5 margin stay.
- The levels of the existing tests, unless task 1.3 shows that a deterministic waveform is outside the G5 window.
- The `mpi_zero` test that also fails at random under load. A separate change examines it.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `simulator`: FR-SIM-003 adds a scenario: an injected sound is the same at any injection time.

## Impact

- `crates/oosst-core/src/simulator/sound.rs`: the seed of a sound event.
- `crates/oosst-station/src/sim/mod.rs` and `sim/microphone.rs`: the ordinal of each injected event.
- Tests: core unit test, `crates/oosst-station/tests/sound_events.rs`, `web/e2e/soundLog.spec.ts` (no change expected).
- Docs: `oosst-spec/docs/19-testing-and-quality.md` §4.3, `17-api-and-protocol.md` (simulator events).
- Unblocks task 2.5 of `m7-modes-coach-network`.
