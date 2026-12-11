# Tasks

## 1. Tests first

- [x] 1.1 Write `web/src/platform.test.ts` (back end names, empty list text, transport names, `platform` of `/api/v1/info`) and the FR-NET-001 tests of `web/src/NetworkSettings.test.ts` (Windows firewall note; no note on Linux or with LAN access off). Verify: they fail before group 2.
- [x] 1.2 Write the Rust unit tests: `nfr_port_001_camera_backend_names_the_platform_adapter`, `fr_net_001_windows_firewall_hint_names_the_program`, `fr_net_001_no_firewall_hint_outside_windows` (`station_platform.rs`), `fr_cap_009_blocked_microphone_names_the_system_setting` (`audio/input.rs`), `fr_net_003_rank_puts_windows_virtual_adapters_last` (`network.rs`), `nfr_inst_005_no_group_check_outside_linux` (`permissions.rs`, not Linux), and the `firewall` and `platform` checks of `fr_net_004_network_info_lists_urls_and_qr` and `fr_cap_011_simulated_devices_give_ground_truth_shots_through_the_pipeline`.

## 2. Station

- [x] 2.1 `station_platform.rs`: `platform` of `GET /api/v1/info` and `firewall` of `GET /api/v1/network`. Verify: `cargo test -p oosst-station station_platform`.
- [x] 2.2 Camera transport `media_foundation` on Windows (`sources.rs`).
- [x] 2.3 Access error of the microphone (`audio/input.rs::open_error`) for the open and the start of the input.
- [x] 2.4 Windows adapter names in `VIRTUAL_PREFIXES` (`network.rs`).

## 3. UI

- [x] 3.1 `platform.ts`; Settings → Camera names the back end; the three Linux strings go out of the catalogue; Settings → Devices names the transport.
- [x] 3.2 Settings → Network shows the firewall note with LAN access on, and links to the Windows install page.
- [x] 3.3 Update `web/e2e/deviceManager.spec.ts` for the transport name. Verify: `npx playwright test e2e/deviceManager.spec.ts`.

## 4. Documentation

- [x] 4.1 docs/13 §7.4, docs/14 §8.2 and §9, docs/17 §4.1 and §4.8.
- [x] 4.2 docs/user: install/windows.md "Allow LAN access", use/coach-view.md, use/diagnostics.md, troubleshooting.md.
- [x] 4.3 `CHANGELOG.md` line under [Unreleased].

## 5. Verification

- [x] 5.1 `openspec validate --all --strict`, `cargo xtask ci`, `cargo xtask web`, the Windows clippy and the touched e2e specs.
- [ ] 5.2 On Windows (VM or hardware): turn on LAN access, check the firewall prompt, the note and the two commands, and connect a second device. Block the microphone in the privacy settings and check the text.

## Task notes

<!-- Results of 5.1 and 5.2. -->

Task 1.1 (2026-12-11): before group 3, `platform.test.ts` failed (no module) and the firewall note test failed (no note).

Task 5.2, first look (2026-12-11, Windows 11 VM, read only): the network of the VM is Public. The test binary `oosst_station-….exe` of an earlier `cargo xtask ci` run has two inbound rules of Windows, Allow, profile Public, with the name of the program. Windows made them when the program first listened on `0.0.0.0` in the SSH session of an administrator. So a new Windows 11 network is Public by default, and an allow rule for private networks only does not apply until the user sets the network to Private. The note and the user guide say this. The prompt for a standard user and the microphone privacy block are not checked yet.

Task 5.1 (2026-12-11): `openspec validate --all --strict`, `cargo xtask web` (327 vitest tests) and the Windows clippy (`x86_64-pc-windows-gnu`) passed. The e2e specs `deviceManager`, `devices`, `network`, `settingsGroups`, `role`, `historyDelete`, `orientation` (19 tests) and `lanPairing` (2 tests) passed. `cargo xtask ci` passed in the third run (with `OOSST_TEST_RETRIES=1`; no test needed the retry). The first two runs failed only in live simulator tests under a host load of 26 to 33 on 22 cores from other builds: `fr_cal_010`, `fr_coach_008`, `fr_par_011`, `fr_data_005` (3 tests), `fr_data_009_replay_emits_the_shots_and_repeats_within_tolerance`, `fr_cap_011` (shot count, after the new `platform` checks) and `e2e_14`. Each passed alone (`fr_cal_010` and `fr_coach_008` 3 of 3).
