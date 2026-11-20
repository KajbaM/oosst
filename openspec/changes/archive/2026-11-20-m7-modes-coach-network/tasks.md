# Tasks

This change tracks the M7 acceptance only. Do not tick an item until its check passes on the main branch.

## 1. Linked changes

- [x] 1.1 Archive `m7-modes-presets`. Verify: it is in `openspec/changes/archive/`, and `openspec/specs/modes`, `live-view` and `settings` have its requirements.
- [x] 1.2 Archive `m7-coach-view`. Verify: it is in `openspec/changes/archive/`, and `openspec/specs/coach-view`, `sessions`, `shot-detection`, `analysis-parity` and `ui-general` have its requirements.
- [x] 1.3 Archive `m7-network-pairing`. Verify: it is in `openspec/changes/archive/`, and `openspec/specs/network`, `settings`, `analysis-parity` and `ui-general` have its requirements.

## 2. Acceptance

- [x] 2.1 E2E-09 passes: run `npm --prefix web run e2e -- -g E2E-09`. Verify: the test passes.
  - Result (2026-11-19): passes on `main` at `30cddd4`.
- [x] 2.2 E2E-11 passes: run `npm --prefix web run e2e -- -g E2E-11` on a machine with a non-loopback IPv4 address. Verify: the test passes.
  - Result (2026-11-19): passes on `main` at `30cddd4`, with the address `192.168.100.9`.
- [x] 2.3 E2E-14 passes: run `npm --prefix web run e2e -- -g E2E-14`. Verify: the test passes.
  - Result (2026-11-19): the Playwright test passes on `main` at `30cddd4`. See the blocker of 2.5 for the station test of E2E-14.
- [x] 2.4 Manual tablet test: turn LAN access on, pair a tablet as `coach` over Wi-Fi, run a 10-minute simulator session, and open the Coach view on the tablet. Verify: the live trace has no glitch, and the tablet `client.perf` shows end-to-end latency p95 ≤ 120 ms in Settings → Network. Record the tablet model, the browser and the values in this change.
  - Result (2026-11-19, `live-ui-polish`): the user reports no glitch. Device: an Android phone (not a tablet). Browser: Chrome. End-to-end latency p95: 20 ms to 40 ms.
  - Defect: the QR code used the `docker0` address `172.17.0.1`, which the phone cannot reach. Change `qr-address-selection` fixes it. It is archived (`2026-11-19-qr-address-selection`), and the phone paired with the QR code on 2026-11-19. The result is on the main branch since `30cddd4`.
- [x] 2.5 Run `cargo xtask ci`, `npm --prefix web test`, `npm --prefix web run e2e` and `openspec validate --all --strict` on the main branch. Verify: all pass. Then archive this change.
  - Result (2026-11-19, `main` at `30cddd4`): `npm --prefix web test` passes (197 tests), `npm --prefix web run e2e` passes (130 passed, 1 skipped; E2E-09, E2E-11 and E2E-14 pass), and `openspec validate --all --strict` passes.
  - Blocker (closed): `cargo xtask ci` failed. The station test `e2e_14_simulator_neighbour_and_handling_are_rejected_with_reasons` (`crates/oosst-station/tests/sound_events.rs`) failed in 2 of 2 full runs on `main` and in 1 of 8 runs alone. The stored sound events had no event for the injected neighbour shot.
  - Cause: the sample ring of `audio.rs` was not the cause (0 dropped samples). The injected neighbour shot took its noise seed from the time of the request. Its peak after the 1000 Hz high-pass then changed by about 7 dB, and was sometimes below the `-30` dBFS trigger. Change `fix-injected-sound-seed` (archived `2026-11-19-fix-injected-sound-seed`) seeds each injected sound from its ordinal.
  - Result (2026-11-20, `main` at `c3d27ed`, in a clean worktree): `cargo xtask ci` passes, with E2E-14 in the station. `npm --prefix web test` passes (197 tests). `npm --prefix web run e2e` passes (131 passed). `openspec validate --all --strict` passes (36 items).
