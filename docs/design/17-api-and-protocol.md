# 17 — API and Protocol

This document specifies how UI clients talk to the station (engine): a REST API for resources and a WebSocket protocol for live data and commands. Any number of clients may connect at once: the shooter screen, a coach tablet, or extra viewers.

The protocol guarantees **ordered, loss-aware delivery** of live data to **each client independently**. This fixes the earlier defect where clients drained a shared buffer (`02-legacy-analysis-and-lessons.md` §3.3).

---

## 1. Transport and endpoints

| Item | Value |
|---|---|
| Base URL | `http://<host>:<port>/`. Default port 8080; on conflict the station tries 8081–8089 and shows the actual URL. |
| Static UI | `/` (single-page app; deep links such as `/live`, `/coach`, `/preview`, `/replay/<session>` fall back to `index.html`). Scripts, styles and the WASM core have `Content-Encoding: gzip` for a client that accepts it. Files in `/assets/` have a hash in the name and stay in the browser cache (`immutable`). Each other file has `Cache-Control: no-cache` and an `ETag`; the answer to a known tag is 304 (NFR-PERF-012). |
| REST | `/api/v1/...`, JSON (`application/json`, UTF-8) |
| WebSocket | `/api/v1/ws` |
| Binding | Default `127.0.0.1` (local only). **LAN access** is enabled in Settings → Station → Network, which binds `0.0.0.0` and enables pairing. |
| Discovery | Optional mDNS/DNS-SD `_oosst._tcp`, with the station name. The UI shows the LAN URL and a QR code for coach devices. |

mDNS advertisement (station, 2026-11-15, FR-NET-004, ADR-013):
- The station advertises only when `network.lan_enabled` and `network.mdns` are both true at start. Else it opens no mDNS socket and sends no mDNS packet. Both settings apply after a restart.
- The instance name is the station name (§3.2), cut to 63 bytes. The host is `<first label of the host name>.local`. The port is the bound port.
- The TXT record has `id` (the station id, when the library has one), `lane` (`station.lane_name`, only when set), `lane_number`, `path` (`/`), `protocol` (`oosst.v1`) and `version` (the station version). *Refined 2026-11-15 (FR-PAR-019):* The lane settings apply live. While the station advertises, it announces the new record after each change of the lane settings (§3.2). A new lane name is a new instance name, so the station first withdraws the old instance (goodbye packets).
- The responder announces the IPv4 addresses of the interfaces, without loopback, because the station binds IPv4 only. It reads the interface list every 10 s and updates the addresses.
- A host name that is not valid for mDNS, or a responder failure, does not stop the station. The station logs it, and `GET /api/v1/network` shows it (§4.8). The IP URLs still work.
- At shutdown the station withdraws the record (goodbye packets) and stops the responder.

Hub discovery (2026-12-20, FR-HUB-002, ADR-023, `multi-station-hub` task 1.2):
- The hub (`--hub`, FR-HUB-001) does not advertise `_oosst._tcp`. Thus a hub does not list itself or another hub. `GET /api/v1/network` of the hub gives `mdns_state` `{state: "off", reason: "hub_mode"}`.
- The hub browses `_oosst._tcp` only while `network.lan_enabled` and `network.mdns` were both true at start, as the responder of a station. It uses IPv4 interfaces without loopback. A station never browses.
- The hub reads `id`, `lane_number` and the instance name of each record. It ignores a record without `id` or with a wrong `lane_number`, logs it and counts it in `discovery.ignored_records` (§4.9).
- The hub keeps one entry for each station id. A new address of a known station replaces the old address. When mDNS removes the instance (goodbye or end of the TTL), the entry stays as `offline` with the last time seen.
- Each address of a record must be a loopback, private (RFC 1918, `fc00::/7`) or link-local (`169.254.0.0/16`, `fe80::/10`) address, also in the IPv4-mapped IPv6 form. The hub uses the first local address (IPv4 before IPv6). It refuses each other address, logs it and counts it in `security.rejected_hub_address` of the diagnostics.
- The user can add a station by its address (§4.9), for example when mDNS is blocked.

## 2. Clients, roles and pairing

| Role | Who | Rights |
|---|---|---|
| `owner` | A client whose socket peer address is loopback **and whose `Origin` and `Host` pass the checks in `14` §9**. Never granted to remote clients, except the one owner claim of a `--headless` station (below). | Everything |
| `coach` | Paired LAN client | Session control, calibration nudges, notes, undo, settings **except** the groups `network`, `station` and `storage` |
| `viewer` | Paired LAN client, read-only | Live and replay viewing only |

Role of a connection (ADR-012). *Refined 2026-11-13.*
- The station decides the role from the socket peer address. It never reads `X-Forwarded-For`, `Forwarded` or another header for this decision. An IPv4-mapped IPv6 loopback address (`::ffff:127.0.0.1`) is loopback.
- A non-loopback peer needs a valid client token. Its role is the role stored with the token.
- A non-loopback peer without a valid token gets only the `public` routes (§4.10): the UI files, `GET /api/v1/info`, the `/api/v1/about` routes and some pairing routes (§4.8). Each other route gives 401 `{"error":{"code":"unauthorized",…}}`.

Permission table (FR-NET-003). *Added 2026-11-13.*
- One static table in the station gives the allowed roles of each command (§3.7) and of each REST route. The WebSocket `cmd`, `POST /api/v1/session` and `POST /api/v1/session/action` use the same command rows.
- A REST route has one of these classes. §4.10 has the class of each route:
  - `public`: no role is necessary.
  - `read`: each role. These are most `GET` routes, and the WebSocket upgrade.
  - `coach`: `owner` and `coach`, for example the changes of a session, of the settings and of the library resources. The camera detection and control reads are also in this class, because they can open the camera or apply its controls.
  - `owner`: `owner` only, for example the camera selection, the calibration wizard, the pairing management, the library data, the session delete and the sensor selection.
- A command or a route without a table entry is refused for `coach` and `viewer`. An `owner` gets the normal answer, for example `unknown_command`.
- A refused `cmd` gets `ack` with `ok: false` and `error.code: "not_allowed"`. A refused REST request gets 403 `{"error":{"code":"not_allowed",…}}`.
- A `coach` gets 403 `not_allowed` for `PATCH /api/v1/settings/app` when the patch has the key `network`, `station` or `storage` (*`storage` added 2026-12-25*). The Settings page of a coach does not show these fields. The Data endpoints are `owner` routes. *(2026-11-21, FR-SET-009)* `GET /api/v1/data` gives `{library_path, size_bytes, free_bytes, sessions, backups: [{name, kind, utc, size_bytes}], keep_automatic}`; `POST /api/v1/data/backup` writes a manual backup; `DELETE /api/v1/data/backups/{name}` deletes one backup, also during a session (404 for an unknown name); `POST /api/v1/data/restore` `{name}` restores one (404 for an unknown name, 409 `damaged_backup` for a damaged file); `POST /api/v1/data/delete-sessions` `{confirm: "DELETE"}` deletes every stored session (400 without the word). Restore and delete give 409 `conflict` while a session is created, running or paused.
- The UI hides controls from `welcome.data.permissions` (§3.2). The UI is never the enforcement.
- *Added 2026-11-25.* `GET /api/v1/about` (public) answers `{name, version, core_version, library_schema, build_profile, license, repository, third_party_available}`; `GET /api/v1/about/license` and `/about/third-party` give the licence texts as plain text (FR-SET-010). `GET /api/v1/diagnostics/bundle` (owner) is a JSON download with the diagnostics, the about data and the settings (FR-DATA-008). *Added 2026-12-24:* its key `log` has the last lines of the log files, the oldest line first (512 KB at most), and `station.log` of the diagnostics is `{file, bytes, lost_lines, error}` (FR-DATA-010).
- *Added 2026-12-29 (FR-DATA-011).* `POST /api/v1/diagnostics/camera-images` (owner) starts a recording of the camera images and answers 202. It answers 409 `conflict` when the camera does not run or when a recording runs. `GET` answers `{state, duration_s}` with `state` `none`, `recording`, `ready` (also `recorded_s`, `frames`, `dropped_frames`, `size_limit`, `file_bytes`) or `failed` (also `message`). `DELETE` deletes the file (204). `GET …/camera-images/file` gives the file, 404 without one. The hub refuses `POST` and `DELETE`.
- *Added 2026-11-25.* `GET /api/v1/history/sessions/{id}/export.oosst` leaves out the streams of physiology kinds (`hr.bpm.v1`, `hr.rr.v1`, `ecg.v1`, `resp.v1`, `resp.rate.v1`; the `physiology` tag of the stream registry) unless the query has `include_physiology=true` (NFR-SEC-006). *Added 2026-12-25 (FR-SEN-040):* only the role `owner` can use `include_physiology=true`; another role gets 403 `not_allowed`.
- *Added 2026-11-24.* `GET /api/v1/readiness?target_id=…` is a `read` route (FR-PRO-003, FR-CAL-016). It answers `{camera, microphone, calibration, disk}`; each item has `status` `ok`, `warn` or `fail` and its facts (`docs/21` §8). The camera item has `rate_high` (FR-CAP-012, *2026-12-20*): the camera delivers more frames than the mode requests, which makes the item `warn`. The camera item has `mode_fallback` (FR-CAP-002, *2026-12-23*): `{saved, used}` with the text of both modes while the camera does not have its saved mode and uses another one, which makes the item `warn`, else `null`. The camera and the microphone item have `error` (*2026-12-23*): the reason why a connected device gives no data, for example a privacy setting of Windows, or `null`. The microphone item has `name` (FR-CAP-014, *2026-12-30*): the microphone that gives the sound, or `null` before the first capture. The camera item has `present` (*2026-12-25*): `false` when the selected camera is not connected, also when no capture runs, which makes the item `fail`. A microphone with an `error` is `fail`. The microphone item also has `running`, `present` and `stopped_by_user`; an idle microphone that is connected is `ok`, because a camera session opens it (FR-CAP-009). `calibration.warnings` is a list of `{kind}` with `missing`, `old` (with `age_days`), `target_changed`, `scale_missing`, `target_size` or `scale_not_locked`. `scale_missing` (the camera has no scale for the target at its image size) and `target_size` (the black of the target changed after the scale lock) make the item `fail` (*2026-12-27*). `calibration.simulated` is `true` when the simulated camera uses the calibration of its scenario (*2026-12-30*): the item is then `ok`, and `age_days` is `null`. Without `target_id` the answer is 400 `invalid_args`.
- *Added 2026-11-15.* `GET /api/v1/diagnostics` is a `read` route. Only the owner sees who is connected. For a `coach` or a `viewer`, the station sets `client_id` and `client_name` of each socket in `stream.hub.clients` to `null`. The counters and the `client.perf` values stay.

Pairing (FR-NET-003):
1. The owner presses "Add device" and **chooses the role** (`coach` or `viewer`). The station shows a 6-digit PIN and a QR code containing the URL plus a one-time token. Both are valid for `network.pairing_ttl_s` (default 5 minutes) and bound to that role.
2. The remote browser opens the URL and enters the PIN, or scans the QR code. The station issues a **client token** bound to the role chosen by the owner. **The remote client cannot choose its role.** A pairing request that names a role gets 400 `invalid_args`.
   - After 5 failed PIN attempts the pairing is invalidated.
   - PIN attempts are rate-limited to 1 per second per IP address. An attempt within 1 s of the last attempt from the same address gets 429 without a PIN check.
3. The client stores the token in localStorage (`oosst.v1.client_token`). It sends the token in the WebSocket `hello` (`data.token`), and for REST calls in the standard HTTP `Authorization` header using the `Bearer` scheme.
   - *Refined 2026-11-13 (ADR-012).* An `<img>` or `<audio>` element cannot send an `Authorization` header. Pairing completion therefore also sets the cookie `oosst_token_<port>` (`HttpOnly`, `SameSite=Strict`, `Path=/api/v1`). The station accepts the cookie for `GET` requests only. A state-changing request needs the `Bearer` header and must pass the `Origin` check (`14` §9).
   - *Refined 2026-11-15.* The cookie has `Max-Age=31536000` (1 year). Thus the browser keeps the cookie after a restart, and media requests continue to work. Revoke refuses the cookie at once, because the station deletes the token hash (§4.8). *Added 2026-12-31 (FR-NET-015):* `GET /api/v1/pairing/me` sets the cookie again. A page whose WebSocket is refused calls this route, so a browser stays paired after the end of the cookie.
4. The owner can list and revoke paired clients. Revoke deletes the token hash and closes the open sockets of that client with `error` `revoked`. The next request with that token gets 401 `unauthorized` with `details` `{"reason": "revoked"}`. The station keeps the hashes of the last 64 revoked tokens in memory for this reason, until it stops. *Added 2026-12-23.* A revoke also ends the responses without an end: the relay socket of a hub (§4.12, `error` `revoked`) and the camera preview.

Owner claim of a headless station (FR-NET-003, Q-PI-4). *Added 2026-12-20 (change `raspberry-pi-station`).* A station without a screen, for example a Raspberry Pi, has no loopback browser. So nobody can be the owner by the loopback rule.
- `oosst-station --headless` means `--no-open --no-tray`, plus the first-start provisioning and the owner claim. The systemd unit `oosst.service` of the `.deb` uses it.
- First start: when no settings file exists, the station stores `network.lan_enabled = true` and `network.mdns = true` as normal stored settings. A later start does not change them, so the owner can turn LAN access off in the UI. The station logs the provisioning.
- First-start file (NFR-INST-010, *added 2026-12-22*): `--firstboot <FILE.toml>` (only with `--headless`) names a TOML file with the optional keys `lane_number` (integer) and `lane_name` (string). The first start stores them as `station.lane_number` and `station.lane_name`. A later start does not read the file, so the values of the UI stay. A file with an unknown key, a wrong type or a value out of range is refused as a whole: the station logs the error and starts with LAN access and the default lane. `station.first_boot` of `GET /api/v1/diagnostics` shows `status` (`no_file`, `missing`, `applied`, `refused` with `error`, or `not_first_start`), and null without `--headless`. The unit `oosst.service` uses `/boot/firmware/oosst-firstboot.toml`.
- Claim window: for `network.owner_claim_minutes` after the start (default 30, 0 = no claim), while no client token with the role `owner` exists, one LAN client can claim the role `owner` with `POST /api/v1/pairing/claim` (§4.8). The client gets a client token with the role `owner`. The token store, the hash, the cookie, the list and the revoke are the same as for a paired client.
- After one owner token exists, the claim is closed until the owner revokes that token. A restart opens the window again only while no owner token exists.
- A station without `--headless` never opens the claim and refuses a stored owner token: the owner is only the loopback client.
- Reset: stop the station, then run `oosst-station reset-owner` as the station user. The command deletes each owner client of the library, prints the count and exits. The next `--headless` start opens the claim window again.
- The attempt limit of the PIN applies to the claim. The station logs each claim and each refused claim, and counts them in `security.owner_claims` and `security.owner_claims_refused` of `GET /api/v1/diagnostics` (A10). A claim sends `pairing.paired` with `role` `owner`.

Token storage (ADR-012). The client token is 128 random bits from the OS random source. The station stores only its SHA-256 hash in the table `paired_client` (`16` §4.5) and compares hashes in constant time. A slow password hash is not necessary, because the token has 128 random bits.

Every client has a `client_id` (UUID, generated by the client, persisted in localStorage) and a user-editable `client_name` (for example "Coach iPad").

Client token check (station, 2026-11-15, FR-NET-003, FR-NET-006):
- A loopback peer is `owner`. The station does not read its token.
- For another peer, the station reads the `Authorization` header first. Only the `Bearer` scheme is accepted (the scheme name is not case sensitive). A request with an `Authorization` header never uses the cookie, so a wrong header gets 401.
- Without an `Authorization` header, a `GET` or `HEAD` request can use the token cookie. *Changed 2026-12-29 (FR-NET-015):* the name of the cookie has the port of the station, for example `oosst_token_8080`. A browser sends a cookie to all ports of a host, so a station and a hub on one computer need two names. The station reads its own cookie first, then the cookie `oosst_token` of a client that paired before this change. Each other method needs the `Bearer` header.
- An unknown, revoked or malformed token gives no role. The public routes stay open; each other route gives 401 `unauthorized`.
- A token never gives `owner`. A stored role other than `coach` or `viewer` is refused. *Exception (2026-12-20, Q-PI-4):* on a `--headless` station, the token of the owner claim gives `owner`.
- The WebSocket upgrade is a `GET` request. A remote upgrade needs the `Bearer` header or the cookie, else it gets 401. A browser sends the cookie with the upgrade. When `hello.data.token` is present, it must be the same token as the token of the upgrade, else the station sends `error` `unauthorized` and closes the socket. *(Refined 2026-11-15: the station compares the token hashes, not only the `client_id`.)*
- The station keeps the paired clients in memory. It reads `paired_client` once at start and changes the memory together with the table on pairing and revoke. A request does not read the library.
- Each use of a token sets `last_seen_utc` in memory. The station writes it to the library through the history writer at most once per minute for each client. The request does not wait for the write.
- A new pairing of a known `client_id` replaces its token and closes the open sockets of the old token with `error` `revoked`. *Exception (2026-12-25, FR-NET-012):* the `client_id` of an owner client is refused, because the station would then have no owner, and another device could claim it.
- After the station registers a socket in the hub, it checks again that the token hash of the upgrade is the current token hash of the client. If not, it sends `error` `revoked` and closes the socket. Thus a socket of an old token also closes when a revoke or a new pairing comes between the upgrade and the `hello`. *(Added 2026-11-15.)*

## 3. WebSocket protocol `oosst.v1`

### 3.1 Framing
- **Text frames** carry JSON messages.
- **Binary frames** carry high-rate data. The first byte is the channel code (§3.5).
- Every JSON message has the shape:
```json
{ "type": "string", "id": "optional request id", "ch": "channel", "seq": 123, "t_us": 456789, "data": { } }
```
- `seq` is a **per-channel**, monotonically increasing u64 counter, assigned by the server. Clients detect gaps by seeing a jump in `seq`.
- A message of a client has at most 256 KiB. The station closes the connection of a longer message (*2026-12-25*, NFR-REL-016).
- A client can subscribe to at most 64 channels, and each name has at most 64 characters. More gives `error` `invalid_args`.

### 3.2 Handshake
```
C→S  {"type":"hello","data":{"protocol":"oosst.v1","client_id":"…","client_name":"Coach iPad",
       "token":"…","want":["state","aim","shot","sound","timer","perf","notes"]}}
S→C  {"type":"welcome","data":{"server_version":"1.4.0","core_version":"1.4.0","role":"coach",
       "permissions":["annotation.add","calib.nudge","session.pause", …],
       "station":{"name":"Lane A","id":"…","lane_number":3},
       "epoch":"…",   // station run id; all seq counters restart when it changes
       "clock":{"session_id":"…|null","t_us":123456789},
       "channels":{"aim":{"last_seq":98765,"buffer_from_seq":92765}, "shot":{"last_seq":12}, ...},
       "snapshot":{ /* §3.4 */ }}}
```
If the protocol is incompatible, the server sends `{"type":"error","data":{"code":"protocol_mismatch",…}}` and closes the connection.

*Refined 2026-11-13 (FR-NET-003, FR-NET-004, FR-PAR-019).*
- `role` is the role of the connection (§2): `owner`, `coach` or `viewer`.
- `permissions` is the sorted list of the command names (§3.7) that this connection can send. A name that ends with `.*` covers all names with that prefix, for example `sim.*`. The UI hides the controls of the other commands. The station checks each command again (§2).
- `station.id` is a UUID. The station makes it once and stores it in the library table `app_setting` (`16` §4.5). `station.name` is the setting `station.lane_name`, else the host name, else `OOSST station`. The station reads the lane settings at each `hello`, because they apply live. The mDNS TXT record has the same values (§1).
- *Added 2026-11-15 (FR-PAR-019).* When a settings change changes `station.lane_name` or `station.lane_number`, the station sends `{"type":"station","ch":"state","seq":…,"t_us":…,"data":{"name","id","lane_number"}}` to each client. `data` has the same fields as `welcome.data.station`. Each role gets it. The client shows the new lane at once. The message is a `state` channel message, so the snapshot (§3.4) has the latest one.
- *Added 2027-01-02 (FR-HIST-001).* After a change of stored sessions, the station sends `{"type":"history.changed","ch":"state","seq":…,"t_us":…,"data":{"revision":n}}` to each client: a delete, its undo, an import, and a change of a shot, of the details or of the calibration of a stored session, and a change of a shooter. `revision` counts the changes of this run of the station. There are at least 500 ms between two messages, so one message can stand for some changes. The saves of the live session and the recompute job send no message. A client reads the views of History again that it shows.
- `hello.data.token` is the client token of a paired client (§2). A loopback client sends no token. A remote client also sends its token with the upgrade (cookie or `Bearer`). The hello token must belong to the same client, else the station sends `error` `unauthorized` and closes (§2).

### 3.3 Subscriptions and replay
- `{"type":"subscribe","data":{"ch":"aim","from_seq":12345,"epoch":"…","spike_delay":true}}`.
  - If `from_seq` is omitted, delivery starts live. `epoch` is optional; a `from_seq` of another epoch gives a `gap`.
  - `spike_delay` (aim channel only; default true) asks the server to send each sample only after its spike classification (`08` §6.2), one frame later. With `false` the client receives provisional samples plus `aim.retract` messages. This is the per-client option `display.spike_delay`.
- `{"type":"unsubscribe","data":{"ch":"preview"}}` stops a channel. For example, the coach UI unsubscribes from `preview` while the camera panel is hidden.
- The server keeps an **in-memory ring buffer per channel**: `aim` for the last `network.aim_replay_buffer_s` (default 120 s), the others for the last 1000 messages (limits: §3.9). If `from_seq` is still in the buffer (same `epoch`), the server replays from there and then continues live.
- If `from_seq` has expired, or the epoch differs, the server sends `{"type":"gap","ch":"aim","data":{"epoch":…, "from_seq":…, "to_seq":…, "t_from_us":…, "t_to_us":…}}`. The client fetches the missing **time range** over REST from storage (§4.6), **or** accepts the gap explicitly. **No silent loss.** Sequence numbers are memory-only. Persistent recovery is always time-based.
- Delivery to each client is independent. One client's subscriptions, slowness or disconnection **never** affects other clients or the pipeline.

### 3.4 Snapshot
Sent on `welcome` and on `{"type":"snapshot.get"}`:
- The fields of the session state are in §4.4 (`GET /api/v1/session`). The state of the devices is in the `perf` channel (§3.9).
- The last 20 shots, in full form (§3.6), in `shots`. The same bound applies to each `state` message (FR-NET-010):
  - `shots_offset`: the number of earlier shots that the message leaves out (0 when the session has 20 shots or fewer).
  - `metric_settings`: the metric settings of the session from its creation, `{metrics: {…}, trace: {trace_gap_ms, post_shot_ms}}`, with the keys of the settings document (FR-MET-002, FR-TRK-004, `11` §2.6). A session without `post_shot_ms` has the default 1500. A session stored before 0.8.7 does not have it.
  - `shots_revision`: the revision of the shot list. Each change of the shot list increments it and sends one `shot.*` message with the new value (§3.6). A new session starts at 0.
  - `GET /api/v1/session` and History always have all shots, with `shots_offset` 0.
  - Client rule: keep the full list. Take a message with `shots_offset` 0 as the full list. For a message with the same revision as the list, keep the first `shots_offset` shots and append the shots of the message. Apply each `shot.*` message with the revision + 1. Load `GET /api/v1/session` after a higher revision than expected, a `gap` on the `shot` or `state` channel, or a bounded list of another session. Ignore a lower revision.
- The last 20 episodes in `episodes` and the last 20 sound events in `sound_events`. The same bound applies to each `state` message (FR-NET-011):
  - `episodes_offset` and `sound_events_offset`: the number of earlier entries that the message leaves out (0 when the session has 20 or fewer). The lists have no revision.
  - `GET /api/v1/session` and History always have the full lists, with both offsets 0. The `episode` channel (§3.5) sends each episode, and the `sound` channel sends each sound event.
  - Client rule for sound events: keep the earlier events of the same session whose `id` is lower than the lowest `id` of the message. Replace an event with the same `id`.
- `audit` and `corrections` are full lists. They grow only when a user acts.
- `current_episode_id` is the id of the episode in progress, or `null`. The latest `episode.start` message of the snapshot has its `t_start_us` and `first_seq`.

### 3.5 Channels

| Channel | Code | Frame | Rate | Content |
|---|---|---|---|---|
| `state` | — | JSON | On change + 1 Hz | Session state (§3.4). Also `station` (§3.2), `trace_settings` (§4.2), `calibration.wizard` (§4.3), `session.warning` (one new entry of `warnings`, §4.4) and `error` `{message}`: a problem of the session or of a part of the station, which the UI shows. |
| `aim` | 0x01 | binary | Batches every ≤ 16 ms | Aim samples (§3.5.1) |
| `aim.retract` | — | JSON | Event | `{seq, t_us}` of a provisional sample later classified as a spike (`08-vision-pipeline.md` §6.2) |
| `episode` | — | JSON | Event | `episode.start {id, t_start_us, first_seq}`, `episode.end {id, t_end_us, kind, stored}` |
| `shot` | — | JSON | Event | `shot.created`, `shot.updated`, `shot.metrics_patch` (§3.6) and `correction` (§4.4). A delete and a restore send `shot.updated` with the new `status`. |
| `sound` | — | JSON | Event | `sound` and `sound.updated`: the sound candidates of the session with features, decision and reason (§3.9) |
| `audio` | — | JSON | Event | `trigger`: each shot decision, also without a session (§4.1) |
| `audio.level` | 0x02 | binary | 20 Hz | Reserved. The station does not send it: the UI reads the level from `GET /api/v1/audio`. 32 B: `u8 0x02, u8 version=1, u16 reserved=0, u64 seq, i64 t_us, f32 peak_db, f32 noise_floor_db, f32 threshold_db` (little-endian) |
| `preview` | 0x03 | binary | ≤ `preview.max_fps` | The binary frame (§3.5.2) is not produced yet; the preview image is an HTTP stream (§3.5.3). JSON `preview.debug` debug vectors (§3.5.3) only while a client asks for a debug mode. |
| `timer` | — | JSON | 4 Hz + events | Phase, remaining time, windows open/closed, remaining shots of the quota (`shots_left`, FR-LIVE-005; left out without a quota). **`signal.cue`** events `{signal_type: voice\|beep\|light, value, t_us}` are sent 300 ms before `t_us` (§3.9); clients play them at `t_us`, converted with the clock offset (§3.8). |
| `perf` | — | JSON | 1 Hz | cap_fps, proc_fps, drops, latency p50/p95, CPU, tracking quality |
| `notes` | — | JSON | Event | Annotation created, edited or deleted (§3.9) |
| `log` | — | JSON | Event | Pairing events for the owner (§4.8) |
| `sensor.<kind>` | 0x10+ | binary | ≤ 30 Hz | Samples of an external sensor (§3.5.4, FR-SEN-005). The channels of physiological kinds exist only for the role `owner` (FR-SEN-040). |

#### 3.5.1 `aim` binary batch
Little-endian.

| Off | Type | Field |
|---|---|---|
| 0 | u8 | channel = 0x01 |
| 1 | u8 | version = 1 |
| 2 | u16 | count N |
| 4 | u64 | seq of the first record (the rest are consecutive) |
| 12 | 16 B | episode id (UUID bytes). The station sends the nil UUID, because the id of an episode is a number (`episode` channel). |
| 28 | N × 20 B | records |

Record (20 bytes): `t_us i64`, `x_mm f32` (NaN if not valid), `y_mm f32`, `flags u16`, `conf u8`, `methods u8`.

- Clients render from the samples' own `t_us`, never from arrival time.
- With `display.spike_delay` on, the server holds each sample one frame before sending it, and `aim.retract` is never needed.

#### 3.5.2 `preview` binary
| Off | Type | Field |
|---|---|---|
| 0 | u8 | channel = 0x03 |
| 1 | u8 | version = 1 |
| 2 | u16 | json_len |
| 4 | json_len bytes | Overlay JSON: `{seq, t_us, w, h, orientation, circle:{u,v,r}, roi:{…}, ref_px:{u,v}, edges?:[[u,v,inlier]…], mode}` |
| 4+json_len | … | JPEG bytes |

The client configures the preview with `{"type":"preview.config","data":{"max_fps":15,"max_width":640,"debug":"raw|mask|edges|roi|all"}}`.

#### 3.5.3 `preview.debug` (FR-DET-012)
*Refined 2026-11-10:* the station sends the preview image as the HTTP MJPEG stream `GET /api/v1/devices/cameras/{id}/preview`. The binary `preview` frame of §3.5.2 is not produced yet. The debug overlay goes as JSON on the `preview` channel:

*Refined 2026-12-25 (`preview-fetch-stream`):* the query `framing` selects how the stream separates its pictures. `multipart` (default) gives `multipart/x-mixed-replace`, for an image element or another program. `length` gives `application/octet-stream`: for each picture its length (`u32`, little endian) and then the JPEG. The UI reads `framing=length` with `fetch` and ends the request when the preview closes, because WebKit keeps the connection of a multipart image open after the page removes the image. Another value gives 400.

- `preview.config` `debug` accepts `raw` (or `none`), `roi`, `edges` (or `edges+fit`), `mask` and `all`. The ack gives the applied mode. `preview.config` does not apply `max_fps` and `max_width`: the client sends them as query parameters of the MJPEG stream, `GET /api/v1/devices/cameras/{id}/preview?max_fps=10&max_width=320` (*2026-11-27*, FR-SET-001). A missing value takes the schema default; a value outside the schema range gives 400 with the validator error. At most 32 previews run at the same time, at most 24 of them for LAN addresses and 8 for one LAN address; one more gets 503 `unavailable` (*2026-12-25*, NFR-REL-016). Unsubscribing from `preview` or closing the connection sets the client mode to `raw`. The stream answers with its first frame. A camera that gives no frame in 30 s, or that the station cannot open, gives 503 with the reason in `error.message` (*2026-12-25*, NFR-USA-005).
- The station collects debug data only while at least one client has a mode other than `raw`. The union of the client modes selects what it collects.
- Message: `{"type":"preview.debug","ch":"preview","seq":…,"t_us":<frame time>,"data":{"frame_seq","w","h","request":{"edges","mask","mask_max_side"},"calls":[…],"centres":[…]}}`. The station sends the newest frame at the preview cadence (≤ 25 fps). Older frames are counted, not sent.
- Each entry of `calls` is one detector call (`08` §8.2): `roi {x0,y0,x1,y1}` (half-open, frame pixels), `predicted [u,v]|null`, `fused {u,v,r,confidence,method,quality}|null`, `methods` (bitmask) and `per_method [{method, candidates[], edges[{u,v,gradient,inlier}]}]`.
- A D1 entry has `mask {roi, scale, width, height, png}` at most every 200 ms (≤ 5 fps). `png` is a base64 8-bit greyscale PNG. Thumbnail pixel (x, y) covers the frame pixels from `(roi.x0 + x·scale, roi.y0 + y·scale)`, `scale` pixels on each side.
- `centres` has one entry `{target_id, u, v}` for each target with a camera calibration of the camera and the frame size. (u, v) is the calibrated centre crosshair in raw frame pixels: the raw pixel that gives the aim point (0, 0), that is p0 adjusted for Z (`08` §8.2). The current calibration version of the target applies. The preview thread computes it.
- The performance endpoint reports `debug {frames, dropped, superseded, sent, masks}`. `frames` stays 0 while no client asks for debug data.

#### 3.5.4 `sensor.<kind>` binary frame (FR-SEN-005)
*Added 2026-12-25 (`sensor-streams`).* Each stream kind of an external sensor (`18` §1 X1) has one channel. `<kind>` is the kind with its version, for example `sensor.imu.v1`. `welcome.data.binary_codes` has the code of each channel.

| Code | Kind | Values N, in this order |
|---|---|---|
| 0x10 | `hr.bpm.v1` | `bpm` (1/min), `flags` |
| 0x11 | `hr.rr.v1` | `rr_ms` (ms) |
| 0x12 | `imu.v1` | `ax`, `ay`, `az` (g), `gx`, `gy`, `gz` (°/s) |
| 0x13 | `resp.v1` | `signal` |
| 0x14 | `resp.rate.v1` | `rate` (1/min), `flags` |
| 0x15 | `trigger.force.v1` | `force` (N) |
| 0x16 | `ecg.v1` | `ecg` (µV) |

Little-endian:

| Off | Type | Field |
|---|---|---|
| 0 | u8 | code of the channel |
| 1 | u8 | version = 1 |
| 2 | u16 | count of records, 1 to 512 |
| 4 | u64 | seq of the frame |
| 12 | u8 | mode: 0 = all samples, 1 = reduced view |
| 13 | u8 | source: `sensor.number` of the device in `GET /api/v1/devices/sources` (§4.1); 255 for each larger number |
| 14 | u16 | reserved = 0 |
| 16 | u32 | samples of this device and kind that are lost since its previous frame |
| 20 | … | records |

- A record of mode 0 is `t_us i64` and N × `f32`.
- A record of mode 1 is `t_us i64` (the start of the interval), N × `f32` smallest values and N × `f32` largest values. A stream has mode 1 while its nominal rate is above `sensors.live_max_hz`. The interval is 1 s / `sensors.live_max_hz`. An interval goes out when the first sample of a later interval arrives.
- The values are in the units of the kind, with the scale applied. The stored stream has the raw values and all samples (`16` §4.4).
- `t_us` is session time. The station sends the frames each 33 ms while a session clock exists, also in a pause. Without a session, it sends none.
- One frame has one sequence number, also with many records. A client that is too slow gets a `gap` message for the frames that it did not get. A gap in the sequence and the field `lost` are different losses: `lost` counts samples that did not reach the session.
- Two devices can give the same kind. Their frames share the channel, and `source` separates them.
- A role that is not `owner` does not have the channels of the kinds with the tag `physiology` (codes 0x10, 0x11, 0x13, 0x14 and 0x16). These channels are not in the channel table or in `binary_codes`, and the client gets no `withheld` or `gap` message for them. A subscription to one of them gets `error` `not_allowed`.

A sensor of a client (`sensor.announce`) is a different way in. It stays reserved and not implemented (§3.9).

### 3.6 Shot messages
`shot.created` is sent right after the shot decision. It contains every value that can be computed at shot time:
```json
{"type":"shot.created","ch":"shot","seq":13,"t_us":81230011,
 "data":{"id":12,"number":13,"display_number":3,"kind":"match","status":"valid","source":"audio","fire_mode":"air",
  "t_us":81230011,"t_onset_us":81235011,"av_offset_us":5000,"timing_approx":false,
  "interp":{"seq_a":8121,"seq_b":8122,"weight":0.4},"x_mm":-1.23,"y_mm":0.87,
  "score_int":10,"score_tenths":108,"inner_ten":true,"counted_int":10,"counted_tenths":108,"out_of_window":false,
  "series_index":1,"number_in_series":3,"series_size":10,"phase_index":1,"window_index":null,"run":1,
  "target_id":"issf_10m_air_pistol","episode_id":14,"episode_start_us":74110000,"sound_event_id":21,
  "metrics":{ /* keys of 11 §2, null without a trace */ },"followthrough_complete":false,
  "shots_revision":13,"index":12}}
```
- `id`, `episode_id` and `sound_event_id` are numbers of the session, not UUIDs. §4.4 explains `id`, `number` and `display_number`.
- `pos_approx: true` is present only for a position without two bracketing samples (`09` §7).
- `series_size` (optional, *2026-12-27*) is the number of shots of a full series: the shot count of the window of the shot, else the `series_size` of its preset phase. A shot without such a number does not have the field.
- Decimal scores always travel as integer **`score_tenths`** (106 = 10.6). Clients format them; they never compute them.
- `shot.updated` follows after the post-shot window, adding follow-through metrics. It is also sent after an edit or a recomputation of **that** shot (rescore, recalibration), and always carries the full updated record.
- Each `shot.created`, `shot.updated` and `shot.metrics_patch` carries **`shots_revision`**, the revision of the shot list after its change (§3.4, FR-NET-010). `shot.created` also carries **`index`**, the place of the new shot in the full list (shots are in time order, so a late or promoted shot goes before later shots). In a rapid-fire window with shots left, `shot.created` also carries **`more_shots_until_us`** (session clock): the live trace takes the next shot without a target exit up to this time (FR-TRK-006, `08` §7). A client finds the shot of `shot.updated` by `id`, because a late shot changes the numbers of the later shots.
- **`shot.metrics_patch`** `{metrics: {"p10a0": {"<shot_id>": 71.5, …}, …}, shots_revision: 42}` is one batched message for metric changes that affect many shots at once. Example: every new shot moves the session MPI and therefore every 10a0 value (`11` §2.2). It avoids flooding the `shot` channel. The station computes the patch after the shot, outside the session actor (NFR-REL-002), so the message can come some milliseconds after `shot.created`; a result of an older shot list is not sent.
- Series and session summaries are sent as part of `state`.

### 3.7 Commands
```
C→S {"type":"cmd","id":"r-17","data":{"name":"session.pause","args":{}}}
S→C {"type":"ack","id":"r-17","data":{"ok":true,"result":{}}}
S→C {"type":"ack","id":"r-18","data":{"ok":false,"error":{"code":"not_allowed","message":"…"}}}
```
- Commands are executed **in order** by the session actor.
- State changes are broadcast to **all** clients through the channels; the `ack` only confirms execution.
- §3.9 has the rejection codes.
- §3.9 (Commands) gives the commands that the station implements now. The station answers each other command of this table with `unknown_command`.

| Command | Args | Role |
|---|---|---|
| `session.new` | shooter_id or shooter `{id, name}` (FR-HUB-008), equipment_id, discipline_id, target_id, input_mode, preset (id), overrides, title, notes, tags, conditions (§4.4; a `fire_mode` arg gives `invalid_args`, FR-SHOT-015) | owner, coach |
| `session.start` | — (starts the first phase of a `start: manual` preset) | owner, coach |
| `session.cancel` | — (only in CREATED; deletes the session) | owner, coach |
| `session.pause` / `session.resume` | — | owner, coach |
| `session.preview` | on: bool (preview mode, FR-PAR-008) | owner, coach |
| `session.end` | — | owner, coach |
| `session.discard` | confirm: true | owner |
| `session.discard.undo` | — (within the undo window) | owner |
| `session.sighter` | on: bool (sighter toggle in free training) | owner, coach |
| `session.phase.next` | — (for example, end sighting and start match) | owner, coach |
| `session.update` | title, notes, tags, conditions | owner, coach |
| `shot.undo` | — (soft-deletes the last valid shot) | owner, coach |
| `shot.delete` / `shot.restore` | shot_id | owner, coach |
| `shot.exclude` / `shot.include` | shot_id (excluded from statistics, still shown) | owner, coach |
| `shot.promote` | sound_event_id | owner, coach |
| `shot.place` | shot_id, x_mm, y_mm (unscored shots only) | owner, coach |
| `shot.set_kind` | shot_id, kind | owner, coach |
| `calib.nudge` | dx_mm, dy_mm | owner, coach |
| `calib.set_zero` | x_mm, y_mm | owner, coach |
| `calib.last_shot` | x_mm, y_mm, scope | owner, coach |
| `calib.mpi_zero` | shot_ids or last_n, scope | owner, coach |
| `calib.set_av_offset` | av_offset_us, commit: bool. `commit=false` re-interpolates the last shot as a preview, for the live slider; `commit=true` creates a calibration version. | owner, coach |
| `calib.wizard.start` / `.step` / `.cancel` | step data | owner |
| `camera.set_control` | key, value | owner, coach |
| `camera.set_mode` | device, format, width, height, fps | owner |
| `detector.set` | partial detection settings | owner, coach |
| `audio.set` | partial audio settings | owner, coach |
| `annotation.add` / `.edit` / `.delete` | shot_id?, t_us?, text (add); id, text (edit); id (delete) | owner, coach |
| `timer.skip` | — (skips the remaining non-shooting wait: preparation, between-series pause, target swap) | owner, coach |
| `timer.extend` | seconds (adds time to the current phase; at most 86400 s together for one phase; marks the session not ISSF-conform) | owner, coach |
| `target.confirm` | — (confirms the target swap and starts the next phase) | owner, coach |
| `sim.*` | Simulator controls (`19-testing-and-quality.md` §4) | owner (dev mode) |

### 3.8 Clock synchronisation and client performance
- **Clock sync** (every 5 s, and 4 times at connect):
  - C→S `{"type":"ping","data":{"t0":<client µs>}}`
  - S→C `{"type":"pong","data":{"t0":…,"t1":<server receive, session µs>,"t2":<server send>}}`
  - The client records t3 at receipt. `offset = ((t1 − t0) + (t2 − t3)) / 2` and `rtt = (t3 − t0) − (t2 − t1)`.
  - Keep the offset with the smallest rtt among the last 8 samples. It converts `t_us` (session clock) to client time for rendering, for latency measurement and for signal cues.
  - The error of an offset is at most half of its rtt. When a new offset differs from the kept one by more than half of both rtt values and 5 ms, one clock stopped, for example in a sleep of the tablet. The client then drops the older samples (FR-NET-013).
- **Client performance** (1 Hz): C→S `{"type":"client.perf","data":{"e2e_p50_ms":…,"e2e_p95_ms":…,"render_fps":…,"dropped_render_frames":…}}`. The client counts frames only while aim samples arrive, so `render_fps` is absent on a page without a live trace (FR-NET-005). The station's own `perf` channel reports two pipeline latencies: `lat_capture_ms` (t_emitted − t_capture_us) and `lat_arrival_ms` (t_emitted − t_arrival_us) (NFR-LAT-001). The station shows the values per client in Settings → Station → Network and in the footer of that client.

- **Dead connection** *(2026-12-23, FR-NET-002)*: the station sends `perf` each second and answers each ping. A client that receives no message for 12 s, or whose socket does not open in 12 s, closes the socket and connects again with a resume. After a loss of Wi-Fi or a sleep of a tablet, a browser can keep a dead socket open for minutes, and the client showed old data as live.
- **Wake of the device** *(2026-12-25, FR-NET-013)*: when the page is visible again or the network comes back, a client without a connection connects at once. A client with an open socket sends a ping and ends the socket when no message comes in 3 s.

### 3.9 Station implementation of `oosst.v1` (refinements)
*Added 2026-11-05.* These rules refine §3.2–3.8. All of them are additive to the v1 messages. A rule that is not obvious gives its reason.

**Stream hub.** Producers publish events on the station broadcast channel. The hub is the only reader of that channel.
- The hub sets `seq` for each channel. It ignores the `seq` of the producer. Reason: one counter for each channel, also when several producers write to one channel.
- Each message in a channel takes the next `seq`, also non-sample messages such as `tracking_lost` on `aim`.
- Rings: `aim` keeps 120 s by hub arrival time, and not more than 30 000 messages. Other channels keep 1000 messages and not more than 8 MiB. Reason: full `state` snapshots are large.
- If the hub falls behind the broadcast channel, each channel reserves one `seq` for the loss. Each subscriber gets a `gap` with `reason: "hub_lagged"`.
- *Added 2026-11-15 (FR-NET-003, FR-UI-004).* Each message has an audience: the roles that receive it. Most messages are for all roles. The pairing events (§4.8) are for `owner` only, because the client names are private. A connection of another role gets a `withheld` message in place of the message: `{"type":"withheld","ch":…,"seq":…,"t_us":…,"data":{}}`. It has no type and no data of the original message. Reason: each client sees each `seq` of the channel, so a jump in `seq` is always a real gap. The rule applies to live messages and to replays. The snapshot (§3.4) has only messages for all roles. A client ignores `withheld` as an unknown type (§5).

**Handshake.**
- `hello.data.want` accepts `"*"`: all channels except `preview`. The web client uses `"*"`, so it also receives channels that the station adds later.
- `hello.data.spike_delay` (default `true`) sets the `aim` option of §3.3 for the connection.
- `hello.data.aim_encoding`: `"binary"` (default) or `"json"`. JSON aim messages are for tools and tests.
- `hello.data.resume`: `{"epoch": "…", "from_seq": {"aim": 1235, "shot": 13}}`. The station replays these channels from `from_seq`. Reason: one replay, merged in hub arrival order, keeps the order of `aim` and `shot` messages. Separate `subscribe` messages replay one channel after the other.
- The first message must be `hello`, within 10 s. Else the station sends `error` (`hello_required`, `hello_timeout` or `protocol_mismatch`) and closes the socket.
- `welcome.data` also has `protocol`, `client_id`, `want`, `spike_delay`, `aim_encoding`, `binary_codes` and `limits` (`aim_buffer_s`, `buffer_messages`, `client_queue_bytes`). `clock` also has `station_us`, the station clock.
- The queue order is: `welcome`, then the replay, then live messages. The station decides this order in one step.

**Snapshot (§3.4).** `snapshot` is `{"session": <session state>, "messages": [...]}`. `messages` holds the latest message of each type on the `state` and `episode` channels, for example `state` and `trace_settings`, in hub order. The client applies them as live messages. The last shots are in the session state. The snapshot is taken in stream order, so it agrees with the messages before and after it. `snapshot.get` returns `{"type":"snapshot","id":…,"data":{"epoch","channels","snapshot"}}`.

**Resume and gaps.**
- A client that resumes in the same epoch does not apply the welcome snapshot again: the replay brings it up to date.
- `gap.data` also has `reason` (`expired`, `epoch`, `slow_client`, `hub_lagged`) and `dropped`. For `reason: "epoch"`, `to_seq` is `null`.
- `subscribe` with `from_seq` removes the queued messages of that channel and replays it. The station answers `subscribe` and `unsubscribe` with `ack` (`result: {ch, replayed, last_seq, buffer_from_seq}`) after the replay.
- The web client also reports a seq jump without a `gap` message as a gap (`reason: "client_detected"`). After each gap it sends `snapshot.get`.
- The station has the routes for the recovery over REST (§4.6). The web client does not use them for a gap. It accepts the gap and breaks the trace.

**Spike delay and `aim.retract` (FR-DET-009).**
- A producer marks a sample that is not yet classified with `data.provisional = true`. It retracts a sample with an `aim.retract` event whose `data.seq` is the producer seq, or whose `data.t_us` is the sample time.
- The station holds a provisional sample for `spike_delay` clients until the next `aim` message, an `aim.retract`, or 100 ms. *Added 2026-12-22:* a next frame without a target also ends the hold, because the tracker then confirmed the sample. No client gets a message about it.
- *Added 2026-12-22.* Each connection has `TCP_NODELAY` (NFR-LAT-002). Without it, the system keeps a small `aim` message back until the client confirms the message before it. Some samples were then 20 to 40 ms late.
- *Added 2026-12-31 (`short-send-queue`).* On Linux, each connection has `TCP_NOTSENT_LOWAT` = 16 kB (NFR-LAT-002), so the system does not take more data than it can send soon. The station sends each preview picture in 16 parts, because the HTTP server takes up to 16 parts ahead. Before, some 100 kB of old pictures waited for a client with a weak Wi-Fi signal: in a test with 2 Mbit/s the preview was 2.5 s old, now 0.8 s. Windows has no such option.
- A retracted sample goes to `spike_delay` clients with `x_mm`/`y_mm` = NaN and `SPIKE` + `REJECTED` flags. Reason: the `aim` seqs stay continuous, so the client sees no gap.
- `aim.retract` is a channel with its own `seq`. Its data is `{seq, t_us}` with the hub `seq` of the sample. Only clients with `spike_delay: false` receive it.
- A client with `spike_delay: false` gets a provisional sample with flag bit 13 `PROVISIONAL` (`08` §8.1). In the JSON encoding, `data.provisional` is `true`. A `spike_delay` client never sees the bit. The bit was reserved before, so older clients ignore it.
- *Added 2026-11-09.* The camera path sends provisional samples. The core tracker holds each valid sample one frame for the spike look-ahead (`08` §6.2). The station sends the held sample as provisional, with its predicted `INTERP_JOIN` flag. The classified sample then does one of these:
  1. A valid sample feeds the session (aiming machine, trace, storage). The station sends no second `aim` message.
  2. A spike feeds the aiming machine as rejected. The station sends `aim.retract` with the frame seq as the producer seq.
- Only classified samples feed the aiming machine, the shot position and storage.
- The input loop forwards camera samples every 20 ms. At each step, it sends the newest held sample as provisional. A sample that is already classified at that step goes out classified, without a provisional copy and without `aim.retract`.

**Aim records.** The station builds the record from the producer `aim` data: `x_mm`, `y_mm` (`null` = not valid), optional `flags`, `conf` (0..1 or 0..255) and `methods`. Without `flags`, a valid sample has `VALID` and an invalid sample has `REJECTED`. Other fields of the producer data are not sent.
- *Added 2026-11-09 (FR-DET-010).* Camera samples carry the tracker flags, confidence and methods. Flag bit 12 `INTERP_JOIN` (`08` §8.1) marks a valid sample that the tracker joined to the previous valid sample across a short gap. The client draws that join dashed (`display.show_interpolated`). The bit was reserved before, so older clients ignore it. The record size and the batch version do not change.
- Rejected camera samples go to the session actor only (FR-TRK-001). They are not sent on `aim`. `tracking_lost` on `aim` reports the end of TRACKING, and a target loss while the trace is held or too short for an episode (`08` §7).

**Channel codes (FR-EXT-005).** `0x01` aim, `0x02` audio.level, `0x03` preview. `0x04`–`0x0F` are reserved for station channels. `0x10`–`0x16` are the sensor channels (§3.5.4), and `0x17`–`0xFF` are reserved for sensor streams. The station validates `sensor.announce`:
- `stream_kind` is lower-case dotted names that end with a version, for example `hr.bpm.v1`.
- `device` is an object.
- `channel_code` is in `0x10..=0xFF`.

A valid announcement and a sensor frame get `error` `not_implemented`. Other client binary frames get `invalid_frame`. The station counts each refused frame in diagnostics.

**Commands (§3.7).** *Added 2026-11-12 (FR-NET-002).*
- The station sends each `cmd` to the session actor. The REST API uses the same functions (`POST /api/v1/session` and `POST /api/v1/session/action`, §4.4).
- `session.new` takes the body of `POST /api/v1/session` as `args`. The ack result is `{"session_id": "…"}`.
- These commands are implemented. Their ack result is `{}`:
  - `session.start`, `session.cancel`, `session.pause`, `session.resume`, `session.end`.
  - `session.preview {on}`, `session.sighter {on}`, `session.phase.next`.
  - `session.discard {confirm}`, `session.discard.undo`.
  - `timer.skip`, `timer.extend {seconds}`, `target.confirm`.
  - `shot.undo`, `shot.delete {shot_id}`, `shot.restore {shot_id}`, `shot.set_kind {shot_id, kind}`, `shot.promote {sound_event_id}`.
  - `shot.exclude {shot_id}`, `shot.include {shot_id}` (FR-SES-005).
  - `session.update {title?, notes?, tags?, conditions?}` (FR-SES-008, *added 2026-11-18*). A field that the args do not give keeps its value. The core validator checks the limits of `16` §4.3. The session actor changes the snapshot, the station stores the session row, and every client gets the new `state`. The command also changes an ended or recovered session that the actor still holds. Without a session it gets `invalid_state`. A refused field gets `invalid_args`. Over REST (`POST /api/v1/session/action`), a refused field gets 400 with `details.field`.
  - `sim.shot`.
- *Added 2026-11-18 (FR-COACH-005).* The annotation commands change the session that the session actor holds, also an ended or recovered one:
  - `annotation.add {shot_id?, t_us?, text}`. `shot_id` is the shot id of the session state (§3.6). Without `shot_id` and `t_us`, the station sets `t_us` to the current session time.
  - `annotation.edit {id, text}` changes the text.
  - `annotation.delete {id}` deletes the row.
  - The session actor stores the change through the history writer, then sends it on the `notes` channel. The ack result is the row, or `{id, session_id}` after a delete.
  - A row is `{id, session_id, shot_id, shot_number, t_us, author_role, client_name, text, created_utc}`. `shot_id` is the id of the stored shot row (`16` §4.3). `shot_number` is the number of that shot, or `null`.
  - The `notes` messages are `annotation.created` and `annotation.updated` with the row, and `annotation.deleted` with `{id, session_id}`.
  - `author_role` and `client_name` come from the connection (`16` §4.3). A text outside the limits of `16` §4.3 gets `invalid_args`. An unknown shot or annotation gets `not_found`. Without a session the command gets `invalid_state`.
  - `POST /api/v1/session/action` does not run the annotation commands. Use the REST routes of §4.4.
- *Added 2026-11-18 (FR-COACH-008).* `calib.mpi_zero {last_n | shot_ids, scope?}` moves the zero to the MPI of the selected shots (`10` §6.6):
  - Give `last_n` or `shot_ids`, not both. `last_n` selects the last N valid shots on the target in use (*2027-01-01*: after a target swap, a shot on the former target does not count, because each target has its own zero). `shot_ids` are shot ids of the session state (§3.6). The number of shots is in the range of `calibration.mpi_shots` (3–20).
  - `scope` is `from_now`, `series` or `session` (`10` §6.7). Without `scope`, the station uses `calibration.default_scope`.
  - The session actor uses the core function of the wizard zeroing step: `Z_new = Z_old + ((0, 0) − MPI)`. It applies the change through the path of a manual zero change, so the shots and samples in scope move and the audit log records the change.
  - A camera session stores the new zero in the camera calibration and as a calibration version with the reason `mpi` (`16` §4.7a). The station stores the version as it stores the MPI zero of the wizard, also in simulator mode with a library that is not the default library. Later samples use the new zero.
  - The ack result is `{correction, mpi_mm, shots, camera_zero}`. `correction` is the plan of the zero change, with `large` (FR-PAR-012).
  - *Changed 2026-12-31:* `mpi_mm` counts each shot with one zero, also a shot from before a zero change (docs/10 §6.6). When shots with an older zero move, the session gets a second `correction` with the scope `from_now`. `POST /api/v1/session/correct-shot` does the same.
  - Too few valid shots for `last_n` give `invalid_state`. A shot id that is not a valid shot on the target in use gives `not_found`. Other wrong args give `invalid_args`. Without a session the command gets `invalid_state`.
  - `POST /api/v1/session/action` also runs the command. It returns the session state, or 400, 404 or 409 for the errors above.
- Each other name, also the other names of the §3.7 table, gets `ack` with `ok: false` and `error.code: "unknown_command"`. The socket stays open.
- `error.code` of a refused command:
  - `unknown_command`: the station does not know the name.
  - `invalid_args`: `name` or an argument is missing or not correct.
  - `invalid_state`: the session state does not let the command run, for example `session.pause` when no session runs.
  - `not_found`: the shot is not known.
  - `storage_error`: the history write failed.
  - `unavailable`: the session actor does not answer.
  - `internal_error`: an other error.
- The station reads the next message of a client only after the ack of its command. Thus the commands of one client run in the order that the client sent them.
- `not_allowed`: the role of the client does not let it run the command (§2). *Added 2026-11-13.* The station checks the role before it checks the name. Thus a `coach` or a `viewer` gets `not_allowed` also for a name that the station does not know.
- `not_supported_in_hub_mode`: the station runs as a hub (`--hub`, FR-HUB-001, `14` §7). *Added 2026-12-20 (`multi-station-hub`).* The hub owns no session and no capture device. It refuses each command of the §3.7 table: `session.*`, `shot.*`, `calib.*`, `camera.*`, `detector.set`, `audio.set`, `annotation.*`, `timer.*`, `target.confirm` and `sim.*`. The role check comes first. The socket stays open. Diagnostics count each refusal in `security.rejected_hub_mode`, and the log has a warning.

**Sound events (`sound` channel).** *Added 2026-11-18 (FR-SHOT-010, FR-SHOT-011).*
- Each logged decision goes out as `sound`. The data is the sound event of the session state (`id`, `t_us`, `source`, `accepted`, `reason`, `message`, `shot_id`, `x_mm`, `y_mm`, `promoted`, `t_onset_us`, `candidate_id`, `features`). These fields are added:
  - `decision`: `accepted` or `rejected`, as in `sound_event.decision` (`16` §4.3).
  - `level_dbfs`: `features.peak_db`, or `null` without audio features.
  - `similarity`: the fingerprint similarity, or `null` without a fingerprint.
  - *Added 2026-12-17 (FR-SHOT-015, FR-SHOT-005):* `fire_kind` (`dry` or `live`, the label of `09` §5.1b), `fire_mode` (`dry`, `air` or `cartridge`), `similarity_dry` and `similarity_live` (the similarity to the taught fire kind, or `null` without its fingerprint). The session state and the stored row (`detail`) have the same fields.
  - `envelope`: `{rate_hz: 500, t0_us, values}` with 250 values from 250 ms before to 250 ms after the onset (`09` §5.3), or `null`.
- The `sound` message of an audio decision waits for the envelope window, for not more than 1 s. Without the window it goes out with `envelope: null`. The shot messages do not wait.
- A later change of a logged event goes out as `sound.updated` with the same data: a late envelope, `manual_reject` after a delete or an undo, `accepted` after a restore, and `promoted` after a promote.
- The session state (§3.4) has the sound events without `envelope`. Reason: 200 windows make each `state` message about 300 kB larger. History reads the envelope from `sound_event.features_json` (§4.4).
- A client gets the envelope of an event from before its connection from the stored rows of the live session (`GET /api/v1/sessions/{id}/sound-events`, §4.4). The stored row `number` is the live event `id`, and `detail.t_us` is the live `t_us` (`16` §4.3). The station stores the live session after each change, and at least every `storage.stream_flush_ms`. Thus the newest envelope can be missing from the stored rows for that time.
- `shot.promote` of an event with reason `manual_reject` restores its shot (`shot.restore`). The ack result is `{}`.

**Station `perf` channel (§3.5, §3.8).** *Added 2026-11-12 (FR-NET-005).*
- The station sends one `perf` message each second. `t_us` is the session clock, or 0 when the station knows no session clock.
- The values come from the counters of `GET /api/v1/diagnostics`. `data` has these fields:
  - `cap_fps`, `proc_fps`: captured and processed frames per second of the selected camera over the last 5 s. The value is `null` without a camera and in the first message.
  - `drops`: dropped frames over the last 60 s. These are driver gaps, pipeline drops, decode errors, backpressure drops and preview errors. Each lost frame counts one time. *(Corrected 2027-01-01: the value also had `tracker.dropped_frames`. The tracker sees each lost or damaged frame as a gap, so these frames counted two times.)* `drops_total` is the count since the camera pipeline started.
  - `lat_capture_ms` `{p50, p95, samples}`: the time from the frame time to the `aim` message of the session actor, over the last 5 s of camera samples. The value is `null` without camera samples.
  - `lat_arrival_ms`: the arrival time minus the frame time of the frames with a driver timestamp, over the last 5 s: `{p50, p95, samples}` (*2026-11-27*, FR-CAP-003). The vision thread counts each frame in a lock-free histogram of 64 bins of 0.5 ms (the last bin holds 31.5 ms and more; the camera performance document has `arrival_latency_bins` and `arrival_latency_bin_us`). A percentile is the upper edge of its bin. `null` when no frame in the window has a driver timestamp.
  - `cpu_pct`: the CPU time of the station process over the last second, in percent of one core. The value is `null` on platforms other than Linux and in the first message.
  - `tracking` `{valid, expected, pct}`: tracking quality over the last 10 s (FR-TRK-005). `expected` is the valid tracker samples plus the counter `lost_in_aim` of the tracker (`08` §6.3). The value is `null` without a camera and after 10 s without a target.
  - `devices` `{camera, microphone}` (*2026-12-30*, FR-HUB-024, `hub-lane-devices`): the state of each selected device. `ok`; `lost`: the station wants data from the device and gets none; `missing`: no capture runs and the device is not connected, or no camera is selected. After "Stop capture" on the Sound page, the microphone is `ok`, because the station does not use it.
- When the camera pipeline starts again, its counters go back to zero. The windows then start again.
- *Added 2026-12-28 (FR-CAP-013, `damaged-frames-reason`):* `camera.performance.damage` has the damaged frames of the last 5 s: `frames`, `damaged`, `pct`, `warn`, `reason` (the text of the last refused frame, or null) and `driver_marked` (the frames of this capture that the driver marked). It is null before the first 5 s.
- *Added 2026-12-31 (FR-CAP-016, `slow-computer-warning`):* `camera.performance.overload` has the frames of the last 5 s that the frame queue dropped because the vision thread was too slow: `frames`, `dropped`, `pct` and `warn`. It is null before the first 5 s, after the end of the capture, and without a calibrated scale: the search for a disc of any size needs more time than the tracking in a session. With the warning, `suggested` has the text of a mode that the computer can process, for example `MJPG 640×480 at 50 fps`, or null: the same format and size, and the highest frame rate up to 90 % of the processed rate.
- *Added 2027-01-01 (FR-CAP-016, `lost-frame-log`):* the station log has the line `Camera frames lost` for a second with a lost frame, at most one in each minute. The fields are `lost`, `lost_since_last_line`, `processed`, `with_target` (frames with an accepted disc), `processing_mean_us`, `processing_max_us` and `preview_images`. So a log of the user is sufficient to see if the frames without a target took too much time.
- *Added 2026-12-22 (A10, `drop-count-restart`):* `camera.performance.pipeline_drops_since_station_start` of `GET /api/v1/diagnostics` does not go back to zero. It is the pipeline drops of all starts of the pipeline of this camera since the station started. Reason: a reconnect of the camera must not hide the drops before it (the soak checks this count).
- The web footer uses the newest `perf` message that is not older than 3 s (`13` §2).

**Other client messages.** An unknown type gets `error` `unknown_type`, a text that is not a JSON message gets `invalid_json`, and a second `hello` gets `already_greeted`. The socket stays open.

**Clock (§3.8).**
- `t1` and `t2` are on the station clock: µs since the station started. Reason: the session clock stops during a pause, and it does not exist between sessions.
- `pong.data.session_offset_us` is the station clock minus the session clock. The station estimates it as the minimum of (arrival time − `t_us`) of the events of the last 2 s.
- The client converts `t_us` to its clock as `t_us + session_offset_us − offset`.
- The client measures end-to-end latency for live aim samples only (≤ 2 s old). It does not measure replayed samples.
- `client.perf` also accepts `rtt_ms`, `offset_ms`, `gaps`, `aim_received` and `reconnects`. The station keeps the last report of each client. `GET /api/v1/diagnostics` shows it in `stream.hub.clients[].perf`.
- *Added 2026-11-17 (FR-MOD-004).* A new session starts its clock at 0. When a `state` event has a `session_id` that is different from the last `state` event, the station clears the estimate. Until the next event with `t_us` > 0, `session_offset_us` is null. Reason: the minimum keeps the offset of the old session for 2 s, and the clients then schedule the first cues of the new session at a wrong time.
- *Added 2026-11-17 (FR-MOD-004).* When a `state` message has a new `session_id`, the client forgets its session offset and sends 4 pings at 250 ms intervals. A signal cue waits until the client has a session offset.

**Signal cues (§3.5).** *Added 2026-11-17 (FR-MOD-004).*
- `signal.cue` is on the `timer` channel. Its data is `{"signal_type": "voice"|"beep"|"light", "value": …, "t_us": …}`. The field is `signal_type`, not `type`, because the message `type` is `signal.cue`. The message `t_us` is the cue time.
- The station sends each cue 300 ms before `t_us`. A cue that is due at once goes out without a lead, for example a cue at the start of a phase. The client plays it when it arrives.
- The station sends each cue one time. A replay after a reconnect can send it again. The client plays a cue only one time.

## 4. REST API (v1)

All endpoints require the bearer token for non-localhost clients. Errors use the matching HTTP status with `{"error":{"code","message","details"}}`.

*Added 2026-12-22 (FR-NET-008, `json-error-bodies`).* Each error answer of the station has this body, also an answer of the router. `message` is a text for a person, and `details` is `null` when there are none. A route can give a more exact `code`. Else the status gives the `code`:

| Status | `error.code` |
|---|---|
| 400 | `invalid_args` (also a body that is not JSON or does not match the route) |
| 401 | `unauthorized` |
| 403 | `not_allowed` |
| 404 | `not_found` (also a path under `/api/` that the station does not have) |
| 405 | `method_not_allowed` |
| 409 | `invalid_state` |
| 410 | `gone` |
| 413 | `too_large` |
| 429 | `rate_limited` |
| 503 | `unavailable` |
| 500 and each other server error | `internal` |

The settings routes with a list of problems (`{"errors": […]}`, §4.2) keep their body.

*Added 2026-12-11 (NFR-SEC-003, `api-body-limit`).* A request body may have at most 2 MiB (`API_BODY_LIMIT`). A larger body gets 413 with the code `too_large` before a handler reads it, and nothing changes. Only `POST /api/v1/history/import` (a session file) has a larger limit, 1 GiB. *2026-12-31 (`session-import-memory`):* the station writes this file part by part to a folder `<library>.import-<uuid>` next to the library, so an import needs only a few MB of memory. The temporary folder of the OS is not used: on Raspberry Pi OS, it is in the memory. The start deletes the import folders of a station that crashed. It keeps nothing of a file without the header of a SQLite database, but reads it to its end, because a browser shows the answer only after it sent the complete file.

*Added 2026-12-26 (NFR-SEC-003, `typed-request-bodies`).* A request with a JSON body must have the content type `application/json`. Without it, the station answers 400 `invalid_args` and does not read the body. Two routes have only optional fields and accept a request without a body: `POST /api/v1/sessions/{id}/recompute` and `POST /api/v1/calibration/wizard`. `POST /api/v1/pairing/complete` and `/claim` do not check the content type.

A JSON request body must match the type of its route. An unknown field, a missing required field or a wrong type gives 400 `invalid_args`; the message names the field. The station does not ignore a misspelled field (A10).

*Added 2026-12-22 (NFR-SEC-003, `api-input-validation`).* A request body must be a JSON object. The station refuses an array, a number, `null` and text that is not JSON with 400 `invalid_args`. A wrong value in the path or in the query gets the same answer. Only `POST /api/v1/history/import` takes a file.

*Added 2026-12-25 (NFR-REL-015, `finish-changes`).* A request that changes something (each method except `GET` and `HEAD`) runs to its end after the station has read the body, also when the client closes the connection before the answer. A client that got no answer reads the state again before it repeats a change.

*Added 2026-12-25 (NFR-REL-016, `connection-limits`).* One LAN address can have 64 open connections (160 on a hub, because the hub page opens one WebSocket for each lane), and all LAN addresses together 512. The station closes a connection above a limit without an answer (`14` §9). `GET /api/v1/diagnostics` counts these connections in `security.refused_connections`.

### 4.1 System and devices
- `GET /api/v1/info`: `name`, `version`, `simulator`, `devices` (`native` or `simulated`), `scenario`, `platform`, `mode` (`station` or `hub`), `station_id`, `station_name`, `lane_number`, `epoch` and `time_unix_ms`. `epoch` is another value for each run of the station (*2026-12-23*). `time_unix_ms` is the clock of the station (*2026-12-24*).
  - *Added 2026-12-20 (FR-HUB-001, `multi-station-hub`).* `mode` is `station`, or `hub` when the station runs with `--hub`.
  - *Added 2026-12-20 (FR-HUB-002).* `station_id` (the station id, or `null` when the library has none), `station_name` (the station name of §3.2) and `lane_number` (`station.lane_number`). The hub reads them when the user adds a station by its address (§4.9).
  - *Added 2026-12-20 (FR-HUB-001).* In hub mode the station refuses these routes with 409 `{"error":{"code":"not_supported_in_hub_mode",…}}`: each route under `/api/v1/devices`, and each route except `GET` under `/api/v1/session`, `/api/v1/audio`, `/api/v1/settings/camera`, `/api/v1/calibration/wizard` and `/api/v1/simulator`. A device list opens the devices, so the hub refuses also `GET` there. The permission check (§2) comes first. Diagnostics count each refusal in `security.rejected_hub_mode`. The other routes, for example the library, the settings and the pairing, work as on a station.
  - *Added 2026-12-11 (NFR-PORT-001, `windows-native-texts`).* `platform` is `{os, camera_backend}`. `os` is the Rust name of the operating system (`linux`, `windows`). `camera_backend` is `v4l2` on Linux, `media_foundation` on Windows, `simulator` with `--simulate`, and `none` on a system without a native camera adapter. The UI names the camera back end from this field; it shows no V4L2 text on Windows.
- `GET /api/v1/diagnostics` (experimental, FR-SET-010 partial): `oosst.diagnostics.v1` snapshot with `station` (version, core_version, build_profile, os, arch, uptime_s, runtime_workers: the worker threads of the async runtime, NFR-PERF-009, task_restarts: the background tasks that started again after an internal error, NFR-REL-021), `session` (answered by the session actor within 250 ms, else `available:false`: status, input mode, shots, aim/shot/state event counts, `camera_samples` and `camera_rejected` (camera samples that reached the actor, and the ones without an aim point by reason), trace points pending flush, events broadcast, internal staging-queue lag, `aim_latency_ms` (p50, p95 and sample count of the frame time to the `aim` emission over the last 5 s) and `aim_latency_stages_ms` (the same values for three stages that add up to the aim latency: `frame_to_vision` to the end of the tracker call, `vision_to_actor` to the start of the sample in the session actor, `in_actor` to the emission; `null` without staged samples), `metrics_job_failures` (failed computations of live metrics from the stored session and failed metrics patches, FR-MET-002) and `history_wait_us` (the time that the actor waits for each History commit, see below)), `stream` (WebSocket clients connected/total, subscribers, events sent, lag occurrences and lagged events), `camera` (selected device, its `performance` snapshot and `link`; `performance.forward_overruns` counts samples that the vision thread overwrote before the input loop forwarded them to the session actor), `audio` (the `GET /api/v1/audio` document), `history` (path, file and WAL size, writer queue, commits, failed commits, last commit and error, `problem` (the error of the last save or backup until the next good one, else `null`; NFR-REL-011), `write_us` (the duration of each writer op, see below) and `snapshot_json_bytes` (the byte length of the last `snapshot_json` of a full save)) and `settings` load errors. Built from atomics and short read locks; it never blocks real-time threads.
  - *Added 2026-12-20 (NFR-REL-002, `history-write-timing`).* `history.write_us` and `session.history_wait_us` have `last_us`, `window_max_us` with `window_max_kind`, and `max_us` with `max_kind`. `window_max_us` is the largest value of the last 5 s to 10 s (two buckets of 5 s). `max_us` is the largest value since start. Each value is `null` before the first record. A read does not reset a value. The kinds of `write_us` are `save`, `save_light`, `delete`, `recompute`, `restore`, `import`, `close` and `other` (no `backup` since 2026-12-23: a backup does not use the writer). The kinds of `history_wait_us` are `full` and `light`.
  - *Added 2026-12-21 (NFR-LAT-001, `history-write-outbox`).* `session.history_outbox` shows the write outbox of the session actor (docs/14 §5.2, ADR-025): `in_flight_us` (time since the start of the write in progress, `null` without a write), `held_messages` (messages that wait for a commit), `waiting_commands` (commands that wait for the end of the write) and `limit_count` (how often a slow write stopped the input of the actor since start). `session.history_wait_us` is the time from the start of a write to its answer. The actor does not stop during this time.
  - *Added 2026-12-21 (NFR-REL-002, `windows-write-cost`).* `history.write_phases_us` splits each save (kinds `save` and `save_light`) into three phases, each with the fields of `write_us`: `statements` (the start of the save to the start of the commit), `commit` (the commit without the checkpoint) and `checkpoint` (the WAL checkpoint in the commit, 0 when the commit started none). `history.checkpoints` has `count` and `failed` (the checkpoints of the writer connection), `last_wal_pages` and `last_checkpointed_pages` (the WAL pages before the last checkpoint and the pages that it wrote to the library file) and `wal_pages` (the WAL pages after the last commit). The writer does the checkpoint as SQLite does by default: a passive checkpoint when the WAL has 1000 pages or more.
- Device link (FR-CAP-008, NFR-REL-003, docs/14 §10): `camera.link` and `audio.link` have `status` (`idle`: no capture; `connected`: data arrives; `lost`: capture is wanted and the device is lost, the station retries every 1 s), `device_id`, `present` (the device watcher's presence check of the selected camera, every 500 ms; `null` before the first check), `since_unix_ms`, `losses`, `recoveries`, `retries` (failed opens during the current loss), `last_error`, `last_detection_ms` (time from the last frame or audio to the detection) and `last_outage_ms`.
- Simulator (FR-CAP-011, FR-SIM-002, FR-SIM-003, `19` §4.5). `GET /api/v1/info` has `devices` (`native` or `simulated`) and `scenario` (the scenario name or null). The diagnostics document has `simulator` (the status below, or null).
  - `GET /api/v1/simulator`: `{active:false}` without `--simulate`. Else the scenario summary, `now_us` (scenario time), `phase`, `events`, `camera` (`connected`, `frames_delivered`, `frames_dropped`, `frames_late`, `disconnects`, `half_rate`), `microphone` (`connected`, `disconnects`, `dropout`, `periods`, `samples_lost`) and `session_origin_us` (the scenario time of session time 0, or null).
  - `GET /api/v1/simulator/truth?from_ms&to_ms&step_ms`: the ground truth `oosst.sim.truth.v1`: `shots` (`number`, `t_us`, `onset_us`, `x_mm`, `y_mm`, `score_int`, `score_tenths`), `sounds`, `events`, `av_offset_us`, `session_origin_us`, and with `step_ms` the sampled `path` (`from_us`, `step_us`, `x_mm`, `y_mm`, `phase`; at most 200 000 samples). The three values have 32 bits; a larger value gives 400. Times are scenario µs; session time = scenario time − `session_origin_us`.
  - `POST /api/v1/simulator/events` with one scenario event (`19` §4.4). Its `t_s` is the delay from now. The sound of an injected `neighbour_shot` or `handling_noise` takes its seed from the ordinal of the event in the injected events, not from its time (`19` §4.3). Returns the stored event with its absolute time. 404 without `--simulate`, 400 for an invalid event.
- `GET /api/v1/devices/cameras`: list of cameras with id, name, path, bus, driver, `available`, `diagnostic`, `identity` (`name`, `vendor_id`, `product_id`, `serial`, `product`, `usb_port`, `interface`; FR-CAP-001) and `usb_speed_mbps`. The id is stable (docs/21 Q-CAP-1). `PUT /api/v1/settings/camera` `{device_id}` selects a camera and stores its identity. When the system cannot give the list, the answer is 503 with the reason (*2026-12-25*).
- `GET /api/v1/devices/cameras/{id}/modes`: formats with resolutions and frame rates. `usb` has `speed_mbps` and `budget_mb_s`. `fallback_mode` is the mode in use while the camera does not have its saved mode, else `null` (*2026-12-23*). `start_mode` is the mode that the camera uses or opens in, or `null` for a camera without a mode (*2026-12-31*). Each frame rate has `bandwidth` (`estimate_mb_s`, `budget_mb_s`, `level` = `ok`\|`tight`\|`insufficient`\|`unknown`, and `suggested`: a lower mode that fits, or null; FR-CAP-002, docs/21 Q-CAP-2). When the driver refuses a stream for lack of bandwidth (`ENOSPC`), the capture error names the suggested mode.
- `GET /api/v1/devices/cameras/{id}/controls`: enumerated controls (`13-ui-ux-specification.md` §7.1). Each control has key, name, type (`int` (also 64-bit)\|`bool`\|`menu`\|`int_menu`\|`button`\|`bitmask`\|`unsupported`), min, max, step, default, current, menu items (`index: label`, only the indexes the driver supports), flags (read-only, inactive, grabbed), `disabled_reason` (for example "Inactive while Auto Exposure is on"), `saved_value` and `reapply_error`. While no capture of the camera runs, a read re-applies the stored values first (docs/21 Q-CAP-6). During a capture, a read changes nothing; `reapply_error` is then the result of the last re-apply (*2026-12-25*, `control-reads`).
- `GET /api/v1/devices/cameras/{id}/detection`: setup target detection with the detection settings of the station. It uses the newest image of a running capture, so the camera does not stop. A live frame must have arrived within 100 ms, or within two periods of the delivered rate when this is longer, and at most 1 s (*2026-12-25*); a running pipeline with no fresh frame returns a retryable service-unavailable error, not a second capture attempt. Without an active pipeline, one-shot capture is used. Scale-lock and manual-shot detection share this frame-selection rule. The answer is `{found: false}`, or `{found: true, center_x_px, center_y_px, radius_px, confidence, quality}`. `quality` is `ok`, `low_confidence` (below `gate.min_confidence`) or `too_small` (a disc of less than 60 px, NFR-ACC-003).
- `PUT /api/v1/devices/cameras/{id}/controls/{key}` with `{value}`. The value is checked against the control type (range and step, menu index, bitmask bits; FR-CAP-006). Returns the read-back value. A button takes `null` and returns `null`; a button is never stored.
- `PUT /api/v1/devices/cameras/{id}/mode` `{fourcc, width, height, interval_numerator, interval_denominator}` selects the mode and gives the mode that the driver applied. A mode that the camera does not have gives 400. *Changed 2026-12-24 (`camera-mode-live`):* a running camera stops, gets the mode and starts again. The preview streams stay open, and a session opens its camera again in about 1 s. The gap in the samples is explicit. The mode that the camera already uses does not stop it. During a session, a mode with another image size gives 400, because the scale belongs to one image size.
- `GET /api/v1/devices/cameras/{id}/performance`: setup-pipeline diagnostic snapshot, or `null` before any pipeline has started. Includes `run` (the number of the capture; a new value means that the camera started again, *2026-12-24*), `running`, `elapsed_s`, capture/processing/preview counts and average FPS, `processing_mean_us` (decode and tracking of a frame), `decode_helpers` (the threads that help with the decode now, NFR-PERF-018, *2026-12-26*), driver sequence gaps, pipeline/decode/preview/network drop counters, and the latest processed driver sequence and raw driver timestamp. `rate` (FR-CAP-012) has `requested_fps` (the opened mode), `delivered_fps` (last 2 s), `delivered_pct`, `warn_pct` (`ui.footer.fps_warn_pct`), `low` (below `warn_pct` %) and `high` (above `200 - warn_pct` %; the camera did not apply the frame rate of the mode, *2026-12-20*) and `usb_limit` (`{mode, suggested}` when the open mode needs more than the USB link gives, else `null`, *2026-12-25*; the camera item of `GET /api/v1/readiness` has the same field). `error` is the reason when the capture stopped with an error. `detection` reports the vision worker's detector work since the detection settings (`detector.*`, `d1.*`–`d3.*`) last changed: the active `detector` settings, `calls`, `fused`, `mean_us` per call and, per method `D1`–`D3`, `available`, `runs`, `found` (runs with a candidate), `used` (fused results it contributed to), `mean_us` per run, `unavailable` (configured but not built) and `last` (the newest run, or `null`: `calls_ago`, and `result` with `u`, `v`, `r` in px and `confidence`, or `null` without a disc; FR-DET-014). The worker owns the counters and publishes a copy per frame; reading never blocks it. Clients may derive interval FPS from successive counter snapshots. The raw timestamp is not yet a normalised session mid-exposure time. This diagnostic is not the normative `perf` stream or a scored-session acceptance result. `max_queue_wait_us` is the longest wait of a frame for the vision thread, and `vision_priority_raised` tells whether this thread has its raised priority (NFR-PERF-011).
- `GET /api/v1/devices/cameras/{id}/radius` (*added 2026-12-22, FR-DET-014*): the radius of the valid samples of the last 10 s, or `null` before any pipeline has started. `median_px` and `spread` (IQR / median) are `null` without samples; `max_spread` is the limit of the scale lock (`10` §6.3). `bins` has one entry `[age_ms, min_px, max_px]` for each 20 ms with a sample, oldest first, so one frame with a wrong radius stays visible. The vision thread writes the values into a ring of atomics and never waits.
- `GET /api/v1/devices/audio`: list of inputs. The first two entries are `auto` (the camera's microphone, else the system default) and `default` (the system default input). Each native input has a stable id `mic:<name>`, `name`, `usb_id` (the vendor:product of its USB sound card, when known) and `camera_microphone` (true for the input that belongs to the selected camera). Rules: docs/21 Q-AUD-1. In simulator mode the list has only the simulated microphone.
- `GET /api/v1/devices/sources` (FR-EXT-002, `18` §2): the inputs, listed through the source-adapter interface. Each entry is one adapter with these fields:
  - `kind`: `camera`, `audio`, `simulator` or `sensor`. Simulator mode lists `simulator`. Native mode lists `camera` and `audio`. While `sensors.enabled` is true, each external sensor has one more entry with the kind `sensor`.
  - `devices`: the devices that the adapter finds, with `id`, `name`, `transport` (`v4l2` on Linux, `media_foundation` on Windows, `none` elsewhere, `audio` or `simulator`; the UI shows the name of a camera back end), `available` and `capabilities` (the stream kinds, for example `aim.v1`). `devices_error` tells why the list failed, else null.
  - `status`: `connected`, `battery_pct`, `signal_pct` (null for a wired device) and `errors`. `connected` is true when data arrives, or when the device watcher finds the selected device.
  - `controls`: the controls of the selected devices, with the model of the camera controls: `device_id`, `key`, `name`, `kind` (the camera types and `float`), `unit`, `minimum`, `maximum`, `step`, `default`, `current`, `read_only`, `disabled_reason` and `menu`. The audio controls are `audio.abs_threshold_db` and `audio.refractory_ms`, with the ranges of the settings schema. The camera controls have the values of `GET …/controls`, but a read of this list never writes to the camera (*2026-12-25*, `control-reads`). `controls_error` tells why the station could not read them, else null.
  - `streams`: `device_id`, `kind` (the stream registry entry, `18` §1 X1) and `rate_hz` (the frame rate of the camera mode, or the nominal rate of the kind).
  - `sensor` (*added 2026-12-25, FR-SEN-002, FR-SEN-006*): only in an entry of the kind `sensor`. It has `selected`, `number` (the `source` of the live frames, §3.5.4; null for a sensor that is not selected), `firmware`, `losses` (how often the station lost the device), `clock` and `streams`. `clock` is null before the first samples. It has `method`, `quality`, `offset_known`, `residual_us` (null before 3 pairs), `drift_ppm` and `restarts` (docs/18 §3, FR-SEN-003). Each stream has `kind`, `received`, `lost` (the device or the link lost them), `refused` (wrong time, wrong value or a rate above 1.25 times the declared rate), `dropped_batches` and `dropped_samples` (the queue to the session actor was full) and `measured_rate_hz` (null before 2 s of data). The counts of a physiological kind are null for a client without the role `owner`, except `dropped_batches`: the count of RR intervals is a heart rate (FR-SEN-040).
  - A selected sensor that no transport finds stays in the list with `available: false`. When the search of a transport fails, one entry has no device and has `devices_error`.
- `GET /api/v1/devices/sensors` gives `{enabled, transports}`: the setting `sensors.enabled`, and the ways to connect a sensor that this station has, for example `["simulator"]`. The UI shows no sensor control when `transports` is empty (*added 2026-12-25*).
- `PUT /api/v1/devices/sensors/{id}` (owner, no body) selects a sensor of the list. The station opens it, and opens it again after a loss and after a restart (FR-SEN-002). The answer is 204. Errors: 404 `not_found`; 409 `conflict` while `sensors.enabled` is false, or with 16 selected sensors.
- `DELETE /api/v1/devices/sensors/{id}` (owner) closes a selected sensor within 1 s and forgets it. The answer is 204, or 404 `not_found`.
- `GET /api/v1/audio`: native capture status, `stopped_by_user` (`POST /api/v1/audio/stop` was the last command, so a camera session does not open the microphone, FR-CAP-009), active config (after a stop, `config.device_id` is the stored microphone; the simulated microphone stays), sample rate/count, level dBFS, dropped samples, `input_overruns` (how often the sound card dropped sound because the capture thread was late; null when the audio library does not tell it: a sound server, Windows, the simulated microphone), candidate/overflow counters, `noise_floor_dbfs`, `trigger_dbfs` (effective level max(abs, nf + SNR)), `clock` (`residual_rms_us`, `drift_ppm`, `pairs`, `outliers`, `resyncs`, `period_drops`; FR-CAP-010), `detector` (triggers, candidates, gaps, restarts, aborted, `late_rearms`: the noise after a sound kept the trigger off for more than 500 ms, stale, non-finite samples), `snippets` (policy, stored, evicted, capacity), `fingerprints` (`{dry, live}`: `null`, or `{shots, uses_peak, terms}` of the taught template; FR-SHOT-005), `teach` (`{fire_kind, samples, needed: 5}` of the active teach run, or `null`), `live_fire_mode` (the fire mode of the live shots of the current equipment profile, `09` §5.1b), `last_event`, `recent_events` (the last 20 decisions, newest first), error, `input` (`id`, `name` and `reason` = `selected`\|`camera_microphone`\|`no_camera_microphone`\|`system_default` of the opened input; for the system default input also `device`: `{id, name}` of the microphone that the system uses, or `null` when the system does not tell it, and `moved_from`: `{id, name}` of the microphone at the start of the capture when the system uses another one now, else `null`; FR-CAP-014), `link` (see the device link above) and `timestamp_kind: clock_model`.
- Each decision (in `recent_events` and in the `trigger` event of the `audio` channel) has: `id`, `accepted`, `reason` (English detail), `reason_code` (the normative enum of `09` §5.3, `null` when accepted), `level_dbfs` (= `features.peak_db`), `fire_kind`, `fire_mode`, `onset_us` and `t_shot_us` (µs on the station audio clock), `noise_floor_dbfs`, `threshold_dbfs`, `snr_db`, `features` (`09` §4), `gates` (`G1`…`G7`: `pass`, `fail`, `off` or `skipped`), `similarity`, `similarity_dry`, `similarity_live`, `timing` (`aim_sample`, `timeout` or `immediate`; `09` §5.2), `pos_approx` and `snippet`.
- `POST /api/v1/audio/start`: `{device_id, threshold_dbfs, refractory_ms, av_offset_ms}`. The station validates the values against the settings schema and writes them to the app settings (`audio.abs_threshold_db`, `audio.refractory_ms`, `av_offset_us`), then starts native station capture, independent of browser view. It also stores `device_id` in `audio.device_id` (`auto` as `null`; the simulated microphone is not stored). After a loss the station opens the input again every 1 s until `POST /api/v1/audio/stop`. *Changed 2026-12-17 (change `simple-shot-trigger`):* a request with `fire_mode` gets 400 `invalid_args` that names the removed field (A10). The station labels each candidate live or dry (`09` §5.1b). `POST /api/v1/audio/stop` stops capture and invalidates pending candidates from that run.
- All other detection settings (`audio.*`, `shot.*`) are changed with `PATCH /api/v1/settings/app` and apply live. `PUT /api/v1/audio/preset` `{preset}` writes the bundle of `09` §5.1a and returns the settings.
- `POST /api/v1/audio/what-if` (FR-SHOT-012, `09` §5.3) takes a settings merge patch. Role class: `owner` and `coach`. The station checks the patch with the settings validator (400 with `{"errors": [...]}` when it is not valid). The session actor replays the recorded audio events of the session with the patched settings. The settings and the session do not change. The reply is `{events}`, oldest first. Each event has `id`, `t_us`, `t_onset_us`, `level_dbfs`, `promoted`, `reevaluated`, `old` (`decision` = `accepted`\|`rejected` and `reason`, the recorded decision) and `new` (`decision`, `reason`, `detail`, `similarity` and `gates`; `null` when `reevaluated` is false).
- `GET /api/v1/audio/envelope?since_us=` (FR-SHOT-013, `09` §9): the live envelope of the last 5 s. Role class: `read`. The response is `{rate_hz: 500, window_us: 5000000, records}`. `records` is a list of `[t_us, dbfs]` pairs, oldest first. `t_us` is the time of the record on the station audio clock, the clock of `onset_us`. `dbfs` is the envelope level with 0.1 dB resolution; silence is −120. With `since_us`, the list has only the records after that time. The list is empty when no capture runs.
- `GET /api/v1/audio/snippets/{id}`: the candidate's snippet (`09` §8) as 16-bit mono WAV, from a memory ring of the last 32 snippets (404 when not kept). During a camera session the station also stores snippets as attachments (`GET /api/v1/sessions/{id}/attachments/{aid}`), by `audio.save_snippets`, with at most 300 rejected-candidate snippets per session.
- Teach runs (FR-SHOT-005, `09` §5.1; role class `owner`): `POST /api/v1/audio/fingerprint/teach` `{fire_kind}` starts a teach run of `dry` or `live` and answers the `teach` status (409 when the capture does not run or another teach run is active). `POST /api/v1/audio/fingerprint/teach/finish` trains the fingerprint of that fire kind from the last 10 samples and answers `{fire_kind, fingerprint}` (409 with fewer than 5 samples or without a run). `DELETE /api/v1/audio/fingerprint/teach` cancels the run (204, else 404). `DELETE /api/v1/audio/fingerprint/{fire_kind}` deletes a fingerprint (204, else 404). The station stores the fingerprints in the current equipment profile (`16` §4.1). `fingerprints` and `teach` of `GET /api/v1/audio` are those of the current profile. *Removed 2026-12-17:* the `POST` method of `/api/v1/audio/fingerprint` with `{fire_mode, n_shots}`, and the command `audio.fingerprint.train`.
- Calibration meter (FR-SHOT-013, docs/09 §9): `GET /api/v1/audio` also reports `peak_hold_dbfs` (largest sample magnitude of the last `peak_hold_window_ms` = 1500 ms, core `PEAK_HOLD_WINDOW_US`), `max_dbfs` (since capture start or the last reset) and `peak_resets`. `PUT /api/v1/audio/threshold` `{threshold_dbfs}` changes the trigger level of the running capture without restarting it (400 out of range, 409 when not capturing); `config.threshold_dbfs` then reports the live value. `POST /api/v1/audio/peak/reset` clears peak hold and max (409 when not capturing). Device, refractory and offset still require a restart. Without a running capture, a client stores the values with `PATCH /api/v1/settings/app`; the next start of a session uses them.
- The station decides each candidate with the core gates G1–G7 at the time of `09` §5.2 and sends accepted shots to the session at t_shot (`timing_approx: true` stays until the A/V offset is calibrated).

### 4.2 Settings
- `GET /api/v1/settings` gives the camera store: the selected camera, the saved modes, the control values and the calibrations of each camera (`station-settings.v1.json`, `16` §2). It is not the settings document.
- `GET /api/v1/settings/schema` gives the JSON Schema of the settings document (appendix A).
- `GET /api/v1/settings/app` gives `{settings, sources, load_error}`: the effective settings and the reason when the station could not use a part of the settings file, else `null`.
- `GET /api/v1/settings/trace` and `PUT /api/v1/settings/trace` with `{outside_hold_ms}` (required): station-wide continuous full-canvas exit duration, default 1500 ms, validated 100-10000 ms. The value is `trace.outside_hold_ms` of the settings document, so `PATCH /api/v1/settings/app` and an import change it too. The station gives a new value to the running session and sends it as `trace_settings` on the `state` channel to each client. An invalid value changes nothing. A change during the countdown starts the interval again. *Changed 2027-01-02 (change `trace-hold-one-source`):* before, `PUT` wrote another file, and the value of the settings document had no effect.
- `PATCH /api/v1/settings/app` takes a JSON merge patch (RFC 7386) and returns `{settings, sources}`. A patch with a refused value changes nothing: 400 with `{"errors": […]}`, one entry for each problem. §4.3 tells which layer stores a key.
- *Sources (2026-11-20, FR-SET-012):* both answers of `/api/v1/settings/app` have `sources`, a map from each dotted leaf key that does not have its default to `app` or `equipment`. A key without an entry has the built-in default.
- *Changes of another browser (2026-12-27):* the status poll reads `GET /api/v1/settings/app`. When it finds other values, the settings sections show them, and an edit that is not sent yet stays.
- *Settings file (2026-11-20, FR-SET-011):* `GET /api/v1/settings/export[?equipment=true]` (any role) returns `{schema: "oosst.settings_export.v1", core_version, exported_utc, settings, presets, equipment?}`: the app layer (not the effective settings), the custom and imported preset documents and, with `equipment=true`, the equipment profiles without id, shooter, fingerprints and timestamps. It has no camera device document, no pairing data, and no `camera.device_id`, `audio.device_id` or `av_offset_us`; an import keeps these values of the station. The profiles have no `audio.device_id` either (*2026-12-27*). `POST /api/v1/settings/import[?dry_run=true]` (coach, owner) validates the whole file first: the schema id, the settings layer, each preset and each profile. A file with a problem changes nothing: 400 `invalid_args`, every problem in `details.problems` (`settings: …`, `presets[i]: …`, `equipment[i]: …`). The role check uses the changed keys only; a coach gets 403 `not_allowed` for a change of `network`, `station` or `storage`. The answer is `{changed_keys, presets: {add, skip}, equipment: {add, skip}, dry_run}`. A dry run changes nothing. An import replaces the app layer and adds each preset (source `imported`) and each profile that is not stored with the same content; a profile with a stored name and other fields gets the name `<name> (imported)`. *Refined 2026-12-23.* When that name is stored with other fields too, the name is `<name> (imported 2)`, and so on. A long name becomes shorter, so the suffix stays. A second import of the same file adds nothing, and the same item two times in one file is added once. *Refined 2027-01-02.* The comparison ignores the endings `(imported)` and `(imported 2)`: `X (imported)` is the same profile as `X` when the other fields are equal, and no name gets a second ending. Without this rule, each exchange of files between two stations doubled the list. The station converts the former settings keys of a profile, as it does for the settings layer (A12).

### 4.3 Library resources
CRUD (`GET` list, `GET` one, `POST`, `PATCH`, `DELETE`) for these resources. §4.10 lists the methods that the station has.
- `/api/v1/shooters`
- `/api/v1/equipment`
- `/api/v1/calibration-profiles` (including `GET …/{id}/versions`)
- `/api/v1/targets` (built-ins are read-only)
  *Implementation (2026-11-21, FR-SCO-008):* `GET /api/v1/targets` returns `[{id, name, source: "builtin"|"custom", version}]`, built-ins first. `GET /api/v1/targets/{id}` returns the document. `POST /api/v1/targets` and `POST /api/v1/targets/import` (coach, owner) store a new custom target with the id `custom_<uuid>` (201 with the row). `PATCH /api/v1/targets/{id}` applies a JSON merge patch and adds 1 to `version`. `DELETE /api/v1/targets/{id}` gives 204. `GET /api/v1/targets/{id}/export` gives the document as `<id>.json`. Each write passes the core validator; a refusal is 400 `invalid_args` with the core text in `details.problems`. A change or delete of a built-in gives 409 `conflict`, and so does a change or delete of a target that a phase of the created, running or paused session uses. After the session, the delete is possible: the stored session has a copy of the target.
- `/api/v1/presets`

Shooters, implementation status (FR-PRO-001):
- `GET /api/v1/shooters?include_archived=` returns `{shooters}`, ordered by name. Archived shooters are only in the list when `include_archived=true`.
- `GET /api/v1/shooters/{id}` returns one shooter, also an archived one.
- `POST /api/v1/shooters` `{name, handedness?, dominant_eye?, birth_year?, notes?, prefs?}` creates a shooter and returns it with status 201.
- `PATCH /api/v1/shooters/{id}` takes the same fields and `archived`. `archived: true` archives the shooter and `archived: false` restores it. An absent field keeps its value. `birth_year: null` clears the year.
- A shooter has `id`, `name`, `handedness`, `dominant_eye`, `birth_year`, `notes`, `prefs`, `created_utc` and `archived` (boolean), as in `16` §4.1.
- Validation: `name` is trimmed and has 1–80 characters. `handedness` and `dominant_eye` are `right` or `left`. `birth_year` is 1900–2100. `notes` has 2000 characters or fewer. A new shooter cannot be archived. Unknown fields are refused.
- Errors: 400 `invalid_args` with `details.field` for the refused field, 404 `not_found` for an unknown id.
- `DELETE /api/v1/shooters/{id}` deletes a shooter that nothing uses (204). A shooter with a stored session or an equipment profile stays: 409 `conflict` with the counts `sessions`, `equipment` and `calibration_versions` in `details`. The shooter of the created, running or paused session also stays (409). Archive such a shooter instead, so that its sessions stay readable. *Added 2026-12-22 (`profile-delete`).*

Equipment profiles, implementation status (FR-PRO-002, FR-CAP-007):
- `GET /api/v1/equipment` returns `{equipment, current_id}`, ordered by name. `GET /api/v1/equipment/{id}` returns one profile.
- `POST /api/v1/equipment` `{name, gun_type?, shooter_id?, notes?, projectile_mm?, camera?, detection?, audio?}` creates a profile (201). `PATCH /api/v1/equipment/{id}` takes the same fields. `camera`, `detection` and `audio` replace the stored part.
- A profile has `id`, `shooter_id`, `name`, `gun_type`, `camera`, `detection`, `audio`, `fingerprints`, `projectile_mm`, `notes`, `created_utc` and `updated_utc` (`16` §4.1, §4.7a).
- `PUT /api/v1/equipment/current` `{id}` makes the profile current and applies its settings. It returns 409 while a session is running or paused.
- The current profile holds the camera control values and mode. `PUT …/controls/{key}`, `PUT …/mode` and `PUT /api/v1/settings/camera` store the change in it. In simulator mode the camera change stays in memory.
- `PATCH /api/v1/settings/app` stores the `equip` keys in the current profile and the other keys in the settings file. `GET /api/v1/settings/app` returns the effective settings (app layer, then equipment layer). A `null` resets the key in both layers.
- `session.new` with `input_mode: camera` writes the control values of the current profile to the camera, in the defined order, before the capture opens.
- Validation: as for shooters, plus `gun_type` of `16` §4.1, `projectile_mm` more than 0 and 20 or less, and `detection` and `audio` with only their `equip` settings. Errors: 400 `invalid_args` with `details.field`, 404 `not_found`.
- `PUT /api/v1/equipment/current` also loads the shot fingerprints of the profile and forgets the accepted shots for training (`09` §5.1). G6 and the what-if replay then use only the fingerprints of this profile.
- `DELETE /api/v1/equipment/{id}` deletes a profile that nothing uses (204), with its settings, its fingerprints and its calibration profiles without a version. These profiles stay, with 409 `conflict`: the current profile, the profile of the created, running or paused session, the only profile, and a profile with a stored session or a calibration version (`details` has the counts, as for shooters). A session without an `equipment_id` counts for the default profile. A calibration version is immutable (`10` §8), so its equipment stays. *Added 2026-12-22 (`profile-delete`).*

Calibration profiles, implementation status (FR-CAL-015):
- The endpoints are read-only, except `PATCH …/current` and `PATCH …/{id}`. Calibration changes create versions in the station.
- `POST /api/v1/devices/cameras/{id}/calibration/scale` `{target_id}` measures the scale from one image and stores it. `PUT /api/v1/devices/cameras/{id}/calibration/zero` `{target_id, zero_x_mm, zero_y_mm}` stores a typed zero. Both answer the stored camera calibration (`target_id`, `px_per_nominal_mm`, `image_width`, `image_height`, `zero_x_mm`, `zero_y_mm`, `quality_warning`, `radius_px`). 400 for an unknown target and for an image without a good disc.
- *Changed 2026-12-31 (FR-CAL-012):* when an active session uses the camera and the target, `PUT /api/v1/devices/cameras/{id}/calibration/zero` applies the zero to the session as `POST /api/v1/session/zero` does with `set` and `from_now`. A change that the session refuses gives 409.
- These calls create a version of the current equipment profile and the target, when the selected camera changes: `POST /api/v1/devices/cameras/{id}/calibration/scale` (reason `wizard`), `PUT …/calibration/zero` (`manual`), `POST /api/v1/session/zero` (`nudge` or `manual`) and `POST /api/v1/session/correct-shot` (`last_shot`). A call that does not change the values creates no version. A failed version write returns 500. Simulator mode creates no versions, except the calibration wizard in a library that is not the default library (see below).
- `session.new` creates the empty profile of the equipment and the target when none exists.
- `GET /api/v1/calibration-profiles?equipment_id=&target_id=` returns `{profiles}`, ordered by equipment and target. Both filters are optional.
- `GET /api/v1/calibration-profiles/{id}` returns one profile. `GET /api/v1/calibration-profiles/{id}/versions` returns `{versions}`, oldest first.
- `GET /api/v1/calibration-profiles/current?target_id=&equipment_id=` returns `{profile, version}` for the equipment and the target. Without `equipment_id`, the current equipment profile applies. `version` is `null` for an empty profile.
- A profile has `id`, `equipment_id`, `target_id`, `distance_m`, `print_scale`, `current_version_id` and `created_utc`. A version has `id`, `profile_id`, `created_utc`, `reason`, `params` (the `params_json` of `16` §4.7a) and `parent_id`.
- `PATCH /api/v1/calibration-profiles/current` `{target_id, orientation?: {rotate?, mirror_h?, mirror_v?}, roll_deg?}` (FR-CAL-002, FR-CAL-005) applies the values to the current version of the current equipment profile and the target. It stores the result as a new version with reason `manual` and returns `{profile, version}`. Without a version, the other values come from the app settings and the camera calibration of the selected camera. Values that do not change create no version. The settings schema validates each value (`orientation.rotate` 0, 90, 180 or 270; `calibration.roll_deg` −45 to 45). Errors: 400 `invalid_args` with `details.field`, 409 `conflict` in simulator mode. During a session the change applies from now and no sample is recomputed (*2026-12-27*, `roll-from-hand`).
- Errors: 400 `invalid_args` when `target_id` is missing, 404 `not_found` for an unknown profile or when no profile exists.
- `PATCH /api/v1/calibration-profiles/{id}` `{restore_version_id}` stores the values of an earlier version of the profile as a new version with reason `manual`, makes it current and returns `{profile, version}`. The values that are already current create no version. Errors: 400 `invalid_args` for a version that the profile does not have, 404 `not_found` for an unknown profile, 409 `conflict` while a session is running or paused, in simulator mode, for a profile of another equipment than the current one, and for a version of another camera than the selected one. *Added 2026-12-23 (`calibration-restore`, FR-CAL-015).*
- No route creates or deletes a profile. The station creates the profile of an equipment and a target when it needs it. A version is immutable, so a profile with a version stays; `DELETE /api/v1/equipment/{id}` deletes the profiles without a version.

Calibration wizard, implementation status (FR-CAL-007, `10` §6, `12` §3.5):
- The session actor owns the wizard. These REST endpoints replace the `calib.wizard.*` commands of §3.7 for now.
- `GET /api/v1/calibration/wizard` returns the wizard state `{active, session_id, target_id, storage, wizard, version}`. `storage` is `{stored, message}`: `stored` is false when the station does not store the results, and `message` tells why. `wizard` is the core view: `single`, `steps` (`step`, `status`: `pending`, `active`, `passed` or `skipped`), `current`, `device_check` (`format`, `width`, `height`, `rate`, `rate_ok`, `flicker`, `flicker_ok`, `exposure_manual`, `exposure_priority_off`, `passed`; `null` for a value that is not measured or that the camera does not have), `orientation_phase` (`right`, `up` or `done`), `orientation` (`right_px`, `up_px`, `right_ok`, `up_ok`, `proposal`), `scale_lock` (`samples`, `duration_us`, `median_r_px`, `q1_r_px`, `q3_r_px`, `iqr_r_px`, `spread`, `r_ref_mm`, `s_locked`, `stable`, `warning`), `roll_phase` (`horizontal`, `vertical` or `done`), `roll` (`roll_deg`, `horizontal_samples`, `vertical_axis_deg`, `vertical_samples`, `vertical_ok`, `warning`), `taught` (`live` and `dry`: the shots of each taught fingerprint, during the step `teach_shots`), `samples_used`, `samples_unused`, `finished`, `changed`, `base` (the parameters at the start of the wizard) and `params`. `version` is `null`, except after an accept that stored a version. *Added 2026-12-27 (FR-CAL-017):* the answer also has `trigger`, the last shot sound that a step used, or `null`: `step`, `outcome` (`accept`, `no_target`, `no_result` or `not_good`), `version` (the reason of the stored version, or `null`) and `count` (the number of these sounds in this run). The station sends `accept` after it stored the version. The next accept, retry or skip clears `trigger`.
- `POST /api/v1/calibration/wizard` `{target_id?, step?}` starts the chained wizard, or the one step `step` (`device_check`, `orientation`, `image_quality`, `scale_lock`, `roll`, `tap_test`, `zeroing` or `teach_shots`). Without an active session, it creates a camera session from the `quick_zero_then_free` preset with `target_id` (default: the last target). During a session, `target_id` must be the session target, and the session enters a calibration phase. In a `target_swap` break, only the single step `scale_lock` starts, for the new target, and the session stays in the break (FR-MOD-008, `12` §3.4). *Added 2026-12-24 (`wizard-without-scale`):* the wizard also starts when the camera has no scale for the target. `wizard.scale_missing` is then true until the accept of the scale lock. `…/skip` gives 409 at the scale lock, a single step after the scale lock gives 409, and `DELETE …/wizard` without a scale discards the session of the wizard.
- `POST /api/v1/calibration/wizard/accept` applies the result of the active step and goes to the next step. When the result changes the parameters, the station stores a version with reason `wizard` and returns it in `version`. The version applies from now, also during a session.
- `POST …/retry` clears the measurement of the active step. `POST …/skip` skips the active step without a change.
- `DELETE /api/v1/calibration/wizard` stops the wizard and ends its calibration phase. A session end also stops the wizard. In a `target_swap` break, the stop keeps the break, and the end of the break stops the wizard.
- Each change of the wizard state sends a `calibration.wizard` message with the same state (without `version`) on the `state` channel. The snapshot (§3.4) keeps the latest one.
- Errors: 400 `invalid_args` for an unknown field, step or target; 409 `conflict` when the wizard runs already or does not run, when the step has no result to accept or rejected its result (a low frame rate or flickering light in the device check, a failed vertical verification of the roll step), when the session is not a running camera session or its phase is not free (in a `target_swap` break, when the step is not `scale_lock`), and when a single step after the scale lock starts without a scale. A failed version write returns 500.

Disciplines, implementation status (FR-SES-001, FR-SCO-006):
- `GET /api/v1/disciplines` returns `{disciplines}`: the documents of `data/disciplines.json` in file order. They are read-only.

Comparison results, implementation status (FR-REP-012; added 2026-12-28):
- `GET /api/v1/comparisons` returns `{imported}`: the imported document (`11` §6.2) or `null`. The built-in results are in the core.
- `PUT /api/v1/comparisons` takes a document and replaces the imported one. It returns `{imported}`. A document that is not valid gets 400 `invalid_args` with the reason.
- `DELETE /api/v1/comparisons` removes the imported document (204).

Presets, implementation status (FR-MOD-002, FR-MOD-005; added 2026-11-17):
- The 14 built-in presets of `12` §5 come from the application bundle. They are read-only. Custom and imported presets are in the library table `mode_preset` (`16` §4.2).
- `GET /api/v1/presets` returns an array: the built-in presets in `12` §5 order, then the custom and imported presets ordered by name. Each item has `id`, `name`, `source` (`builtin`, `custom` or `imported`), `discipline`, `start` and `phases` (`kind`, `label`, `shot_kind`).
- `GET /api/v1/presets/{id}` returns the preset document of a built-in or a stored preset.
- `POST /api/v1/presets` takes a preset document and stores it as a new custom preset (201). The station gives it a new id `custom_<uuid>` and writes this id into the document. An `id` in the body has no effect.
- `PATCH /api/v1/presets/{id}` applies a JSON merge patch (RFC 7386) to the stored document of a custom preset: an object merges key by key, `null` removes the key, and each other value replaces the stored value. The id does not change. It returns the row.
- `DELETE /api/v1/presets/{id}` deletes a custom preset (204). A stored session keeps its copy in `mode_preset_json`.
- `GET /api/v1/presets/{id}/export` returns the document with `Content-Disposition: attachment; filename="<id>.json"`.
- `POST /api/v1/presets/import` takes an exported document and stores it with `source: imported` and a new id (201).
- A row has `id`, `name`, `source`, `created_utc`, `updated_utc` and `preset` (the document).
- Validation: the station parses and validates each written document with the core (`Preset::from_json`, which runs `Preset::validate`). Unknown fields are refused (Q-MOD-10). The stored JSON is the document as the core writes it again, so the defaults of the schema are present.
- `session.new` takes a custom preset id in `preset`. The station reads the document from the library and validates it again. The first save of the session writes the preset that the session engine runs to `mode_preset_json`. A later change or delete of the custom preset does not change this copy.
- Errors: 400 `invalid_args` with the core problem text in `message` and one text for each problem in `details.problems`; 404 `not_found` for an unknown id; 409 `conflict` for `PATCH` or `DELETE` of a built-in preset; 503 `unavailable` for a write without a library.
- Roles: the `GET` routes are `read`. `POST`, `PATCH`, `DELETE` and the import are `coach` (§2).

### 4.4 Sessions
- `POST /api/v1/session/correct-shot` `{shot_number?, x_mm, y_mm, scope: from_shot|series|session}` (FR-CAL-011/014, docs/10 §6.6–6.7): moves the current session's last shot that counts (not an excluded or deleted shot) to (x, y); `shot_number` is the record number of the shot that the client shows: 409 when another shot is the last one now, or when the session is discarded; Δ = (x, y) − last shot is applied to the shots and samples in `scope` and to Z for all later samples (camera sessions: the camera calibration zero). Returns `{correction, camera_zero, session}`; 409 when there is no shot or the coordinate is invalid. All clients receive a `correction` message on the `shot` channel with the plan (`dx_mm`, `dy_mm`, `from_us` — `null` for the whole session —, `first_shot`, `scope`, `large`) followed by `state`; they translate their live and ghost traces the same way.
- `POST /api/v1/session/zero` `{change, scope?}` (FR-CAL-012, FR-CAL-014, docs/10 §6.6) changes the zero of the current session. `change` is `{kind: "nudge", direction: "up"|"down"|"left"|"right", step_mm}` or `{kind: "set", x_mm, y_mm}`. `scope` is `from_now`, `series` or `session`; without it, `calibration.default_scope` applies. The answer and the messages are those of `correct-shot`. 400 for an invalid change, 409 without a session or without a camera calibration.
- `POST /api/v1/session/camera-shot` (no body) adds a shot at the target position in one camera image, without a sound. It returns the snapshot. 409 when no camera session runs or when the image has no target.
- Implemented session endpoints (M4, the session actor in `crates/oosst-station/src/session_actor/`):
  - `GET /api/v1/session` returns the snapshot of the current session (§3.4). Important fields: `shot_kind` (the kind of the next shot: `match`, `sighter`, `practice` or `calibration`; not present without a session, FR-LIVE-010, *2026-12-27*), `shooter_id`, `shooter_name` (the shooter name at the session start, for the results board of the hub, FR-HUB-006, *2026-12-20*; a later rename does not change it, a change of the shooter of the session does, FR-SES-013), `equipment_id`, `discipline_id`, `fire_mode` (derived from the shots: `dry`, `air`, `cartridge`, `mixed`, or `null` without a shot; FR-SHOT-015), `shot_delays_us` (`{dry, live}` after a delay change of a stored session, FR-PAR-014), `status`, `elapsed_us` (active time from the core, without pauses), `now_us` (the session clock of every `t_us`; it includes pauses and starts at 0 when the session is created), `preset_id`, `phases`, `timer` (core `timer_view`), `summary` (core totals per kind, phase and series, ring counts, counters, `issf_conform` and the conformity reasons `nonconformities`), `elimination_points` (the match shot numbers after which the core emitted an elimination point, FR-MOD-006; left out when it is empty), `actions` (the commands that the engine accepts now, found by a dry run), `audit`, `shots` (each audio or promoted shot has `t_onset_us` and `av_offset_us` of its decision, *2026-12-23*), `sound_events` (the last 200 shot decisions with reason), `rejections` (count per reason), `episodes`, `episodes_discarded`, `aiming_state`, `current_episode_id`, `projectile_mm`, `discard_at_us`, `target_swap` (`{from, to, profile_id, scale}` while a target-swap break runs, FR-MOD-008; else left out), `swap_skips_without_scale` (left out when 0), `swap_profile_failures` (calibration profiles of target-swap breaks that the library did not store; left out when 0), `faces` (`{target_id, projectile_mm, target}` of each face after a target swap, the first face first; left out without a swap, *2026-12-23*) and `warnings` (`{code, target_id, t_us, message, delay_us?}`; left out when it is empty; `delay_us` is the median of the code `av_drift`, FR-SHOT-014, *2026-12-23*). `zero_proposal` is `{shot_ids, dx_mm, dy_mm, large}` after the calibration shots of a quick zero, else left out (FR-CAL-018, `10` §6.6, *2027-01-01*). `hole_detection` is `{counts, steps, last}` after the first result of the hole detection, else left out (FR-CAL-013, `10` §6.6a, *2026-12-23*): `counts` has the number for each status, `steps` is the number of zero changes, and `last` is `{shot_id, status, hole_mm, delta_mm, confidence, holes, needed, step_mm}`. All new fields have defaults, so older stored snapshots stay readable.
  - `POST /api/v1/session` `{title, target_id?, input_mode, shooter_id?, shooter?, equipment_id?, discipline_id?, preset?, overrides?: {projectile_mm?}, notes?, tags?, conditions?}` is `session.new` (FR-SES-001, FR-SES-008). The snapshot and the session row keep `title`, `notes`, `tags` and `conditions`. A value outside the limits of `16` §4.3 gets 400 `invalid_args` with `details.field` (`title`, `notes`, `tags` or `conditions`). `preset` is a built-in or a custom preset id (§4.3). Without `preset` the station uses `session.default_preset` (`free_training`), which can be a custom preset too. A preset with `start: auto` is RUNNING when the call returns. 400 for an unknown preset, target, discipline, shooter or equipment profile, and for an archived shooter. 409 while a session is RUNNING or PAUSED, and for `input_mode` `camera` without a selected camera or without a scale of the camera for the target. A session in the state CREATED is cancelled, because the new session replaces it. The defaults are `title` "Practice session" and `input_mode` `simulator`.
  - `shooter` `{id, name}` is the shooter of a hub, in place of `shooter_id` (FR-HUB-008). *Added 2026-12-29.* A station that has a shooter with this id uses it and keeps its fields. The session has the name of the hub in `shooter_name` (FR-SES-013). Another station creates the shooter with this id and this name. `id` has 1–64 characters: ASCII letters, digits, `-` and `_`. 400 for `shooter` together with `shooter_id`. A refused request creates no shooter.
  - Without `target_id`, the target of the discipline applies, else `issf_10m_air_pistol`. Without `equipment_id`, the current equipment profile applies. An `equipment_id` that is not current becomes current before the session opens, so its settings apply (`PUT /api/v1/equipment/current`). *Changed 2026-12-17 (change `simple-shot-trigger`):* a request with `fire_mode` gets 400 `invalid_args` with `details.field` `fire_mode` and creates no session (A10).
  - `projectile_mm` of the snapshot is the effective diameter: `overrides.projectile_mm` > equipment `projectile_mm` > discipline `projectile_diameter_mm` > target default (FR-SCO-006). A target swap between phases keeps these sources. *Added 2026-12-23:* `GET /api/v1/history/sessions/{id}` gives the `target` with this diameter as `default_projectile_diameter_mm`.
  - The snapshot and the session row keep `shooter_id`, `equipment_id`, `discipline_id` and `fire_mode`. Each shot has its own `fire_mode`. The shot decision uses the one gate set, the delay of the fire kind of the candidate and the fingerprints of the current equipment profile (FR-SHOT-004, FR-SHOT-007, `09` §5.1b).
  - `POST /api/v1/session/action` `{name, args}` runs one §3.7 command: `session.start`, `session.cancel`, `session.pause`, `session.resume`, `session.end`, `session.preview {on}`, `session.sighter {on}`, `session.phase.next`, `session.discard {confirm}`, `session.discard.undo`, `timer.skip`, `timer.extend {seconds}`, `target.confirm`, `shot.undo`, `shot.delete {shot_id}`, `shot.restore {shot_id}`, `shot.set_kind {shot_id, kind}`, `shot.exclude {shot_id}`, `shot.include {shot_id}`, `shot.promote {sound_event_id}`, `session.update`, `calib.mpi_zero` (§3.9) and `sim.shot`. It returns the snapshot, or 409 with the reason text when the engine or a gate refuses the command. A refused shot decision is still logged as a sound event.
  - `GET /api/v1/presets` lists the bundled presets, then the custom presets (`id`, `name`, `source`, `discipline`, `start`, `phases`). `GET /api/v1/presets/{id}` returns one preset document. See §4.3 for the preset library.
  - Shot records: `id` is the engine shot id (`shot_id` in commands). `number` is the stable record number (`id + 1`), which is the history key and the replay URL. `display_number` is the renumbered number in the shot kind (null while deleted, docs/12 §4).
  - Messages of this implementation (JSON, `type` is the message kind): `shot.created`, `shot.updated`, `shot.metrics_patch` and `correction` on `shot`; `sound` (one shot decision with `reason`); `episode.start` and `episode.end` (with `stored`) on `episode`; `timer` (4 Hz), `signal.cue` (§3.9) and `session.event` (phase, window, status and audit effects of the engine) on `timer`; `state` on `state`.
- `GET /api/v1/sessions?shooter_id=&discipline_id=&target_id=&from=&to=&q=&limit=&cursor=`
- `GET /api/v1/sessions/{id}` (metadata + summary). `PATCH` updates title, notes, tags, conditions and the shooter. `DELETE /api/v1/history/sessions/{id}` deletes the session (below).
- `PATCH /api/v1/sessions/{id}` `{title?, notes?, tags?, conditions?, shooter_id?}` (FR-SES-008, FR-SES-013). *Added 2026-11-18, `shooter_id` 2026-12-29.*
  - A field that the body does not give keeps its value. An unknown field gets 400 `invalid_args`.
  - The core validator checks the limits of `16` §4.3. A refused field gets 400 `invalid_args` with `details.field`.
  - `shooter_id` is the id of a shooter of the library, also of an archived one, or `null` for no shooter. The station sets `shooter_id` and `shooter_name` of the session. Another value gets 400 `invalid_args` with `details.field` `shooter_id`, and the request changes nothing. `session.update` (§3.7) does not have this field.
  - When the session actor holds the session, the actor makes the change, also for an active session (A5). Every client then gets the new `state`. Else the history writer changes the stored snapshot and the session columns in one transaction.
  - It returns `{id, title, notes, tags, conditions, shooter_id, shooter_name}`. Errors: 404 `not_found` for an unknown session, 409 `invalid_state` for a discarded session.
  - `GET /api/v1/sessions?q=` finds the session by a tag. `GET /api/v1/history/sessions` has `notes`, `tags` and `conditions` for each session.
- `GET /api/v1/sessions/{id}/shots?include_deleted=` and `/series`, `/phases`, `/episodes`, `/sound-events`, `/annotations`, `/audit`
- `/api/v1/sessions/{id}/annotations` (FR-COACH-005). *Added 2026-11-18.*
  - `GET` lists the rows of §3.9 in the order of creation.
  - `POST` `{shot_number?, t_us?, text}` adds a row and returns it with status 201. `shot_number` is the shot number in the session, as in `correct-shot`, `exclude-shot` and `recalibrate`. The history writer finds the shot row. The row keeps the row id in `shot_id` and the number in `shot_number` (§3.9).
  - `PATCH …/annotations/{annotation_id}` `{text}` changes the text and returns the row.
  - `DELETE …/annotations/{annotation_id}` deletes the row and returns `{id, session_id}`.
  - The roles are owner and coach for the writes (§2). The session actor runs a change of the session that it holds (A5). The history writer runs the changes of the other stored sessions. Each change goes to every client on the `notes` channel (§3.9).
  - Errors: 400 `invalid_args` with `details.field` (`text` or `t_us`) for a value outside the limits of `16` §4.3, 400 for an unknown field, 404 `not_found` for an unknown session, shot number or annotation, 409 `invalid_state` for a discarded session.
- `POST /api/v1/sessions/{id}/recompute` with optional `{params:{control_time_ms:…}}`. Returns a job result.
- `POST /api/v1/sessions/{id}/correct-shot` `{shot_number, x_mm, y_mm, scope: from_shot|series|session}` (FR-CAL-011, FR-CAL-014, docs/10 §6.7) corrects a shot of an ended or recovered session. The history writer runs it, not the session actor. The core plans the correction with the corrected shot as the last shot. The writer moves the stored shots and samples in scope by Δ, stores the `last_shot` versions and their events (`16` §4.7a), and runs the recompute job in the same transaction. It returns `{correction, versions, recompute}`. Errors: 404 for an unknown session or shot, 409 for a session that is created, running, paused or discarded (use `POST /api/v1/session/correct-shot`), 400 for an invalid correction. When the session actor still holds the ended session, the actor runs the job and loads the stored session again (A5).
- `POST /api/v1/sessions/{id}/exclude-shot` `{shot_number, excluded}` (FR-SES-005, docs/12 §1) excludes a shot of an ended or recovered session from statistics (`excluded: true`), or includes it again (`excluded: false`). *Added 2026-11-12.*
  - The core sets the status and the counted values. The station writes an `exclude` or `include` audit entry, the summary and the rows in one transaction.
  - It returns `{session_id, shot_number, status}`.
  - Errors: 404 for an unknown session or shot, 409 for a session that is created, running, paused or discarded (use `shot.exclude` and `shot.include`), 400 when the status refuses the change, for example a deleted shot or a shot that is already excluded.
  - When the session actor still holds the ended session, the session engine makes the change, as for `shot.exclude` (A5).
- `POST /api/v1/sessions/{id}/set-kind` `{shot_number, kind}` (FR-SES-011, docs/12 §4) changes the kind of a shot of an ended or recovered session. `kind` is `match`, `sighter`, `practice` or `calibration`. *Added 2026-11-18.*
  - The core numbers the shots again, with the series sizes and the policies of the stored preset, and derives the summary. The station writes a `change_kind` audit entry, the summary and the rows in one transaction.
  - It returns `{session_id, shot_number, kind}`.
  - Errors: 404 for an unknown session or shot, 409 for a session that is created, running, paused or discarded (use `shot.set_kind`) and for a session without a stored preset, 400 for an invalid body.
  - When the session actor still holds the ended session, the session engine makes the change, as for `shot.set_kind` (A5).
- `POST /api/v1/sessions/{id}/recalibrate` `{shot_number?, scope: from_shot|series|session, change?: {orientation?, roll_deg?, s_locked?}, version_id?}` (FR-CAL-014, FR-DATA-007, docs/10 §6.7) applies a change, or the earlier version `version_id` of the session's calibration profile, to an ended or recovered session. Give `change` or `version_id`, not both. `shot_number` selects the series or the first shot (default: the last valid shot). The station adds the versions and events (`16` §4.7a), recomputes the samples and shots in scope from the raw detections, writes an audit entry and runs the recompute job in the same transaction. It returns `{scope, first_shot, from_us, versions, moved_shots, recompute}`. Errors: 404 for an unknown session or shot, 409 for a session that is created, running, paused or discarded, and for a session without raw detections (use `POST …/correct-shot`), 400 for an invalid request or a version of another profile.
- `DELETE /api/v1/history/sessions/{id}` (FR-REP-008, `16` §4.6) deletes an ended or recovered session from History. The history writer sets `status='discarded'` and `discard_after_utc` = now + `session.discard_undo_s` (default 10 s). The stored snapshot keeps the earlier status. The session leaves the History lists at once. A writer timer deletes the session with its shots, streams and audit entries when the window expires. A restart in the window deletes it at startup. It returns `{id, discard_after_utc, undo_ms}`. Errors: 404 for an unknown or deleted session, 409 for a session that is created, running or paused. When the session actor still holds the ended session, the actor runs the job and closes the session, so its next save cannot write the session again (A5).
- *Session files (2026-11-21, FR-DATA-004, FR-DATA-005):* `GET /api/v1/history/sessions/{id}/export.oosst` (any role) gives the session file (`application/vnd.sqlite3`, `<title>.oosst`). `POST /api/v1/history/import[?on_conflict=replace|copy]` (owner) takes the file as the body (at most 1 GiB) and answers `{status: "imported"|"replaced"|"copied"|"identical", id}`; *(2026-11-28, `import-as-copy`)* `copy` imports the session as a new session with new ids, and `id` is the new session id; another `on_conflict` value gives 400 `invalid_args`; 409 `conflict` with `details {id, stored: {title, started_utc}, file: {title, started_utc}}` when the library has the session with other content; 400 `invalid_args` for a file that is not an OOSST library, has a newer schema version or does not hold exactly one session. A failed write rolls the import back. *(2026-12-04, `import-held-session`)* `on_conflict=replace` for the created, running or paused session gives 409 `invalid_state`; end the session first. When the session actor holds the ended session, the actor runs the import and then loads the stored session again (A5).
- `POST /api/v1/history/sessions/{id}/restore` (FR-REP-008) undoes the delete while the window is open and puts the earlier status back. It returns `{id, status}`. Error: 404 when the session is not deleted from History or the window has expired.
- Implementation status: `GET /api/v1/sessions` (all filters; `limit` 1–500, default 100; a `cursor` that is not a `next_cursor` gives 400; the response is `{sessions, next_cursor}`), `GET /api/v1/sessions/{id}` (columns of `16` §4.3 plus `counts` of stored rows), the row lists `/shots` (with `metrics` from `shot_metric`), `/series`, `/phases`, `/episodes` (each row has `metrics`: `{duration_s, last, whole}` with the `11` §3.1 hold metrics for a stored non-shot episode, and `null` for other episodes; `11` §3.4), `/sound-events`, `/audit` and `/streams`, `…/streams/{stream_id}/chunks` (uncompressed payloads, Q-DATA-10), `…/attachments/{aid}`, and `POST …/shot-delay` with `{delay_us, fire_kind?}` (FR-PAR-014; −20000 to 20000 µs; with `fire_kind` (`dry` or `live`) only the audio shots of that fire kind move, without it all audio shots move; the session stores `shot_delays_us`; the answer has `delay_us`, `fire_kind`, `moved`, `skipped` and `recompute`; owner role; 400 range or fire kind, 404 unknown, 409 active), `POST …/recompute` with `params.control_time_ms` (the job result has `session_id`, `computed_with`, `control_ms`, `shots`, `changed_shots`, and `from_raw`: true when the job recomputed the positions from raw detections; 404 unknown, 409 active, 400 invalid control time). `PATCH` is implemented (see above). `/annotations` is implemented (see above). §4.10 lists all routes. JSON columns are returned without the `_json` suffix.

### 4.5 History and analytics
These routes only read.
- `GET /api/v1/history/sessions` lists the saved sessions, the newest first (without a limit since 2026-12-23), with dates/status/group summaries, `target_name` (the name in the stored copy of the target, or `null` when the copy cannot be read; FR-REP-013, added 2026-12-30), `discipline_id`, `preset_id`, `preset_name`, `shooter_id` and `fire_mode` of each session (`dry`, `air`, `cartridge` or `mixed`, derived from its shots; null when the session has none; FR-REP-001, FR-HIST-001 scope filters).
  - *Added 2026-11-15 (FR-PAR-019).* The list rows and the detail have `lane`: `{name, number}` from the session settings snapshot (`16` §4.3), or `null` for a session without a snapshot.
- `GET /api/v1/history/progress` (FR-HIST-002…004) returns one entry per listed session with `id`, `title`, `date` (UTC day of the start), `started_utc` (ISO-8601 UTC start time, for the time order of the sessions of one day; added 2026-12-16, an additive field), `shooter_id`, `discipline_id`, `preset_id`, `preset_name`, `input_mode` (`camera` or `simulator`; FR-HIST-006, added 2026-12-30), `fire_mode`, `shots`, `dry_shots` (the shots with the fire mode `dry`; an older session counts all its shots with its session fire mode; added 2026-12-17, FR-HIST-004), `result_shots` (the shots of the totals: match shots, else practice shots; `shots` also has the sighters; added 2026-12-23), `total_tenths`, `average_tenths`, `series_tenths`, `mean_radius_mm` (the result shots on the target of the last result shot, `11` §4), `complete` and `metrics` (mean of each stored shot metric of the valid shots, without the follow-through values of shots with recoil, `11` §2.5). `total_int`, `average_int` and `series_int` are the values of `total_tenths`, `average_tenths` and `series_tenths` in whole points *(2026-12-27, `score-display`)*.
- `GET /api/v1/history/sessions/{id}` returns the saved snapshot, target definition and group analysis, `calibration_profile_id` (or `null`), `lane` and `raw_detections` (true when the session has a raw frame and calibration events, so `POST /api/v1/sessions/{id}/recalibrate` can recompute it; false allows only a zero correction) and `shot_delays_us` (the delay of each fire kind that the session used, from a change after the fact or from its stored settings; added 2026-12-27).
- `GET /api/v1/history/sessions/{id}/traces?shots=1,2&before_ms=1000&after_ms=500` (FR-REP-004, FR-PAR-004) returns `{traces: [{number, t_us, x_mm, y_mm, points}]}` with the samples of each shot in [t_us − before_ms, t_us + after_ms]; `before_ms` and `after_ms` are 0–10000 (defaults 1000 and 500), at most 200 shots, 404 for an unknown shot, 400 for a bad query.
- `GET /api/v1/history/sessions/{id}/episodes/{number}` (FR-REP-005) returns `{episode, points, metrics}` for a stored non-shot episode (`episode.target_id` is the target of the episode; after a target swap it is the later face, *2026-12-24*; 404 for an unknown episode, a shot episode or an episode without samples).
- `GET /api/v1/history/sessions/{id}/shots/{number}` returns that shot, recorded episode points through follow-through, shared-core trace analysis, a `complete` flag and `audio` (FR-REP-003): `{envelope: [{t_us, level_dbfs}], events: [{t_us, decision, reason}]}` for the window from the episode start to the end of the post-shot window, with the maximum level per 10 ms (floor −120 dBFS), or `null` when the session has no `audio.env.v1` stream. Missing IDs/shot numbers return 404.
- `GET /api/v1/history/sessions/{id}/metrics?control_ms=1000` returns the shared metric definitions and per-shot metrics. The shot endpoint accepts the same validated 200..5000 ms control window and additionally returns `metrics`, gap-aware `timeline` (integer score tenths, nominal distance/speed/X/Y, relative seconds) and a 10 ms sampled `shift` curve. Invalid windows return 400. Session detail includes interval timing statistics and group R50/sample-SD statistics. These measurements are computed on read without mutating recorded data. Raw diagnostics remain separate from the smoothed/forward-hold metric subset.
- `GET /api/v1/history/results?from=&to=` gives the results of the sessions that started in a time range, for the ranking of a day (FR-HUB-011). *Added 2026-12-29.*
  - `from` (inclusive) and `to` (exclusive) are ISO-8601 UTC times. The route needs both, else 400.
  - The answer is `{sessions, unreadable}`. Each session has `id`, `title`, `status`, `started_utc`, `lane` `{name, number}`, `shooter_id`, `shooter_name` (the present name in the library), `discipline_id`, `preset_name`, `input_mode` (`camera` or `simulator`; FR-HUB-026, added 2026-12-30), `summary` (docs/12 §7) and `shots` with `number`, `kind`, `status`, `counted_int`, `counted_tenths` and `inner_ten`. The newest session is first. `unreadable` is the number of sessions whose data the station cannot read (A10).
- `GET /api/v1/sessions/{id}/stats?scope=session|series:<n>|phase:<id>&kinds=match,sighter&control_ms=`: the group statistics and the metric aggregates of a part of a session. *Added 2026-12-22 (`planned-routes`).*
  - The answer is `{session_id, scope, kinds, control_ms, statistics}`. `statistics` is the result of the core function that the UI uses for a session (A2, FR-MET-005).
  - `scope` is `session` when the query does not have it. `<n>` is `statistics.series[].number` of the answer for `scope=session` with the same `kinds`. `<id>` is the `id` of a row of `/phases`.
  - `kinds` is a comma-separated list of `match`, `sighter` and `practice`. Without it, the answer has these three kinds. A calibration shot and an excluded shot are not in the results, so `calibration` gets 400 `invalid_args`.
  - `control_ms` is the control time of the metrics, as in `/metrics`.
  - An unknown session, series or phase gets 404 `not_found`.

### 4.6 Streams
- `GET /api/v1/sessions/{id}/streams`: stream list with metadata. Only the role `owner` gets the streams with the tag `physiology` (FR-SEN-040); for another role, the chunks route of such a stream gives 404.
- `GET /api/v1/sessions/{id}/streams/{stream_id}/chunks?t_from_us=&t_to_us=`. Returns `application/vnd.oosst.chunks`: a concatenation of chunk blobs (`16-data-model-and-storage.md` §5.1), each prefixed by its byte length as a **u32 little-endian**.
- `GET /api/v1/sessions/{id}/aim?t_from_us=&t_to_us=`: the aim samples from **storage** as a plain sequence of 20-byte live records (§3.5.1), **without** a batch header, for gap recovery and late joiners. Recovery is time-based because sequence numbers are memory-only. *Added 2026-12-22 (`planned-routes`).*
  - The content type is `application/vnd.oosst.aim-records`. The answer has each record with `t_from_us` ≤ `t_us` ≤ `t_to_us`, in time order. An omitted limit is open.
  - Each processed camera frame has a record (`16` §5.3). A rejected frame has no position (`x_mm` and `y_mm` NaN) and has its reason flags. A valid sample that is in no trace has the flag `OFF_TRACE`.
  - A trace break is a record without a position and with the flag `REJECTED` only.
  - The station commits samples at least each `storage.stream_flush_ms`. Thus the newest samples of a running session can be missing.
- `GET /api/v1/live/aim?epoch=&from_seq=&to_seq=`: live samples from the in-memory buffer only. *Added 2026-12-22 (`planned-routes`).*
  - The content type is `application/vnd.oosst.aim-batches`: a sequence of batches (§3.5.1). A new batch starts at a new episode, after a sequence number that is not a sample, and after 512 records. The length of a batch is 28 bytes plus 20 bytes for each record.
  - The range stops at the newest sample. The samples are final, as for a client with `spike_delay` true: a spike has no position, and the sample that waits for its spike decision is not in the answer.
  - Another epoch, or a `from_seq` before the buffer, gets 410 `gone` with `details.reason` `epoch` or `expired`. The client then reads the time range from storage.

### 4.7 Attachments, export and import
- `GET /api/v1/sessions/{id}/attachments/{aid}` (for example audio snippet WAV). An attachment with a type other than `audio/wav` is a download (`application/octet-stream`, `Content-Disposition: attachment`), because an imported session can have each content (NFR-SEC-003).
- `GET /api/v1/history/sessions/{id}/export.oosst` gives the session file (§4.4). The UI makes the other export formats in the browser (`13-ui-ux-specification.md` §8).
- `POST /api/v1/history/import` takes a session file (§4.4). `POST /api/v1/settings/import` takes a settings file (§4.2).

### 4.8 Pairing
- `POST /api/v1/pairing/start` (owner) with `{role: coach|viewer}`: returns `pin`, `qr_payload`, `qr_svg` and `expires_at`. `qr_payload` is `http://<host>:<port>/pair#t=<one-time token>`. The fragment does not go to the server or to a log. `qr_svg` is an SVG image of `qr_payload`, made on the station, so the UI needs no QR library.
- `DELETE /api/v1/pairing` (owner) ends the open pairing (FR-NET-014): its PIN and its one-time token stop working at once. It returns `{ended}`, `false` when no pairing was open. *Added 2026-12-27.*
- `POST /api/v1/pairing/complete` (public) with `{pin|one_time_token, client_id, client_name}`: returns the client token with the role fixed by the owner, and sets the token cookie (§2). A body that names a role gets 400 `invalid_args`. The `client_id` of the owner of a headless station gets 409 `is_owner`, and the pairing stays open (*2026-12-25*, FR-NET-012). Attempts are limited (§2).
- `GET /api/v1/pairing/claim` (public): `{open, closes_in_s}`. `open` is true while a client can claim the role `owner` (§2, owner claim). `closes_in_s` is the time in seconds until the window closes, else `null`. *Added 2026-12-20.*
- `POST /api/v1/pairing/claim` (public) with `{client_id, client_name}` (the same rules as `complete`): 201 with `client_token`, `role` `owner` and `client_id`, and the token cookie. Errors: 429 `rate_limited` (the attempt limit of the PIN, checked first), 400 `invalid_args` (another body, for example one that names a role), 409 `claim_closed` (no `--headless`, the window closed, or an owner client exists) and 503 `unavailable` without a library. Both responses have `Cache-Control: no-store`. *Added 2026-12-20.*
- `GET /api/v1/pairing/me` (public) gives `{client_id, client_name, role}` of the client token in `Authorization: Bearer`, for each peer, also a loopback peer. A missing, unknown or revoked token gets 401 `unauthorized`. The cookie is not read. The answer has `Cache-Control: no-store` and sets the token cookie again (§2). A hub uses this route to find a revoked token (FR-HUB-003). *Added 2026-12-20.*
- `GET /api/v1/pairing/clients` and `DELETE /api/v1/pairing/clients/{client_id}` (owner). Each client has `client_id`, `client_name`, `role`, `created_utc`, `last_seen_utc` and `connected`.
- Details of these routes, and `GET /api/v1/network` (owner):
  - `GET /api/v1/pairing/clients` returns `{clients: [...]}`, ordered by `created_utc` and `client_id`. `connected` is true while the client has an open WebSocket. A row has no token and no hash. The response has `Cache-Control: no-store`.
  - `DELETE /api/v1/pairing/clients/{client_id}` returns `{client_id, closed_sockets}`. The station first removes the token from memory, then closes the sockets of the client with `error` `revoked`, then deletes the row. So the token stops working before the answer. An unknown `client_id` gets 404 `not_found`. When the row delete fails, the answer is 500 `internal`; the token stays refused until the station stops.
  - Pairing events go on the `log` channel (§3.5), so the owner clients can show a toast (FR-UI-004). *(Refined 2026-11-15.)* Only `owner` connections get them. A `coach` or `viewer` connection gets a `withheld` message in place of each event (§3.9). The types are `pairing.paired` (`client_id`, `client_name`, `role`, `replaced`), `pairing.ended` after the 5th wrong PIN or token (`reason: "failures"`, `failures`, `role`, `client_name` and `ip` of the last attempt) and `pairing.revoked` (`client_id`, `client_name`, `role`, `closed_sockets`). Each event has `level` (`info` or `warning`). An event has no PIN and no token.
  - One pairing is open at a time. A new start ends the open pairing. A pairing ends after one success, after `network.pairing_ttl_s`, after the 5th wrong PIN or one-time token, and after a cancel of the owner.
  - `start` also returns `role` and `ttl_s`. `expires_at` is ISO-8601 UTC. The PIN has 6 digits. The one-time token and the client token are 128 random bits in base64url without padding.
  - The host of `qr_payload` is `network.qr_host` when the station has that host now. Else it is the first LAN host name of the rank order (ADR-016), else the `Host` of the request. Thus a virtual interface such as `docker0` is not the default.
  - `complete` returns `client_token`, `role` and `client_id`. Send `pin` or `one_time_token`, not both. `client_id` has 1 to 64 letters, digits, `-` or `_`. `client_name` has 1 to 64 characters. The body has at most 4 KiB.
  - `complete` errors: 429 `rate_limited` with `Retry-After: 1` (checked first, for each request), 400 `invalid_args` with `details.field` (`role` when the body names a role), 404 `not_found` when no pairing is open, 401 `unauthorized` with `details.remaining` for a wrong PIN or token (`remaining` 0: the pairing ended), and 503 `unavailable` without a history library.
  - The station keeps the last attempt time of at most 256 IP addresses. When the table is full of addresses of the last second, a new address gets 429.
  - Both responses have `Cache-Control: no-store`. No log line has the PIN or a token.
  - `GET /api/v1/network` returns `{lan_enabled, mdns, mdns_state, port, station_id, urls, addresses, qr_url, qr_svg, qr_host, qr_host_available, firewall, restart_required}` with `Cache-Control: no-store`:
    - `lan_enabled` is the state of the running station: true when it bound `0.0.0.0` at start.
    - `mdns` is true while the station advertises `_oosst._tcp`. `mdns_state` is `{state: "advertising", service_type, instance, host}`, `{state: "off", reason}` (`lan_off`, `mdns_off` or `not_started`) or `{state: "failed", error}`. *Added 2026-12-20 (FR-HUB-002):* a hub gives the reason `hub_mode` (§1).
    - `urls` has one `http://<IPv4 address>:<port>/` for each LAN address (`14` §9), then `http://<host>.local:<port>/` while `mdns` is true. It is empty while LAN access is off.
    - `urls` is in the rank order of ADR-016. These fields belong to it:
      - `addresses`: one entry for each URL of `urls`, in the same order: `{url, host, interface, kind}`. `host` has no port. `interface` is the interface name, or `null` for a host name. `kind` is `default_route`, `lan`, `virtual`, `mdns` or `host_name`.
      - `qr_url`: the URL in the QR code. It is `http://<network.qr_host>:<port>/` when the station has that host now, else the first URL, else `null`. `qr_svg` is an SVG QR code of `qr_url`.
      - `qr_host`: the stored `network.qr_host`, or `null`.
      - `qr_host_available`: false when `qr_host` is set and the station does not have that host now, else true.
    - `station_id` is the station id, else `null`.
    - *Added 2026-12-11 (FR-NET-001, `windows-native-texts`).* `firewall` is `null` outside Windows. On Windows it is `{system: "windows", program, profile: "private", commands}`. `program` is the path of the running `oosst-station.exe`. `commands` has two `netsh advfirewall` commands for an administrator: the first deletes each rule of the program (a "Cancel" in the Windows prompt makes block rules, and a block rule wins over an allow rule); the second adds an inbound allow rule `OOSST station` for the program on private networks, for all protocols (TCP for HTTP, UDP 5353 for mDNS). The station does not change a firewall rule itself: the per-user install has no administrator rights.
    - `restart_required` is true when the stored `network.lan_enabled` or `network.mdns` differs from the value at start.

### 4.9 Hub stations
*Added 2026-12-20 (FR-HUB-002, ADR-023, `multi-station-hub` task 1.2).* Only the hub (`--hub`) serves these routes. A station refuses each of them with 409 `{"error":{"code":"not_supported_in_station_mode",…}}` and opens no connection. Diagnostics count this refusal in `security.rejected_hub_mode`, and the log has a warning.
- `GET /api/v1/hub/stations` (read) gives `{stations, discovery, relay, range, collect}`.
  - `stations` is sorted by `lane`, then by `station_id`. Each entry is `{station_id, name, lane, address, port, state, last_seen_unix_ms, source, paired, collect, clock_difference_ms}`. `clock_difference_ms` is the clock of the station minus the clock of the hub, from the identity check of each 15 s. It is 0 when the station time is between the request and the answer, and `null` for an older station or a station that does not answer (*2026-12-24*). The answer also has `time_unix_ms`, the clock of the hub, and `core_version`, the version of the hub (*2026-12-31*): a page with another version asks the user to load it again. `paired` is true while the hub has a token of the station (FR-HUB-003, *2026-12-20*); the UI shows false as "Not paired". `state` is `online` or `offline`. `last_seen_unix_ms` is the time of the last answer of the station (0 for a stored station that the hub did not reach after its start). `source` is `mdns`, or `manual` for a station that the user added. A manual station stays `manual` when mDNS finds it too.
  - `discovery` is `{state: "browsing", service_type}`, `{state: "off", reason}` (`lan_off` or `mdns_off`) or `{state: "failed", error}`, with `ignored_records`, `identity_mismatches` and `duplicate_stations`. *Added 2026-12-23:* `duplicate_stations` has `{station_id, name, lane, address}` of each station that mDNS found with the station id of another online station. The list keeps the first station; when that station goes offline, the list shows the other one.
  - `relay` has the counters of the relay (FR-HUB-004, *2026-12-20*): `connections` (browser clients that the relay connected to a station), `open` (connected now), `lost` (station connections that failed or closed while the browser client was connected) and `refused_messages` (browser messages that the relay refused).
  - `range` has the counters of the range commands (FR-HUB-005, *2026-12-20*): `commands` (range commands that the hub sent), `applied` (lanes that applied a command), `refused` (lanes that refused a command, or that the hub did not send to) and `failed` (lanes that did not answer, or gave an answer that is not valid).
  - `collect` has the counters of the collection (FR-HUB-007, *2026-12-20*): `imported` (sessions that the hub imported or replaced), `conflicts` (sessions that changed on the hub and on the station) and `failed` (lists, downloads or imports that failed).
  - `collect` of a station (*2026-12-23*) is `{failed, conflicts, error}`: the sessions that wait for a new try, the open conflicts, and the last error or `null`. The tile of the lane shows them.
  - The class is `read` because the list only reads. A `viewer` of the hub sees the lanes in the hub grid too (FR-HUB-004).
- `POST /api/v1/hub/stations` (owner) with `{url}` adds a station by its address, for example `{"url": "http://192.168.1.21:8080/"}`. The answer is the entry of the station, with `paired`.
  - The URL must be `http://`, a host (an IPv4 address, an IPv6 address in brackets or a host name) and an optional port (default 80), with an optional `/` at the end. A user, a path, a query or a fragment gives 400 `invalid_args`.
  - The hub resolves a host name once, in at most 5 s (*2026-12-31*). Each address must be loopback, private or link-local (§1), else the answer is 400 `invalid_args` with `details.address`. The hub opens no connection to that address, logs it and counts it in `security.rejected_hub_address`.
  - *Added 2026-12-23.* 409 `duplicate_station_id` with `details.address`: another running station of the list has the same station id, for example after a copy of its library or of its SD card. The list does not change. `epoch` of `GET /api/v1/info` tells two stations from one station with two addresses.
  - The hub reads `GET /api/v1/info` of the station with HTTP/1.1. The connect time-out is 3 s, the total time-out is 5 s and the body limit is 64 KiB. The hub follows no redirect and reads no proxy variable.
  - Errors: 502 `station_unreachable` when the connection fails or the name has no address; 504 `station_timeout` when the station does not answer in time; 502 `station_invalid_answer` with `details.reason`: `redirect` (a 3xx answer), `status` (another status than 200), `too_large`, `not_json`, `not_a_station` (`mode` is not `station`, for example another hub), `no_station_id` or `no_lane_number`.
  - The hub identifies the station by `station_id` of the answer. A second add of the same station keeps one entry with the new address.
  - The hub stores the manual stations in `hub-stations.v1.json` in its library folder: `{schema: "oosst.hub_stations.v1", stations: [{station_id, name, lane, url, address, port}]}`. At start the hub lists them as `offline` and reads each station once again. A file with another `schema` is not loaded; the log has a warning.
- `DELETE /api/v1/hub/stations/{station_id}` (owner) removes a station from the list (FR-HUB-002). *Added 2026-12-23.*
  - The hub deletes the entry, the stored address and the token of the station. The answer is `{station_id, removed: true}`; 404 `not_found` for a station that the hub does not list.
  - The collected sessions stay in the History of the hub. The station keeps the hub in its list of paired clients until its owner revokes it (§4.8).
  - A station that mDNS finds again comes back as not paired.
- `POST /api/v1/hub/stations/{station_id}/pair` (owner) with `{pin}` pairs the hub with a listed station (FR-HUB-003). *Added 2026-12-20.*
  - The owner of the station starts a pairing for a role (§2), and the user types the PIN of the station on the hub. The hub sends `POST /api/v1/pairing/complete` `{pin, client_id, client_name}` to the station. `client_id` is the station id of the hub (`oosst-hub` when the hub has none), and `client_name` is `OOSST hub`. The station gives the role that its owner chose.
  - The answer is `{station_id, paired: true, role}`. It has no token.
  - Errors: 400 `invalid_args` for a text that is not a 6-digit PIN (the hub then does not ask the station, so no attempt is lost); 404 `not_found` for a station that the hub does not list; 409 `pairing_refused` when the station refuses the PIN, with `details` `{station_status, station_code, remaining}` (401 wrong PIN, 404 no open pairing, 400 a refused body); 429 `rate_limited` when the station limits the attempts; the 400, 502 and 504 errors of the add route for the address and the connection.
  - The hub stores one token for each station id in `hub-tokens.v1.json` in its library folder: `{schema: "oosst.hub_tokens.v1", tokens: [{station_id, client_id, role, token, paired_unix_ms}]}`. On Unix only the user can read the file (mode 600). A new pairing of a station replaces its token. No log line and no answer has a token.
  - Every 15 s the hub checks each token with `GET /api/v1/pairing/me` of the station (§4.8). A 401 means that the owner of the station revoked the hub (FR-NET-006): the hub deletes the token, logs a warning, and lists the station with `paired` false. A failed connection changes nothing.
- `GET /api/v1/hub/stations/{station_id}/ws` (read) is the WebSocket of one lane for a browser client of the hub (FR-HUB-004). *Added 2026-12-20.*
  - For each browser client the hub opens one WebSocket to `/api/v1/ws` of the station, with the station token in the `Bearer` header. The protocol is §3: the browser sends `hello`, and it gets the `welcome`, the channels, the replay and the `gap` messages of the station without a change. Thus each browser client has its own sequence numbers (A6), and a reconnect with `hello.data.resume` replays from the station buffer.
  - The hub puts the station token into `hello.data.token`. It sends only `hello`, `subscribe`, `unsubscribe`, `ping`, `snapshot.get`, `preview.config` and `client.perf` to the station: these messages read or change only the stream of that client. It answers each other message, for example `cmd`, with `ack` `not_allowed`, because the station token must not give the role of the hub to each browser client. The range commands (FR-HUB-005) use REST routes of the hub.
  - The hub does not buffer the messages. A slow browser client fills its station queue, and the station sends `gap` (§6).
  - When the station connection fails or closes, the hub closes the browser socket with code 1013 and the reason `station connection lost`. The browser shows "Connection lost" and connects again with `resume`.
  - *Added 2026-12-23.* The hub does not forward `error` with the code `revoked` or `unauthorized`: it is about the station token of the hub, not about the browser. The hub deletes the station token and closes the browser socket with 1013. The list then gives `paired` false.
  - Errors before the upgrade: 404 `not_found` for a station that the hub does not list, 409 `not_paired` without a station token, 502 `station_unreachable` when the station does not answer (*2026-12-23*: the hub connects to the station before the upgrade, so an open browser socket means a connected lane), the 400 error of the add route for an address that is not local, and 409 `not_supported_in_station_mode` on a station.
- `GET /api/v1/hub/stations/{station_id}/targets/{target_id}` (read) gives the target definition from the station of the lane, as `GET /api/v1/targets/{id}` of that station (FR-HUB-004, FR-SCO-008). *Added 2026-12-23.*
- `GET /api/v1/hub/stations/{station_id}/session` (read) gives the session of the lane with all its shots, as `GET /api/v1/session` of that station (at most 16 MiB). The `state` messages of the relay have only the last 20 shots (§3.4), and the ranking needs all of them (FR-HUB-009). *Added 2026-12-31 (`hub-ranking-full-list`).*
  - The hub does the identity check, then it sends the station token in the `Bearer` header, with the limits of the add route.
  - Errors: 400 `invalid_args` for a target id with other characters than `a` to `z`, `0` to `9` and `_`; 409 `not_paired` without a station token; 404 `not_found` when the station does not have the target or the hub does not list the station; the 409 error of the identity check; and the 400, 502 and 504 errors of the add route.
- **Identity check** (FR-HUB-002). *Added 2026-12-23.* An address can move from one lane to another lane, for example after a restart of the router. The hub reads `GET /api/v1/info` at the address and compares `station_id` before it sends a PIN, a token or a command.
  - With another station id, the hub sends nothing, keeps the token, shows the station as `offline`, and counts it in `discovery.identity_mismatches`. The route answers 409 `station_changed` with `details.answered`.
  - The hub checks each station every 15 s. The check also refreshes the name, the lane number and the state. For a manual station that does not answer, the hub resolves the added URL again. Thus a lane that starts after the hub appears without a new "Add station".
  - A range command uses a check that is not older than 45 s, so the start of the lanes has no extra wait. Without such a check, the hub checks that lane first.
  - The check finds an address that moved. It is no proof against a device that copies a station id.
- `POST /api/v1/hub/range/command` (coach) with `{station_ids, name, args?, shooters?}` sends one session command to each selected lane at the same time (FR-HUB-005). *Added 2026-12-20.*
  - `shooters` is `{station_id: name}`, only for `session.new` (FR-HUB-008). *Added 2026-12-29.* For each name, the hub uses the active shooter of its library with this name (small and capital letters are equal), else it creates one. When two shooters have the name, the shooter with the newest session applies, else the newest shooter. The hub adds `shooter: {id, name}` to the body for this lane. A lane without an entry gets a session without a shooter. An empty name, a name with more than 80 characters, a lane that is not in `station_ids` and another command give 400 `invalid_args` with the field `shooters`.
  - `name` is `session.new`, `session.start`, `session.phase.next`, `session.pause`, `session.resume` or `session.end`. The hub sends `session.new` as `POST /api/v1/session` with `args` as the body (§4.4), and each other command as `POST /api/v1/session/action` `{name, args}`. It sends the station token in the `Bearer` header.
  - A synchronised match start is two range commands: `session.new` with a preset that starts manually, then `session.start`. Thus the slow part (the new session) is done before the start, and the start of each lane is one short request.
  - The hub sends the requests in parallel, with the limits of the add route. Each lane station applies or refuses the command; the hub changes no session state (A5). A 2xx answer that is larger than the body limit, for example a large session snapshot, counts as applied.
  - The answer is 200 `{name, applied, spread_us, lanes}`. `lanes` has one result for each station id, in the order of `station_ids`: `{station_id, ok, status, sent_us, answered_us}`. When the station applied the command, the result has `session_status` and `session_id`. When the station refused it, the result has `error` `{code, message}` with the code and the message of the station (at most 500 bytes). A refusal without a JSON error gets the code of its status: 400 `invalid_args`, 401 `not_paired`, 403 `not_allowed`, 404 `not_found`, 409 `invalid_state`, 503 `unavailable`, else `station_error`.
  - `sent_us` and `answered_us` are times on the monotonic clock of the hub from the start of the command. A lane applies the command between these two times. `spread_us` is the latest `answered_us` minus the earliest `sent_us` of the lanes that applied the command. Thus it is an upper limit of the time between their starts. It is `null` when no lane applied the command.
  - The hub does not send to a lane that it does not list (`not_found`), that has an address that is not local (`not_local`), or that has no station token (`not_paired`). Such a lane has `status` null and no times. A lane that does not answer has `status` null and the error `station_unreachable`, `station_timeout` or `station_invalid_answer`.
  - *Added 2026-12-29 (FR-HUB-021).* A lane has at most one command of the hub in flight, because two requests on two connections could arrive in the wrong order. While a lane still owes an answer, a next command gives `lane_busy` for this lane with `status` null and no times. The other lanes get the command.
  - Errors: 400 `invalid_args` with `details.field` for another `name`, for 0 or more than 64 station ids, for a station id that is two times in the list, and for `args` that is not an object; 409 `not_supported_in_station_mode` on a station.
- Collection of the finished sessions (FR-HUB-007). *Added 2026-12-20.* The hub has no route for it; a task of the hub runs every 10 s.
  - For each paired station, the hub reads `GET /api/v1/sessions?limit=100` (§4.4) with its station token (total time-out 30 s, body limit 16 MiB). This list does not read the content of the sessions. Each pass reads the newest page and one older page in turn, so the hub also finds a correction of an old session. *Changed 2026-12-23.*
  - For each `ended` or `recovered` session that the hub must collect, it downloads `GET /api/v1/history/sessions/{id}/export.oosst` (connect time-out 3 s, total time-out 300 s, at most 1 GiB) and imports the file as `POST /api/v1/history/import` does (§4.7). It takes at most 4 sessions of one station in one pass. The station keeps its own copy.
  - *Added 2026-12-25.* The hub asks up to 8 stations at the same time, so a station that answers slowly does not hold the others. It downloads and imports at most 2 files at the same time. *2026-12-31 (`hub-collect-memory`):* each file goes to a folder next to the library, as for an import. *2026-12-31 (`hub-slow-lane`):* a station that is still busy after 10 s misses the next request, and the others do not wait for it.
  - *Added 2026-12-29 (FR-HUB-022).* A lane that loses its power or its network during a download does not close the connection. The system ends each connection of the hub to a lane after 15 s without an answer of the computer of the lane (TCP keepalive, and `TCP_USER_TIMEOUT` on Linux). Then the hub collects the sessions of the other lanes, and tries the lost file again later.
  - *Added 2026-12-23.* The library of the hub has a journal (`16` §4.5) with the `updated_utc` of the station session and of the hub copy for each collected session. The hub decides with it:
    - A session that the hub does not know: collect it.
    - `updated_utc` on the station changed, for example after a correction, and the hub copy did not change: collect it again and replace the copy.
    - `updated_utc` on the station changed, and the user changed the hub copy too: do not replace it. The hub counts and shows the conflict. When the user deletes the hub copy, the hub collects the session of the station.
    - *Added 2027-01-01 (`hub-conflict-end`, project owner decision).* The user deleted the session of a conflict on the station: the conflict ends, and the hub keeps its copy. For this, the hub asks for at most 4 conflicts in each pass that are not in the pages of this pass (`GET /api/v1/sessions/{id}`). Only the answer 404 ends a conflict. A session that comes back, for example from a backup, is a new conflict.
    - The user deleted the hub copy of a collected session: do not collect it again.
    - *Added 2027-01-01 (`hub-edit-during-download`).* The user can change or delete the hub copy during the download. Thus the import compares the copy with the journal again, in the writer of the library. A changed copy is a conflict, and a deleted copy stays deleted.
  - After a failure, the hub tries a session again after 20 s, then after 40 s, and so on, up to 10 min. A session that always fails does not hold the other sessions.

### 4.10 Route table
*Added 2026-12-22 (FR-NET-008, `api-route-check`).* This table has each route of the station with its methods. The class after each method is a class of §2: `public`, `read`, `coach` or `owner`. A test compares the table with the permission table and with the router of the station. A new route needs a row here.

| Path | Methods and classes |
|---|---|
| `/` | `GET` public |
| `/api/v1/about` | `GET` public |
| `/api/v1/about/license` | `GET` public |
| `/api/v1/about/third-party` | `GET` public |
| `/api/v1/audio` | `GET` read |
| `/api/v1/audio/envelope` | `GET` read |
| `/api/v1/audio/fingerprint/teach` | `POST` owner, `DELETE` owner |
| `/api/v1/audio/fingerprint/teach/finish` | `POST` owner |
| `/api/v1/audio/fingerprint/{fire_kind}` | `DELETE` owner |
| `/api/v1/audio/peak/reset` | `POST` coach |
| `/api/v1/audio/preset` | `PUT` coach |
| `/api/v1/audio/snippets/{id}` | `GET` read |
| `/api/v1/audio/start` | `POST` coach |
| `/api/v1/audio/stop` | `POST` coach |
| `/api/v1/audio/threshold` | `PUT` coach |
| `/api/v1/audio/what-if` | `POST` coach |
| `/api/v1/calibration-profiles` | `GET` read |
| `/api/v1/calibration-profiles/current` | `GET` read, `PATCH` coach |
| `/api/v1/calibration-profiles/{id}` | `GET` read, `PATCH` coach |
| `/api/v1/calibration-profiles/{id}/versions` | `GET` read |
| `/api/v1/calibration/wizard` | `GET` read, `POST` owner, `DELETE` owner |
| `/api/v1/calibration/wizard/accept` | `POST` owner |
| `/api/v1/calibration/wizard/retry` | `POST` owner |
| `/api/v1/calibration/wizard/skip` | `POST` owner |
| `/api/v1/comparisons` | `GET` read, `PUT` coach, `DELETE` coach |
| `/api/v1/data` | `GET` owner |
| `/api/v1/data/backup` | `POST` owner |
| `/api/v1/data/backups/{name}` | `DELETE` owner |
| `/api/v1/data/delete-sessions` | `POST` owner |
| `/api/v1/data/restore` | `POST` owner |
| `/api/v1/devices/audio` | `GET` read |
| `/api/v1/devices/cameras` | `GET` read |
| `/api/v1/devices/cameras/{id}/calibration/scale` | `POST` coach |
| `/api/v1/devices/cameras/{id}/calibration/zero` | `PUT` coach |
| `/api/v1/devices/cameras/{id}/controls` | `GET` coach |
| `/api/v1/devices/cameras/{id}/controls/{control_id}` | `PUT` coach |
| `/api/v1/devices/cameras/{id}/detection` | `GET` coach |
| `/api/v1/devices/cameras/{id}/mode` | `PUT` owner |
| `/api/v1/devices/cameras/{id}/modes` | `GET` read |
| `/api/v1/devices/cameras/{id}/performance` | `GET` read |
| `/api/v1/devices/cameras/{id}/radius` | `GET` read |
| `/api/v1/devices/cameras/{id}/preview` | `GET` read |
| `/api/v1/devices/sensors` | `GET` read |
| `/api/v1/devices/sensors/{id}` | `DELETE` owner, `PUT` owner |
| `/api/v1/devices/sources` | `GET` read |
| `/api/v1/diagnostics` | `GET` read |
| `/api/v1/diagnostics/bundle` | `GET` owner |
| `/api/v1/diagnostics/camera-images` | `GET` owner, `POST` owner, `DELETE` owner |
| `/api/v1/diagnostics/camera-images/file` | `GET` owner |
| `/api/v1/disciplines` | `GET` read |
| `/api/v1/equipment` | `GET` read, `POST` coach |
| `/api/v1/equipment/current` | `PUT` coach |
| `/api/v1/equipment/{id}` | `GET` read, `PATCH` coach, `DELETE` coach |
| `/api/v1/history/import` | `POST` owner |
| `/api/v1/history/progress` | `GET` read |
| `/api/v1/history/results` | `GET` read |
| `/api/v1/history/sessions` | `GET` read |
| `/api/v1/history/sessions/{id}` | `GET` read, `DELETE` owner |
| `/api/v1/history/sessions/{id}/episodes/{number}` | `GET` read |
| `/api/v1/history/sessions/{id}/export.oosst` | `GET` read |
| `/api/v1/history/sessions/{id}/metrics` | `GET` read |
| `/api/v1/history/sessions/{id}/restore` | `POST` owner |
| `/api/v1/history/sessions/{id}/shots/{number}` | `GET` read |
| `/api/v1/history/sessions/{id}/traces` | `GET` read |
| `/api/v1/hub/range/command` | `POST` coach |
| `/api/v1/hub/stations` | `GET` read, `POST` owner |
| `/api/v1/hub/stations/{station_id}` | `DELETE` owner |
| `/api/v1/hub/stations/{station_id}/pair` | `POST` owner |
| `/api/v1/hub/stations/{station_id}/session` | `GET` read |
| `/api/v1/hub/stations/{station_id}/targets/{target_id}` | `GET` read |
| `/api/v1/hub/stations/{station_id}/ws` | `GET` read |
| `/api/v1/info` | `GET` public |
| `/api/v1/live/aim` | `GET` read |
| `/api/v1/network` | `GET` owner |
| `/api/v1/pairing` | `DELETE` owner |
| `/api/v1/pairing/claim` | `GET` public, `POST` public |
| `/api/v1/pairing/clients` | `GET` owner |
| `/api/v1/pairing/clients/{client_id}` | `DELETE` owner |
| `/api/v1/pairing/complete` | `POST` public |
| `/api/v1/pairing/me` | `GET` public |
| `/api/v1/pairing/start` | `POST` owner |
| `/api/v1/presets` | `GET` read, `POST` coach |
| `/api/v1/presets/import` | `POST` coach |
| `/api/v1/presets/{id}` | `GET` read, `PATCH` coach, `DELETE` coach |
| `/api/v1/presets/{id}/export` | `GET` read |
| `/api/v1/readiness` | `GET` read |
| `/api/v1/session` | `GET` read, `POST` coach |
| `/api/v1/session/action` | `POST` coach |
| `/api/v1/session/camera-shot` | `POST` coach |
| `/api/v1/session/correct-shot` | `POST` coach |
| `/api/v1/session/zero` | `POST` coach |
| `/api/v1/sessions` | `GET` read |
| `/api/v1/sessions/{id}` | `GET` read, `PATCH` coach |
| `/api/v1/sessions/{id}/aim` | `GET` read |
| `/api/v1/sessions/{id}/annotations` | `GET` read, `POST` coach |
| `/api/v1/sessions/{id}/annotations/{annotation_id}` | `PATCH` coach, `DELETE` coach |
| `/api/v1/sessions/{id}/attachments/{aid}` | `GET` read |
| `/api/v1/sessions/{id}/audit` | `GET` read |
| `/api/v1/sessions/{id}/correct-shot` | `POST` coach |
| `/api/v1/sessions/{id}/episodes` | `GET` read |
| `/api/v1/sessions/{id}/exclude-shot` | `POST` coach |
| `/api/v1/sessions/{id}/phases` | `GET` read |
| `/api/v1/sessions/{id}/recalibrate` | `POST` coach |
| `/api/v1/sessions/{id}/recompute` | `POST` owner |
| `/api/v1/sessions/{id}/series` | `GET` read |
| `/api/v1/sessions/{id}/set-kind` | `POST` coach |
| `/api/v1/sessions/{id}/shot-delay` | `POST` owner |
| `/api/v1/sessions/{id}/shots` | `GET` read |
| `/api/v1/sessions/{id}/sound-events` | `GET` read |
| `/api/v1/sessions/{id}/stats` | `GET` read |
| `/api/v1/sessions/{id}/streams` | `GET` read |
| `/api/v1/sessions/{id}/streams/{stream_id}/chunks` | `GET` read |
| `/api/v1/settings` | `GET` read |
| `/api/v1/settings/app` | `GET` read, `PATCH` coach |
| `/api/v1/settings/camera` | `PUT` owner |
| `/api/v1/settings/export` | `GET` read |
| `/api/v1/settings/import` | `POST` coach |
| `/api/v1/settings/schema` | `GET` read |
| `/api/v1/settings/trace` | `GET` read, `PUT` coach |
| `/api/v1/shooters` | `GET` read, `POST` coach |
| `/api/v1/shooters/{id}` | `GET` read, `PATCH` coach, `DELETE` coach |
| `/api/v1/simulator` | `GET` read |
| `/api/v1/simulator/events` | `POST` owner |
| `/api/v1/simulator/truth` | `GET` read |
| `/api/v1/targets` | `GET` read, `POST` coach |
| `/api/v1/targets/import` | `POST` coach |
| `/api/v1/targets/{id}` | `GET` read, `PATCH` coach, `DELETE` coach |
| `/api/v1/targets/{id}/export` | `GET` read |
| `/api/v1/ws` | `GET` read |
| `/{*path}` | `GET` public |

Planned routes. The station does not have the routes of this list yet. Each other route that this document names is in the table above. Today the list is empty.

## 5. Versioning and compatibility
- The protocol and REST are versioned by **major** (`oosst.v1`, `/api/v1`). Within v1, changes are **additive only**: new fields, messages and channels. Clients must ignore unknown fields and message types.
- *(2027-01-01, for 1.0.0)* The versions 1.x remove no route, field, message type, error code or setting key, and do not change their meaning. Routes with the mark "experimental" in this document are not a part of this rule. `testdata/compatibility/v1.txt` has each name, and a test fails when a name goes away or is not in the list (NFR-DATA-004). Before `1.0.0-rc.1`, a change can still remove a line of the list. After it, a change adds lines only. `16` §7.1 has the rule for files.
- The station serves the matching UI build, so in normal operation client and server versions always match. A version mismatch (for example a page that stayed open during an update) triggers a reload prompt.

## 6. Performance requirements
- Aim samples must be handed to client sockets within **≤ 10 ms p95 after frame arrival** at the host, and **≤ 25 ms p95 after mid-exposure capture time** at 100 fps (NFR-LAT-001, `openspec/specs/nfr-latency/`).
- Per-client send queues are bounded at `network.client_queue_max_mb` (default 4 MB). Past that limit, the server removes the oldest queued messages of that client. It removes `preview` frames first. For each channel that lost messages, the client gets one `gap` (`reason: "slow_client"`) before the next message of that channel. The client then recovers over REST or accepts the gap. *Refined 2026-11-05:* the first version stopped `aim` for that client. Drop-oldest keeps the live view current, and the gap stays explicit. Other clients and the session actor do not wait (A4).
- Serialising one aim batch must take ≤ 50 µs. Batching is time-driven (≤ 16 ms) so the client draws smooth 60 Hz updates.

## 7. Wire protocol for microcontroller sensors (`oosst.sensor.v1`)

This section is the reference for firmware authors (FR-SEN-007, `sensor-streams`). The core has the parser and the encoder: `oosst_core::sensor::wire`. *State 2026-12-25:* the station has no serial adapter yet. It needs the acceptance of ADR-026 (`21` Q-SEN-3). The protocol does not depend on the microcontroller or on the transport. All numbers are little-endian.

### 7.1 Frame

| Off | Type | Field |
|---|---|---|
| 0 | u8 | Type: 1 `hello`, 2 `data`, 3 `sync_request`, 4 `sync_answer`, 5 `status`, 6 `config`, 7 `config_answer` |
| 1 | u8 | Protocol version = 1 |
| 2 | u8 | Index of the stream in `hello` for `data`; 0 for the other types |
| 3 | u8 | Flags of a `data` frame: bit 0 = a sample is at the end of the range, bit 1 = the device lost samples before this frame. 0 for the other types |
| 4 | u32 | Frame number. Each side counts its own frames of all types. The number wraps |
| 8 | u64 | Device time in µs from the start of the device. For `data`, the time of the first sample. The station sends 0 |
| 16 | u16 | Length of the payload in bytes, 1024 or less |
| 18 | … | Payload |
| 18 + n | u32 | CRC-32 (IEEE 802.3, as in ZIP) of all bytes before it. The check value of the text `123456789` is `0xCBF43926` |

- The station refuses a frame with a wrong length, a wrong CRC, another version or an unknown type. It counts each refused frame (A10).
- A step of more than 1 in the frame numbers is a gap, and the station counts the lost frames. A number that goes back is a new start of the device.
- Use a 64-bit time. A 32-bit timer in µs wraps after 71.6 min. The clock model of the station accepts this wrap, but do not depend on it.

Example: a `data` frame of stream 1 with the flags 2, the number 7, the time 1 000 000 µs and the two `trigger.force.v1` samples 2.0 N and 2.5 N:

```
Frame:  020101020700000040420f0000000000080000000040000020403b722603
Serial: 06020101020701010440420f0101010102080101010240010720403b72260300
```

### 7.2 Transport
- **USB serial (first transport).** The device is a USB CDC ACM port. Each frame has the [COBS](https://en.wikipedia.org/wiki/Consistent_Overhead_Byte_Stuffing) encoding and one zero byte at the end. After a lost byte, the receiver finds the next frame at the next zero byte. Zero bytes without a frame between them are permitted. An encoded frame has 1051 bytes or less without the zero byte.
- **BLE (possible later).** One notification has one frame without COBS. The device limits the payload to the MTU of the connection.

### 7.3 `hello`
The device sends `hello` once a second until it receives `config` with `start`. The payload is JSON (UTF-8):

```json
{"proto": "oosst.sensor.v1", "device_id": "a1b2c3", "name": "Gun sensor", "firmware": "1.0",
 "streams": [
   {"kind": "imu.v1", "rate_hz": 1000, "rates_hz": [500, 1000], "range": {"acc_g": 16, "gyro_dps": 2000},
    "scale": {"acc_lsb_per_g": 2048, "gyro_lsb_per_dps": 16.4}},
   {"kind": "trigger.force.v1", "rate_hz": 1000, "raw": "i32"}]}
```

- `device_id` has 1 to 64 printable characters and never changes. `name` and `firmware` are optional, with 64 characters or less.
- There are 1 to 8 streams, and each kind only once. `kind` is a sensor kind of `16` §5.3.
- `rate_hz` is necessary for a uniform kind (up to 4000) and not permitted for an irregular kind. `rates_hz` is the list of the rates that `config` can select.
- `scale` must have the keys that the kind needs (`acc_lsb_per_g` and `gyro_lsb_per_dps` for `imu.v1`). `range` is information for the user.
- `raw: "i32"` is only for `trigger.force.v1`: the samples are the counts of the ADC, and the station converts them (change `trigger-pressure`).
- An error in one stream stops only this stream, and the device card shows it, for example `unknown stream kind "gps.v1"`. Unknown keys have no effect.

### 7.4 `data`
- The payload has one or more whole records of the kind, in the layout of `16` §5.2 and §5.3. A record of an irregular kind starts with `dt_us` (u32) from the device time of the frame. With `raw`, each sample is an `i32`.
- Send the frame directly after its last sample. The station takes the arrival as the upper limit of the time of this sample. Send a frame at least each 20 ms for a stream of 100 Hz or more.
- Set the flag bit 1 when the device lost samples before this frame.

### 7.5 `sync_request`, `sync_answer` and `status`
- `sync_request` has the payload `u32 id`. The station sends one request each second, and some requests before `start`.
- The device answers at once with `u32 id, u64 received_us, u64 sent_us` (20 bytes): the id of the request, the device time when the request came, and the device time when the answer goes out. Read the first time in the receive interrupt if possible. The clock model of `18` §3 uses them.
- `status` has 7 bytes: `u8` battery in % (255 = no battery), `i16` temperature in 0.1 °C (−32768 = none), `u32` lost samples since the start. Send it at the start and then each 10 s.

### 7.6 `config` and `config_answer`
- `config` has one JSON object: `{"start": true}`, `{"stop": true}`, or `{"stream": 0, "rate_hz": 500}` with a rate of `rates_hz`.
- The device answers with `{"ok": true}` or `{"ok": false, "error": "…"}`.
- The station sends only `sync_request` and `config`. No message moves or switches a part of a gun.
