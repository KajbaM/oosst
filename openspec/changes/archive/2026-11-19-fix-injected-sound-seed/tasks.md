# Tasks

## 1. Deterministic injected sounds (FR-SIM-003)

- [x] 1.1 Add the core tests `fr_sim_003_injected_sound_does_not_depend_on_the_injection_time` (the same ordinal at two onset times gives the same samples) and `fr_sim_003_scenario_sound_keeps_its_onset_seed` (a scenario neighbour shot gives the same samples as `event_sound` before the change). Verify: the first test fails first.
- [x] 1.2 Add `variant` to `SoundEvent`, `injected_sound`, and the ordinal in `SimDevices::sounds()` and in the microphone thread (design D1, D2). Verify: tests 1.1 pass, and `cargo test -p oosst-core` and `cargo test -p oosst-station` pass.
- [x] 1.3 Measure the high-passed peak of the injected neighbour shots of E2E-14 at `-26` dB (ordinals 0 and 2). If a peak is outside `-29.5` to `-24.3` dBFS, change the level of that injection in `sound_events.rs` or `soundLog.spec.ts` (design D3). Record the values in this file. Verify: the values are recorded.
  - Result (2026-11-19, `features.peak_db` of the stored sound events in two station runs):
    - Ordinal 0 at `-26` dB: `-27.09` and `-27.16` dBFS. The level stays `-26` in both tests.
    - Ordinal 2 at `-26` dB: no sound event, so the peak is below the `-30` dBFS trigger.
    - Ordinal 2 at `-22` dB: `-26.52` dBFS. `soundLog.spec.ts` now injects the later neighbour shot at `-22`.
    - Ordinal 1 (handling noise at `-20` dB): `-23.30` and `-23.16` dBFS, rejected by G2.

## 2. Docs

- [x] 2.1 State the seed rule in `oosst-spec/docs/19-testing-and-quality.md` §4.3 and at `POST /api/v1/simulator/events` in `17-api-and-protocol.md`. Verify: each statement agrees with the code.

## 3. Verification

- [x] 3.1 Run `cargo test -p oosst-station --test sound_events` 10 times, and 3 times next to `cargo test --workspace`. Verify: all runs pass.
- [x] 3.2 Run `cargo xtask ci`, `npm --prefix web test`, `npm --prefix web run e2e -- -g E2E-14` and `openspec validate --all --strict`. Verify: all pass.
  - Result (2026-11-19): `cargo xtask ci` passes. `npm --prefix web test` passes (229 tests). `openspec validate --all --strict` passes (39 items). The `sound-log` Playwright project passes (3 tests, also FR-SHOT-012 with the `-22` dB neighbour shot).
  - The full `npm --prefix web run e2e` run had 105 passed and 1 failed. The failed test is `e2e/targetPrint.spec.ts`, an uncommitted M8 file of another session. This change does not touch it.
  - 3.1 result: 10 of 10 runs alone and 3 of 3 runs next to `cargo test --workspace` pass.

## Workflow follow-up

- Archive this change. Then continue task 2.5 of `m7-modes-coach-network`.
