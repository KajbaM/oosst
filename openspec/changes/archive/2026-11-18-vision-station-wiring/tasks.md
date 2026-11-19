# Tasks

Each numbered group is one pull request of at most about 800 changed lines.

## 1. Luma and frame time (FR-CAP-003, FR-CAP-004)

- [x] 1.1 Add tests `fr_cap_004_station_luma_equals_core_luma` for each pixel format. Verify: tests fail on the current `decode_luma`.
- [x] 1.2 Replace the station `decode_luma` with `oosst_core::vision::luma`. Verify: test 1.1 passes and `cargo xtask ci` is green.
- [x] 1.3 Add the Y16 bit-depth key to the core settings schema (default 10). Wire it to the extractor. Verify: `fr_cap_004_y16_bit_depth_is_a_setting`.
- [x] 1.4 Add tests `fr_cap_003_*` for mid-exposure correction and the arrival-time fallback flag, with a simulated buffer. Verify: tests fail first.
- [x] 1.5 Use the driver timestamp and exposure read-back as the frame time. Count fallbacks in diagnostics. Verify: tests 1.4 pass.

## 2. Rejected samples and interpolation joins (FR-TRK-001, FR-DET-010)

- [x] 2.1 Add the test `fr_trk_001_rejected_samples_reach_the_aiming_machine` in the session actor. Verify: it fails first.
- [x] 2.2 Forward one sample per frame (position, raw pixels, flags, reject reason, seq) from the camera thread to the actor. Feed rejected samples to the aiming machine. Verify: test 2.1 passes.
- [x] 2.3 Add the `interpolated_join` flag to the `aim` wire message. Verify: `fr_det_010_interpolated_join_is_on_the_wire` (station) passes.
- [x] 2.4 Draw an interpolated join dashed in the live trace. Verify: vitest `fr_det_010_join_is_dashed` and the E2E pixel probe.

## 3. Provisional samples and retraction (FR-DET-009)

- [x] 3.1 Add hub and WebSocket tests `fr_det_009_*` for both `spike_delay` modes, with a scripted one-frame spike. Verify: they fail first.
- [x] 3.2 Send the held sample as provisional from the camera thread, then the classified sample or a retraction. Verify: tests 3.1 pass.
- [x] 3.3 Make the web client remove a retracted provisional sample from the live trace. Verify: vitest `fr_det_009_retracted_sample_is_removed`.
- [x] 3.4 Delete the "live streams do not contain provisional samples yet" note in `oosst-spec/docs/17-api-and-protocol.md`. Verify: doc review.

## 4. Debug channel (FR-DET-012)

- [x] 4.1 Add tests `fr_det_012_*`: no debug work without a request, vectors with a request, mask PNG at most 5 fps. Verify: they fail first.
- [x] 4.2 Arm debug from `preview.config` through one atomic flag. Send `DebugFrame` to the preview thread through a bounded drop-oldest queue with a counter. Verify: tests 4.1 pass.
- [x] 4.3 Encode the mask PNG on the preview thread and send vectors with the preview. Verify: station test and `docs/17` message table updated.
- [x] 4.4 Draw the debug overlay over the preview for modes raw, mask, edges+fit, roi and all. Verify: Playwright test with the simulator.

## 5. Detection settings page (FR-SET-004)

- [x] 5.1 Add D2 and D3 parameters to the Detection page from the served schema. Verify: vitest and the settings coverage list.
- [x] 5.2 Add the debug view selector to the Detection page. Verify: Playwright test shows the overlay.

## 6. Verification

- [x] 6.1 Run `cargo xtask ci`, `npm --prefix web test` and `npm --prefix web run e2e`. Verify: all pass.
- [x] 6.2 Run `openspec validate --all --strict`. Verify: it passes.
