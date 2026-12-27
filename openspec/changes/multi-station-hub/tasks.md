# Tasks

## 1. Hub mode and discovery

- [x] 1.1 Write the tests first (FR-HUB-001): `--hub` opens no camera and no audio device, and refuses the session commands of a shooting session. Then add the hub mode. Verify: `cargo xtask ci` passes.
  - Result (2026-12-20): `--hub` selects `StationMode::Hub` (`hub_mode.rs`). The hub starts no capture task, refuses the session and device commands and routes with `not_supported_in_hub_mode` (409 for REST), gives `mode` in `GET /api/v1/info`, and keeps its data in `hub/` (design decisions 6 and 7). The mDNS advertisement of the hub is not changed; task 1.2 decides it.
- [x] 1.2 Write the tests first (FR-HUB-002): two simulated stations on loopback with mDNS are listed with id, name, lane and state, and a station added by address is listed. Then add the discovery. Verify: `cargo xtask ci` passes.
  - Result (2026-12-20): `hub_discovery.rs` has the address check of ADR-023, the pure registry (one entry for each station id, sorted by lane, online or offline with the last time seen) and the mDNS browse of the hub. `hub_client.rs` reads `GET /api/v1/info` of a station with `hyper`. `GET` and `POST /api/v1/hub/stations` list and add the stations (docs/17 §4.9, design decisions 9 to 11). `GET /api/v1/info` now gives `station_id`, `station_name` and `lane_number`. The two-station scenario is a registry test. The test with real mDNS is ignored in CI, because multicast can be blocked; run it by hand on a computer with a LAN interface: `cargo test -p oosst-station fr_hub_002_two_stations_with_real_mdns -- --ignored`. It passed on Linux on 2026-12-20.

## 2. Pairing and relay

- [x] 2.1 Write the tests first (FR-HUB-003): the hub pairs with a station by PIN, keeps the token after a restart, and shows a revoked token as "Not paired". Verify: `cargo xtask ci` passes.
  - Result (2026-12-20): `hub_pairing.rs` has `POST /api/v1/hub/stations/{station_id}/pair`, the token file `hub-tokens.v1.json` (mode 600) and the token check every 15 s with the new station route `GET /api/v1/pairing/me` (design decision 12). `GET /api/v1/hub/stations` gives `paired` for each station. The hub UI shows "Not paired" in task 3.1. Tests: `fr_hub_003_hub_pairs_by_pin_keeps_the_token_and_sees_a_revoke`, `fr_hub_003_pairing_me_checks_the_bearer_token_for_each_peer` and `fr_hub_003_station_mode_refuses_the_pair_route`.
- [x] 2.2 Write the tests first (FR-HUB-004, E2E-02 and E2E-03 for the hub): two browser clients of the hub get identical aim streams of a lane, and a reconnect has no gap or an explicit `gap`. Then add the relay. Verify: `cargo xtask ci` and the e2e suite pass.
  - Result (2026-12-20): `hub_relay.rs` serves `GET /api/v1/hub/stations/{station_id}/ws` (docs/17 §4.9, design decision 13). Tests over real sockets: `e2e_02_fr_hub_004_two_hub_clients_receive_identical_aim_sequences`, `e2e_03_fr_hub_004_reconnect_through_the_hub_resumes_without_missing_samples`, `fr_hub_004_lost_station_connection_closes_the_browser_socket`, `fr_hub_004_relay_needs_a_listed_and_paired_station` and the unit test `fr_hub_004_relay_swaps_the_hello_token_and_refuses_commands`. The browser tests of the hub grid come with the hub UI in task 3.1. `cargo xtask ci` passes. The e2e suite: 195 passed; `FR-CAP-005 opens dynamic camera settings` failed on the development laptop with its two integrated cameras also on `main` before this change (no camera in CI).

## 3. Hub UI

- [x] 3.1 Add the hub view: a grid of the lanes with the live target, the score, the phase, the connection state and the round-trip time (FR-HUB-004). All strings go through the i18n catalogue. Verify: vitest and a Playwright test with 4 simulated stations pass.
  - Result (2026-12-20): `web/src/hub/` has the hub view (docs/13 §5.4): `hubModel.ts` with the lane state, `HubView.tsx` with the grid, the add form, the PIN form and the tiles. `main.tsx` selects the view from `mode` of `GET /api/v1/info`. All strings are `hub.*` keys of the i18n catalogue. Tests: `web/src/hub/hubModel.test.ts` (vitest) and `web/e2e/hub.spec.ts` with 4 simulated stations: 3 lanes paired over REST, 1 lane paired with the PIN form, live target, phase, score and round-trip time on each tile, and "Connection lost" with the time of the last data when one station stops.

## 4. Range commands, results and collection

- [x] 4.1 Write the tests first (FR-HUB-005): a start on 4 lanes starts each session within 100 ms of the same station time, and a lane that refuses the command is shown with the reason. Then add the range commands. Verify: `cargo xtask ci` and the e2e suite pass.
  - Progress (2026-12-20): `hub_range.rs` serves `POST /api/v1/hub/range/command` (docs/17 §4.9, design decision 14). Tests: `fr_hub_005_range_start_reaches_4_lanes_within_100_ms` (4 lanes get `session.new` and `session.start`, `spread_us` < 100 ms, each lane in the preparation), `fr_hub_005_a_lane_that_refuses_is_shown_with_the_reason`, `fr_hub_005_range_command_checks_the_body_and_the_mode` and two unit tests. The range bar of the hub view comes next.
  - Result (2026-12-20): the range bar of the hub view (docs/13 §5.4, `web/src/hub/RangeBar.tsx`, `rangeModel.ts`) selects the lanes, sends the six commands and shows the refusal of each lane on its tile. Tests: `web/src/hub/rangeModel.test.ts` (vitest) and the range steps of `web/e2e/hub.spec.ts`: End, New session with `issf_10m_ap_qualification` and Start on 4 lanes, each tile in "Preparation & sighting", and a second Start that each lane refuses with the reason on its tile.
- [x] 4.2 Add the results board (FR-HUB-006) and the collection of `.oosst` files (FR-HUB-007), with tests first. Verify: `cargo xtask ci`, vitest and the e2e suite pass.
  - Progress (2026-12-20): the results board (FR-HUB-006, docs/13 §5.4): `web/src/hub/boardModel.ts` and `ResultsBoard.tsx`, and the new snapshot field `shooter_name` (docs/17 §4.4). Tests: `web/src/hub/boardModel.test.ts`, `fr_ses_001_fr_hub_006_new_session_takes_all_overrides` and the board steps of `web/e2e/hub.spec.ts` (a total within 1.5 s of the score on a tile). The collection of FR-HUB-007 is open.
  - Result (2026-12-20): `hub_collect.rs` collects the finished sessions (FR-HUB-007, docs/17 §4.9, design decision 15), and the hub view has a History button (docs/13 §5.4). Tests: `fr_hub_007_hub_collects_a_finished_session_of_a_paired_station` (a station process and a hub process: same shots on the hub, the station keeps its copy), the unit test `fr_hub_007_collects_only_finished_sessions` and the collection steps of `web/e2e/hub.spec.ts` (the 4 ended sessions open in the History of the hub).

## 5. Documents

- [x] 5.1 Update `docs/design/14` §7 (topology C), `docs/design/17` (the hub as a client), `docs/design/13` (the hub view) and `docs/user/`. Verify: `cargo xtask links` passes.
  - Result (2026-12-20): docs/14 §7 topology C, docs/17 §4.9 (relay, range commands, collection), docs/13 §5.4 (hub view) and the user page `docs/user/use/range-hub.md`, linked from the user guide index. The hub view has a Settings button with the Network section (docs/13 §5.4), so LAN access and mDNS of the hub can be turned on; the e2e test checks it.
- [x] 5.2 Add Q-HUB-1 to Q-HUB-3 to `docs/design/21`, and the milestone that the owner chooses to `docs/design/20`. Verify: `openspec validate --all --strict` passes.
  - Done 2026-12-19. The project owner chose the order: the Raspberry Pi station before the multi-station hub, and both before M10. The hub is M9.2 in docs/20. The multi-station dashboard of M12 moved to M9.2.

## 5a. Corrections from the review of 2026-12-23

- [x] 5a.1 Do not show a lane as connected before the station answers, and keep a revoke on one lane away from the browser pairing (FR-HUB-003, FR-HUB-004). Verify: the station tests pass.
  - Result (2026-12-23): the relay connects to the station before the upgrade, and it does not forward `error` `revoked`. Tests: `fr_hub_004_no_browser_socket_without_a_station_connection` and `fr_hub_003_a_revoke_of_the_hub_on_a_lane_does_not_reach_the_browser`.
- [x] 5a.2 Check the station id at the address before the hub sends a PIN, a token or a command, and find a manual station again (FR-HUB-002, FR-HUB-003, FR-HUB-005). Verify: the station tests pass.
  - Result (2026-12-23): `hub_identity.rs` (docs/17 §4.9). Tests: `fr_hub_005_a_command_does_not_go_to_another_station_at_the_address`, `fr_hub_002_station_added_by_address` and `fr_hub_002_two_stations_with_one_id_are_refused`.
- [x] 5a.3 Do not show old data as current data in the tiles and on the board, and show the custom target of a lane (FR-HUB-004, FR-HUB-006). Verify: the station and the web tests pass.
  - Result (2026-12-23): new target route of the hub (docs/17 §4.9). Tests: `fr_hub_004_the_target_of_a_lane_comes_from_its_station`, `hubModel.test.ts` and `boardModel.test.ts`.
- [x] 5a.4 Collect a session again after a change on the station, keep a copy that the user changed or deleted on the hub, and show a collection that fails (FR-HUB-007). Verify: the station tests pass.
  - Result (2026-12-23): collection journal in the library (docs/16 §4.5, docs/17 §4.9). Tests: `hub_collect.rs`, `fr_hub_007_the_journal_decides_what_the_hub_collects` and `fr_hub_007_a_session_that_fails_waits_longer_each_time`.
- [x] 5a.5 Remove a station from the list with its address and its token (FR-HUB-002). Verify: `fr_hub_002_a_removed_station_does_not_come_back` and `web/e2e/hub.spec.ts` pass.
- [x] 5a.6 Show the sighter mark on the target of a tile (FR-LIVE-010), and let the scores of the results board follow the switch Decimal | Integer (FR-SCO-010). Verify: `boardModel.test.ts`, `hubModel.test.ts` and `web/e2e/hub.spec.ts` pass.

## 6. Close

- [ ] 6.1 Run the full gates and a range test with 3 Raspberry Pi stations and 1 hub. Verify: all pass. Archive the change, then delete its archive folder.
  - Progress (2026-12-24): a range test with 1 hub and 2 simulated lanes on a Linux computer, and 1 simulated lane on a Raspberry Pi 4 in the same network. All 9 sessions of 3 range commands ran on the 3 lanes. The spread of the start was 21 ms and 22 ms (limit 100 ms). A block of the network traffic of the Raspberry Pi for 43 s showed the lane as not connected, a range command in this time named the lane that did not answer, and the lane came back by itself. A test with 3 Raspberry Pi stations with cameras is open.
