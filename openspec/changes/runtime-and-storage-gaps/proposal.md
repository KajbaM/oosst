## Why

Several station and protocol requirements from M0 to M6 stay partial. Each item is small, but together they block the M4 and M6 acceptance. The WebSocket `cmd` answers `not_implemented`, the station has no `perf` channel, and only `aim.v1` streams are stored.

## What Changes

- Run commands over the WebSocket `cmd` message through the session actor (FR-NET-002). Pairing tokens and roles stay in M7.
- Add the station `perf` channel at 1 Hz (FR-NET-005).
- Store `audio.env.v1` and `sys.perf.v1` streams (FR-DATA-003).
- Store the complete shot interpolation record (FR-SHOT-008).
- Let the user exclude and include a shot. Produce status `excluded` (FR-SES-005).
- Add the full source-adapter interface for camera, audio and simulator (FR-EXT-002).
- Take display, analysis and camera defaults only from the core settings schema (NFR-MAIN-003).
- Add a Linux tray indicator (NFR-INST-002).

Out of scope:
- `.oosst` export and import, and their version checks (NFR-DATA-002). These are M8 with FR-DATA-004 and FR-DATA-005.
- Pairing and roles (M7).

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `network`: FR-NET-002, FR-NET-005.
- `data-storage`: FR-DATA-003.
- `shot-detection`: FR-SHOT-008.
- `sessions`: FR-SES-005.
- `extensibility`: FR-EXT-002.
- `nfr-maintainability`: NFR-MAIN-003.
- `nfr-installability`: NFR-INST-002.

## Impact

- `crates/oosst-station/src`: `ws.rs`, `hub.rs`, `history` (streams, shot rows), `audio.rs`, `camera/source.rs`, `session_actor`, `main.rs`.
- `crates/oosst-core/src`: `display.rs`, `settings`, `session/events.rs`.
- `crates/oosst-wasm/src/lib.rs` (preference structs).
- New dependency for the tray (for example `ksni`). Record the choice as an ADR in `docs/15`.
- `web/src`: shot list exclude action, perf display.
