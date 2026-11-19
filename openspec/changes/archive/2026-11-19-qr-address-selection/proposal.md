## Why

On a station with more than one interface, the QR codes can use an address that a remote device cannot reach. On 2026-11-19 the QR code used `172.17.0.1` (`docker0`), and an Android phone on Wi-Fi could not open it. The station sorts the LAN host names as text, and the QR code takes the first IPv4 address of that order.

## What Changes

- The station puts the LAN addresses in a rank order. The address of the interface with the default route comes first. Addresses of virtual interfaces (for example `docker0`, `br-*`, `veth*`, `virbr*`) and link-local addresses come last.
- New setting `network.qr_host` (string or `null`, default `null`, `x-apply: live`). It holds the host that the QR codes use: an IPv4 address or a LAN host name, without the port.
- Both QR codes use the same rule: the URL QR code of `GET /api/v1/network` and the pairing QR code of `POST /api/v1/pairing/start`.
  - When `network.qr_host` is set and the station has that host now, the QR code uses it.
  - Else the QR code uses the first address of the rank order.
- `GET /api/v1/network` adds `addresses` (each URL with its interface and kind), `qr_url`, `qr_host` and `qr_host_available`. `urls` follows the rank order. The change is additive (docs/17 §5).
- Settings → Network shows a "QR code address" selection. It has "Automatic" and each LAN URL. The page shows a note when the selected host is not available now.
- Requirement ids: FR-NET-003 (MODIFIED), FR-SET-008 (MODIFIED).

Out of scope:
- The bind address. The station still binds `0.0.0.0` while LAN access is on (FR-NET-001).
- IPv6 addresses and HTTPS (FR-NET-007).
- A limit on the interfaces that accept a connection.
- Changes to the mDNS advertisement (FR-NET-004).

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `network`: FR-NET-003 adds the rule for the host of the pairing QR code.
- `settings`: FR-SET-008 adds the QR code address selection and the rank order of the URLs.

## Impact

- `crates/oosst-core/src/settings/devices.rs`: new key `network.qr_host` and its validation.
- `crates/oosst-station/src/network.rs`, `security.rs`, `network_api.rs`, `pairing_api.rs`: rank order and QR host rule.
- `web/src/NetworkSettings.tsx`, `web/src/i18n.ts`, `web/src/generated/settings.schema.json`.
- Docs: `oosst-spec/docs/17-api-and-protocol.md` §4.8, `13-ui-ux-specification.md` Network row, `14-system-architecture.md` §9, `appendix-a-configuration-reference.md`, new ADR-016 in `15-technology-decisions.md`.
- M7 acceptance: task 2.4 of `m7-modes-coach-network` waits for this change.
