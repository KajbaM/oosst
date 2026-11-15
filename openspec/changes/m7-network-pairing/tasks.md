# Tasks

Each numbered group is one pull request of at most about 800 changed lines. Write each test first and make sure that it fails before the implementation. Start after `runtime-and-storage-gaps` is archived. Groups 1 to 5 are in order. Task 10.3 needs `m7-modes-presets` group 7.

## 1. Decisions and documents

- [x] 1.1 Add the two proposed ADRs of design.md (LAN access and pairing; mDNS, QR and interface libraries) to docs/15. Verify: doc review.
- [x] 1.2 Update docs/17 §2 (owner rule, cookie for media GET, token storage), §3.2 (`welcome.data.permissions`, `station.id`, lane), §4.8 (`qr_svg`, `GET /api/v1/network`), docs/14 §9 (LAN hosts) and docs/16 §4 (`paired_client`). Verify: doc review.

## 2. Roles and permissions (FR-NET-003)

- [x] 2.1 Add station tests `fr_net_003_permission_table_matches_docs_17`, `fr_net_003_viewer_cmd_is_not_allowed`, `fr_net_003_viewer_session_action_is_403`, `fr_net_003_coach_cannot_discard`, `fr_net_003_coach_cannot_change_network_or_station_settings` and `fr_net_003_loopback_client_is_owner`. Verify: they fail first.
- [x] 2.2 Add the role to the connection and request context, the permission table, the check in `session_api::command` and the REST route layer, and `welcome.data.role` and `permissions`. Verify: tests 2.1 pass, and the `fr_net_002_cmd_*` tests still pass.

## 3. LAN binding (FR-NET-001)

- [x] 3.1 Add station tests `fr_net_001_default_binds_loopback_only`, `fr_net_001_lan_enabled_binds_all_interfaces`, `fr_net_001_lan_host_names_pass_the_host_check`, `fr_net_001_remote_without_token_gets_401` and `fr_net_003_remote_client_is_never_owner`. Verify: they fail first.
- [x] 3.2 Bind from `network.lan_enabled`. Add the interface list with the 10 s refresh, the LAN host names and the remote-client rule. Add the interface dependency. Verify: tests 3.1 pass and `cargo deny check` passes.

## 4. Pairing endpoints and storage (FR-NET-003)

- [x] 4.1 Add station tests `fr_net_003_pin_pairing_returns_a_token_bound_to_the_role`, `fr_net_003_one_time_token_pairing`, `fr_net_003_request_with_a_role_is_refused`, `fr_net_003_five_wrong_pins_end_the_pairing`, `fr_net_003_one_attempt_per_second_per_ip`, `fr_net_003_pairing_expires_after_the_ttl`, `fr_net_003_token_is_stored_as_a_hash` and `fr_net_003_paired_client_migration`. Verify: they fail first.
- [x] 4.2 Add the `paired_client` migration, the pairing module with the injected clock and random source, `POST /api/v1/pairing/start` (owner, with `qr_svg`) and `POST /api/v1/pairing/complete`. Add the QR and hash dependencies. Verify: tests 4.1 pass and `cargo deny check` passes.

## 5. Token authentication (FR-NET-003)

- [x] 5.1 Add station tests `fr_net_003_bearer_token_gives_the_stored_role`, `fr_net_003_hello_token_gives_the_stored_role`, `fr_net_003_unknown_token_gets_401`, `fr_net_003_cookie_is_accepted_for_get_only` and `fr_net_003_paired_viewer_receives_signal_cues`. Verify: they fail first.
- [x] 5.2 Check the `Bearer` header, the `hello.token` and the media cookie. Update `last_seen_utc`. Verify: tests 5.1 pass.

## 6. Paired clients and revoke (FR-NET-006, FR-UI-004)

- [x] 6.1 Add station tests `fr_net_006_list_paired_clients`, `fr_net_006_revoke_closes_the_sockets_and_refuses_the_token`, `fr_net_006_coach_cannot_manage_pairing` and `fr_ui_004_pairing_events_on_the_log_channel`. Verify: they fail first.
- [x] 6.2 Add `GET` and `DELETE /api/v1/pairing/clients`, the hub close with `error` `revoked`, and the pairing events (paired, ended after 5 failures, revoked) on the `log` channel. Verify: tests 6.1 pass.

## 7. mDNS, station id and network info (FR-NET-004)

- [x] 7.1 Add station tests `fr_net_004_service_record_has_name_port_id_and_lane`, `fr_net_004_no_advertisement_while_local_only`, `fr_net_004_network_info_lists_urls_and_qr` and `fr_net_004_station_id_is_persistent`. Verify: they fail first.
- [x] 7.2 Add the station id, the mDNS service with start and stop, and `GET /api/v1/network`. Add the mDNS dependency. Verify: tests 7.1 pass and `cargo deny check` passes.

## 8. Lane name and number (FR-PAR-019)

- [x] 8.1 Add station tests `fr_par_019_welcome_has_the_lane`, `fr_par_019_default_lane_name_is_the_host_name` and `fr_par_019_session_keeps_the_lane_of_its_start`, and the Playwright test `FR-PAR-019 top bar and History show the lane`. Verify: they fail first.
- [x] 8.2 Use the lane in `welcome`, in mDNS and in the session `settings_json` snapshot. Show it in the top bar and in History. Verify: tests 8.1 pass. Update docs/13 §2 and docs/16 §4.3.

## 9. Network page and pairing page (FR-SET-008)

- [x] 9.1 Add the Playwright tests `FR-SET-008 network page shows LAN, URLs, QR and clients` and `FR-SET-008 add device shows PIN, QR and the remaining time`, and vitest tests for the pairing page form. Verify: they fail first.
- [x] 9.2 Add Settings → Network (LAN and mDNS toggles with the restart notice, URLs and QR, Add device with the role choice, clients with Revoke and latency, no HTTPS control) and the `/pair` page for a remote browser. Verify: tests 9.1 pass. Update docs/13 §7.4.

## 10. Role in the UI (FR-UI-001, FR-UI-004, FR-NET-003)

- [x] 10.1 Add the Playwright tests `FR-UI-001 top bar shows the role badge` and `FR-UI-004 owner sees pairing toasts`, and the vitest test `fr_net_003_controls_follow_welcome_permissions`. Verify: they fail first.
- [x] 10.2 Add the role badge, the pairing toasts, and the hiding of controls and Settings sections from `welcome.data.permissions`. Verify: tests 10.1 pass.
- [x] 10.3 Make `visual` the default signal choice of a coach or viewer client. Verify: the vitest test `fr_net_003_paired_client_default_signal_choice_is_visual` passes. Update docs/12 §3.3 and docs/13 §1.1.

## 11. E2E-11

- [x] 11.1 Add a Playwright project that starts a station with LAN access on in a temporary library, and the test `E2E-11 pair a coach with a PIN; a viewer cannot run commands`. The remote context uses the first non-loopback IPv4 address. Verify: it passes, and it fails with a clear message when no such address exists.

## 12. Verification

- [x] 12.1 Run `cargo xtask ci`, `npm --prefix web test` and `npm --prefix web run e2e`. Verify: all pass, including E2E-02, E2E-03 and E2E-11.
- [x] 12.2 Run `openspec validate --all --strict`. Verify: it passes.
- [ ] 12.3 Manual: turn LAN access on, restart, and pair a real phone over Wi-Fi with the QR code. Check the service with `avahi-browse -r _oosst._tcp`. Revoke the phone and check that it loses access.
