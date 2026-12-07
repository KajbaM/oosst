# Proposal: state-recent-shots

## Why

Each `state` WebSocket message carries the whole live session, with all shots (`Snapshot.shots` in `crates/oosst-station/src/session_actor/view.rs`). docs/17 §3.4 says that the snapshot has "the last 20 shots, in full form". The station does not do this.

The cost grows with the session:

- At about 900 shots (a 2 h session), one `state` message is about 2.8 MB of JSON.
- The station sends `state` on each change and at 1 Hz, to each client.
- The hub replay ring of the `state` channel holds 8 MiB of these messages.
- The heap profile of the soak on 2026-12-03 (`openspec/GAPS.md`, "Soak") shows the rings and the growing `state` messages as the main part of the memory growth. The 2 h soak grows by 177 MB (glibc) and by 97.5 MB (jemalloc). NFR-REL-002 permits less than 50 MB.

The UI also parses 2.8 MB of JSON each second at the end of a long session. This costs CPU on small clients (tablets, phones).

## What Changes

- **Protocol:** the `state` message, the `welcome` snapshot and the `snapshot` reply carry only the last 20 shots of the live session in `shots`. Two new fields tell the client what it does not have:
  - `shots_offset`: the number of earlier shots that the message leaves out.
  - `shots_revision`: a counter of the session's shot list. Each change of the shot list increments it.
- **Protocol:** each `shot.created`, `shot.updated` and `shot.metrics_patch` message carries the `shots_revision` after its change. Each change of a shot sends one of these messages. The placement correction (FR-CAL-014) does this too. (The station sends a deleted or restored shot as `shot.updated` with its new status.)
- **REST:** `GET /api/v1/session` keeps all shots, with `shots_offset` 0 and the current `shots_revision`.
- **UI:** the UI keeps the full shot list of the live session itself:
  - It loads the full list from `GET /api/v1/session`.
  - It applies the `shot.*` messages to its list, also `shot.metrics_patch` (the UI has no handler for it now).
  - It replaces its last shots with the shots of each `state` message.
  - It loads the full list again when it misses a revision, when it gets a `gap` on the `shot` or `state` channel, or when the session changes.
- **History:** the stored session snapshot keeps all shots. Only the wire form of the live `state` changes.
- **Spec:** new requirement FR-NET-010 in `network`. docs/17 §3.4 and §3.6 get the new fields and the client rule.
- **Not a breaking change for stored data:** the new fields have serde defaults. Stored sessions load without a migration (A12).

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `network`: new requirement FR-NET-010 (bounded `state` snapshot and the shot list revision).

The change does not modify NFR-REL-002. It removes the main cause of the soak failure. The nightly soak then shows whether more work is necessary.

## Impact

- Station: `view.rs` (`Snapshot` fields), `session_actor/mod.rs` (`publish_state`), `session_actor/shots.rs` (each shot change sends a `shot.*` message with the revision), `hub_clients.rs` (`welcome` and `snapshot` replies), the REST session route.
- Generated protocol types (`web/src/generated/`), and the JSON Schema of the protocol.
- UI: `web/src/App.tsx` (`acceptSnapshot` and the `shot.*` handlers), a new shot list module with unit tests, and the e2e tests that count shots in long sessions.
- Docs: docs/17 §3.4 and §3.6, docs/19 §2.7 (soak notes), `openspec/GAPS.md` ("Soak").
- Tests: new Rust tests `fr_net_010_*` and vitest tests for the shot list merge. The existing e2e tests must pass without a change of their expectations.

## Out of scope

- The episodes list (about 150 bytes for each episode) and the sound events (at most 200) in `state`. A later change can bound them if the soak shows that they matter.
- The allocator choice (an ADR in docs/15 if it is necessary).
- A change of the NFR-REL-002 limit or of the soak test.
- The pipeline drops in the soak (1050 in 2 h). Their cause is not known yet.
- Implementation before the release 0.8.0. The project owner approves this change first.
