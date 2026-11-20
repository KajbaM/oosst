## Why

The station binds to `127.0.0.1` only, and every client is `owner`. A coach on a tablet cannot connect, and the station cannot limit a viewer to viewing. The `network.lan_enabled` setting exists, but the station ignores it (A10). E2E-11 and the manual tablet test of the M7 acceptance need LAN access, pairing and roles. See `openspec/changes/m7-modes-coach-network/audit.md`.

## What Changes

- Bind to `0.0.0.0` when `network.lan_enabled` is true. Keep `127.0.0.1` as the default (FR-NET-001).
- Add the roles `owner`, `coach` and `viewer`. Check the role of each command and REST call, and refuse with `not_allowed` (FR-NET-003, docs/17 §2, §3.7).
- Add pairing with a 6-digit PIN or a QR code with a one-time token. The owner chooses the role. Add the attempt limit and the rate limit (FR-NET-003).
- Add the list of paired clients and revoke (FR-NET-006).
- Advertise `_oosst._tcp` over mDNS while LAN access is on. Show the LAN URL and a QR code (FR-NET-004).
- Add the Network page in Settings (FR-SET-008).
- Use the lane name and number: show them in the UI, send them in `welcome` and mDNS, and store them with each session (FR-PAR-019).
- Show the role badge in the top bar (FR-UI-001) and pairing toasts (FR-UI-004). `openspec/GAPS.md` moved these two items to M7.
- Give a paired client the signal choice `visual` as its default (docs/12 §3.3: signals play on the shooter display).
- Add the E2E-11 browser test.

Requirement ids: FR-NET-001, FR-NET-003, FR-NET-004, FR-NET-006, FR-SET-008, FR-PAR-019, FR-UI-001, FR-UI-004.

Out of scope:
- Optional self-signed HTTPS (FR-NET-007). It stays in `m9-hardening-release`. The Network page shows no HTTPS control until then (A11).
- The WebSocket `cmd` protocol (FR-NET-002). It is done in `runtime-and-storage-gaps`. This change only adds the role check in front of it.
- Signal scheduling and synchronisation (FR-MOD-004). It is in `m7-modes-presets`.
- The Coach view and its panels. They are in `m7-coach-view`.
- The multi-station dashboard (topology C, docs/14 §7). It stays after v1.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `network`: FR-NET-001, FR-NET-003, FR-NET-004, FR-NET-006 (ADDED; moved from `m7-modes-coach-network`).
- `settings`: FR-SET-008 (ADDED; moved).
- `analysis-parity`: FR-PAR-019 (ADDED; moved from the coach split, see design).
- `ui-general`: FR-UI-001, FR-UI-004 (MODIFIED; role badge and pairing toasts).

## Impact

- `crates/oosst-station/src`: `main.rs` (bind), `security.rs` (LAN hosts, owner rule), new `pairing` module, `ws.rs` (hello token, role, permissions), REST middleware (bearer token), history migration (`paired_client` table), mDNS service, `session_api.rs` (role check), session row (`settings_json` lane).
- New dependencies: an mDNS library, a QR encoder, a SHA-256 hash and a network-interface list. ADR in docs/15.
- `web/src`: Network page, pairing page for a remote browser, role badge, toasts, permission-based controls.
- `oosst-spec/docs`: 13 §2, §7.4; 14 §9; 15 (ADRs); 16 §4; 17 §1, §2, §3.2, §3.9, §4.8; appendix A.
- Can start after `runtime-and-storage-gaps` is archived. Independent of `m7-modes-presets` and `m7-coach-view`, except the last task of group 9.
