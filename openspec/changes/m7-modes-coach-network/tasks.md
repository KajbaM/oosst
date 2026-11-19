# Tasks

This change tracks the M7 acceptance only. Do not tick an item until its check passes on the main branch.

## 1. Linked changes

- [ ] 1.1 Archive `m7-modes-presets`. Verify: it is in `openspec/changes/archive/`, and `openspec/specs/modes`, `live-view` and `settings` have its requirements.
- [ ] 1.2 Archive `m7-coach-view`. Verify: it is in `openspec/changes/archive/`, and `openspec/specs/coach-view`, `sessions`, `shot-detection`, `scatt-parity` and `ui-general` have its requirements.
- [ ] 1.3 Archive `m7-network-pairing`. Verify: it is in `openspec/changes/archive/`, and `openspec/specs/network`, `settings`, `scatt-parity` and `ui-general` have its requirements.

## 2. Acceptance

- [ ] 2.1 E2E-09 passes: run `npm --prefix web run e2e -- -g E2E-09`. Verify: the test passes.
- [ ] 2.2 E2E-11 passes: run `npm --prefix web run e2e -- -g E2E-11` on a machine with a non-loopback IPv4 address. Verify: the test passes.
- [ ] 2.3 E2E-14 passes: run `npm --prefix web run e2e -- -g E2E-14`. Verify: the test passes.
- [ ] 2.4 Manual tablet test: turn LAN access on, pair a tablet as `coach` over Wi-Fi, run a 10-minute simulator session, and open the Coach view on the tablet. Verify: the live trace has no glitch, and the tablet `client.perf` shows end-to-end latency p95 ≤ 120 ms in Settings → Network. Record the tablet model, the browser and the values in this change.
  - Result (2026-11-19, `live-ui-polish`): the user reports no glitch. Device: an Android phone (not a tablet). Browser: Chrome. End-to-end latency p95: 20 ms to 40 ms.
  - Defect: the QR code used the `docker0` address `172.17.0.1`, which the phone cannot reach. Change `qr-address-selection` fixes it. It is archived (`2026-11-19-qr-address-selection`), and the phone paired with the QR code on 2026-11-19. Tick 2.4 when this result is on the main branch.
- [ ] 2.5 Run `cargo xtask ci`, `npm --prefix web test`, `npm --prefix web run e2e` and `openspec validate --all --strict` on the main branch. Verify: all pass. Then archive this change.
