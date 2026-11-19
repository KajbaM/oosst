# Tasks

## 1. Setting `network.qr_host` (FR-SET-008)

- [x] 1.1 Add the core tests `fr_set_008_qr_host_defaults_to_null`, `fr_set_008_qr_host_accepts_ipv4_and_host_name` and `fr_set_008_qr_host_refuses_port_and_bad_name`. Verify: they fail first.
- [x] 1.2 Add `network.qr_host` (`Option<String>`, default `null`, `x-apply: live`) and its validation to `NetworkSettings`. Run `cargo xtask schema`. Add the row to appendix A, with the downgrade note of design.md "Migration Plan" when it applies. Verify: tests 1.1 pass and the `xtask ci` schema check passes.

## 2. Rank order and QR host rule (FR-NET-003, FR-SET-008)

- [x] 2.1 Add the station unit tests `fr_net_003_rank_puts_default_route_first`, `fr_net_003_rank_puts_virtual_and_link_local_last` and `fr_net_003_rank_without_route_table_uses_prefixes`. Use a fake interface list and fake `/proc/net/route` text. Verify: they fail first.
- [x] 2.2 Add the rank function and the `LanAddress` list (design D1, D2). Keep the interface name of each address. Pass the ordered list to `Policy`. Verify: tests 2.1 pass, and the existing `fr_net_001_*` tests pass.
- [x] 2.3 Add the station tests `fr_net_003_pairing_qr_uses_selected_host`, `fr_net_003_pairing_qr_ignores_missing_selected_host` and `fr_set_008_network_info_lists_addresses_and_qr_url`. Verify: they fail first.
- [x] 2.4 Use the QR host rule (design D4) in `pairing_api::start` and `network_api::info`. Add `addresses`, `qr_url`, `qr_host` and `qr_host_available` to `GET /api/v1/network`. Verify: tests 2.3 pass, and the existing `fr_net_003_*` and `fr_set_008_*` tests pass.

## 3. Web UI (FR-SET-008)

- [x] 3.1 Add Vitest tests to `NetworkSettings`: the selection lists "Automatic" and each address with its interface, a change sends the patch `network.qr_host`, and the note shows when `qr_host_available` is false. Verify: they fail first.
- [x] 3.2 Add the "QR code address" selection and the note (design D5). Put the strings in `i18n.ts`. Verify: tests 3.1 and `settingsCoverage.test.ts` pass.
- [x] 3.3 Add the Playwright test `FR-SET-008 QR code address selection changes the URL QR code and the pairing QR code` to `web/e2e/lanPairing.spec.ts`. Verify: it passes, and E2E-11 still passes.

## 4. Docs

- [x] 4.1 Update `oosst-spec/docs/17-api-and-protocol.md` §4.8 (QR host rule, new `GET /api/v1/network` fields, rank order), `13-ui-ux-specification.md` Network row, `14-system-architecture.md` §9, and add ADR-016 to `15-technology-decisions.md`. Verify: each statement agrees with the code.

## 5. Verification

- [x] 5.1 Run `cargo xtask ci`, `npm --prefix web test`, `npm --prefix web run e2e` and `openspec validate --all --strict`. Verify: all pass.
- [x] 5.2 Manual: on the station with `docker0`, turn LAN access on. Check that the QR code shows the Wi-Fi address with "Automatic". Scan the pairing QR code with the Android phone. Verify: the phone opens `/pair` and pairs. Record the result in this change.
  - Result (2026-11-19, branch `qr-address-selection`): the user reports a pass. The Android phone (Chrome, Wi-Fi) scanned the pairing QR code, opened `/pair` and paired.

## Workflow follow-up

- Archive this change. Then continue task 2.4 of `m7-modes-coach-network`.
