## Context

See `proposal.md` for the reason. The audit (`openspec/changes/m7-modes-coach-network/audit.md`) gives the evidence.

Current state:
- `main.rs` binds `127.0.0.1` and tries the ports 8080–8089.
- `security.rs` checks `Origin` and `Host` (FR-NET-009). It allows the loopback names, the Vite dev origins and `OOSST_ALLOWED_ORIGINS`.
- WebSocket `cmd` and `POST /api/v1/session/action` use one command handler (`session_api::command`, FR-NET-002). `welcome.role` is always `owner`. The code `not_allowed` is reserved for M7.
- The hub knows the `client_id` and `client_name` of each socket (`hub_clients.rs`).
- Settings `network.*` and `station.lane_*` exist in the core schema. The station ignores them.
- `welcome.station.id` is `null`. The station has no persistent id.

## Goals / Non-Goals

**Goals:**
- One role check for each command and each REST route, in the station.
- A remote client never gets `owner`, and a remote client without a token gets no data.
- No change to the real-time path (A4). Role checks run in the request handlers.

**Non-Goals:**
- HTTPS (FR-NET-007, M9).
- User accounts or passwords.
- Discovery of other stations (multi-station dashboard).

## Decisions

1. **The peer address decides `owner`.** A client is `owner` only when its socket peer address is loopback and the `Origin` and `Host` checks pass (docs/14 §9, docs/17 §2). A non-loopback peer needs a valid client token. Its role is the role stored with the token. Without a token, a remote client gets only the UI files, `GET /api/v1/info` and the pairing endpoints. All other routes give 401 `unauthorized`.
2. **One permission table.** A static table in the station gives the allowed roles of each command name (docs/17 §3.7) and of each REST route class (read, coach write, owner only). `session_api::command` checks the table for WebSocket `cmd` and for `session/action`. A router layer checks the REST routes. A coach can change settings, except the keys `network.*` and `station.*`, and except the Data endpoints (M8). `welcome.data.permissions` lists the allowed command names, so the UI can hide controls. The UI never is the enforcement.
3. **Pairing state lives in a station module with an injected clock.** The module keeps the open pairings in memory: PIN, one-time token, role, expiry (`network.pairing_ttl_s`) and failures. It also keeps the last attempt time per IP address, bounded and pruned. The station draws PINs and tokens from the OS random source. This is station code, not core code, so A1 does not apply. Tests inject the clock and the random source.
4. **Client tokens are 128-bit random values, stored as SHA-256.** A numbered migration adds `paired_client` (`client_id`, `client_name`, `role`, `token_hash`, `created_utc`, `last_seen_utc`) (A12, docs/16 §4). A slow password hash is not necessary, because the token has 128 random bits. The comparison is constant time. The client keeps the token in localStorage (`oosst.v1.client_token`).
5. **Media GET requests can use a cookie.** An `<img>` or `<audio>` element cannot send an `Authorization` header. Pairing completion also sets the cookie `oosst_token` (`HttpOnly`, `SameSite=Strict`, `Path=/api/v1`). The station accepts the cookie for GET requests only. State-changing requests need the `Bearer` header and pass the `Origin` check. This refines docs/17 §2 step 3.
6. **LAN binding applies at start.** `network.lan_enabled` has `x-apply: restart` (appendix A). With the value true, the station binds `0.0.0.0` with the same port fallback. The `Host` and `Origin` allow-lists add the interface addresses and `<host name>.local` with the bound port. A background task reads the interface list every 10 s and swaps the list atomically, so a DHCP change works without a restart.
7. **Proposed ADR (next free number in docs/15): LAN access and pairing.** It records decisions 1, 2, 4 and 5, the PIN rules (6 digits, 5 failures, 1 attempt per second per IP), and that HTTPS stays optional (Q-NET-1). Task 1.1 writes the ADR text.
8. **Proposed ADR (next free number in docs/15): mDNS, QR and interface libraries.** Candidates: `mdns-sd` (pure Rust mDNS responder), `qrcode` (SVG output on the station), `if-addrs` (interface list) and `sha2`. Each must pass `cargo deny` with the AGPL-3.0 licence of the project (ADR-008). mDNS sends link-local multicast only while the owner turns LAN access on. The ADR records that this is not an outbound connection in the sense of A14 and NFR-SEC-002. Task 1.1 writes the ADR text.
9. **The station gets a persistent id.** The station creates a UUID once and stores it in the library `app_setting` table. `welcome.data.station` gets `id`, `name` (lane name, else host name) and `lane_number`. The mDNS TXT record has the same values.
10. **The lane goes in the session `settings_json` snapshot.** `session.new` copies `station.lane_name` (or the host name) and `station.lane_number` into the snapshot. History reads them from there. No migration is necessary.
11. **The QR code is SVG from the station.** `POST /api/v1/pairing/start` returns `pin`, `qr_payload`, `qr_svg` and `expires_at`. A new `GET /api/v1/network` returns the LAN state, the URLs and a QR SVG of the first URL. The web UI needs no QR library. The QR payload is `http://<host>:<port>/pair#t=<one-time token>`. The fragment does not go to the server or to a log.
12. **Revoke closes the sockets.** `DELETE /api/v1/pairing/clients/{client_id}` deletes the row. The hub sends `error` `revoked` to each socket of that client and closes it.
13. **A paired client gets the signal choice `visual` as its default.** The view-setting default of `live.signals` (from `m7-modes-presets`) depends on the role. An owner uses the schema default `display.signals`. A coach or a viewer uses `visual`. The user can change it on each client.
14. **E2E-11 uses a non-loopback address of the test machine.** A separate Playwright project starts a station with LAN access on, in a temporary library. The owner context opens `http://127.0.0.1:<port>`. The remote context opens `http://<first non-loopback IPv4>:<port>`. If the machine has no such address, the test fails with a clear message. It does not skip. Alternative: a test flag that treats loopback as remote. Rejected: a flag like this can weaken the owner rule in a release build.

## Risks / Trade-offs

- [The CI machine has no non-loopback interface] → The E2E-11 test fails with a clear message. See the open questions.
- [A cookie can leak to a cross-site request] → `SameSite=Strict`, GET only, and the `Origin` check on state-changing requests.
- [mDNS is blocked on some Wi-Fi networks] → The Network page always shows the IP URL and its QR code. mDNS is a Should requirement.
- [Brute force of the PIN] → 5 failures end the pairing, and the rate limit is 1 attempt per second per IP. The pairing lives 5 minutes by default.

## Migration Plan

- One history migration adds `paired_client`. A downgrade loses only the pairings.
- Existing installations keep `network.lan_enabled` false, so nothing changes until the owner turns it on.

## Open Questions

None. Decided on 2026-11-12:

- Decision 5 (cookie for media GET) is accepted by the project owner. Task group 1 records it in docs/17 §2.
- E2E-11 uses a non-loopback IPv4 address. The development machine and the GitHub-hosted runners have one. If no such address exists, the test fails with a clear message.
