# Tasks

Each numbered group is one pull request of at most about 800 changed lines. Groups are independent.

## 1. WebSocket commands and perf channel (FR-NET-002, FR-NET-005)

- [x] 1.1 Add tests `fr_net_002_cmd_*` for a known command, an unknown command and a command error. Verify: they fail first.
- [x] 1.2 Route `cmd` through the same command handler as REST. Verify: tests 1.1 pass. Update `docs/17` §3.
- [x] 1.3 Add the `perf` channel with the docs/17 fields at 1 Hz. Verify: `fr_net_005_station_perf_channel` and the footer reads it.

## 2. Streams and shot record (FR-DATA-003, FR-SHOT-008)

- [x] 2.1 Write `audio.env.v1` at 500 Hz and `sys.perf.v1` in chunks of at most 1 s, outside the audio callback. Verify: `fr_data_003_audio_env_and_perf_streams_round_trip`.
- [x] 2.2 Store bracketing seqs and weight in the shot interpolation record. Verify: `fr_shot_008_interpolation_record_is_persisted`.

## 3. Excluded shots (FR-SES-005)

- [ ] 3.1 Add the core event to exclude and include a shot, with audit. Verify: `fr_ses_005_excluded_status_is_produced`.
- [ ] 3.2 Add the exclude action to the shot list and the shot table. Verify: Playwright test.

## 4. Source adapter (FR-EXT-002)

- [ ] 4.1 Define the source-adapter interface per docs/18 §2 with discover, status, controls and stream descriptors. Verify: compile and a simulator adapter test.
- [ ] 4.2 Move the camera, audio and simulator sources to the interface. Verify: `fr_ext_002_one_source_adapter_interface` and all device tests pass.

## 5. Settings defaults (NFR-MAIN-003)

- [ ] 5.1 Replace the display, analysis and camera structs that define their own defaults with the core settings types. Verify: `nfr_main_003_defaults_defined_once` checks that no duplicate default literal exists.

## 6. Tray indicator (NFR-INST-002)

- [ ] 6.1 Add an ADR for the tray library in `docs/15`. Verify: doc review.
- [ ] 6.2 Add the tray icon with state, Open UI and Quit. Verify: manual check on Linux and a unit test for the menu model.

## 7. Verification

- [ ] 7.1 Run `cargo xtask ci`, `npm --prefix web test` and `npm --prefix web run e2e`. Verify: all pass.
- [ ] 7.2 Run `openspec validate --all --strict`. Verify: it passes.
