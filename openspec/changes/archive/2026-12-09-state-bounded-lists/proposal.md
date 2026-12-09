# Proposal: state-bounded-lists

## Why

The `state` message is the largest recurring work of the station outside vision. A 1 h soak on `main` on 2026-12-08 (simulated camera at 250 fps, two clients, 443 shots at 2200 s) gave:

- 2822 `state` messages in 2200 s: 1.3 for each second, about 6 for each shot.
- About 153 kB for each message (the `state` ring held 54 messages in 8.27 MB). At 900 shots a message has 226 kB (`openspec/GAPS.md`, "Soak", 2026-12-07).
- The size grows with the session, also after `state-recent-shots` bounded the shots to 20. The `episodes` list has one entry for each aiming episode (about 900 at 900 shots) and goes into each message. `sound_events` has up to 200 entries (`SOUND_EVENT_LIMIT`). Both lists also have their own channels (`episode`, `sound`).

Each message costs more than its size:

1. `sync_snapshot` copies all episodes of the tracker into the snapshot (`clone_from`) for each publish.
2. `Snapshot::wire_value` copies the last 20 shots and converts the whole snapshot to a `serde_json::Value` tree: one allocation for each object, string and array.
3. The actor sends the event through its staging channel, then through the broadcast channel to the hub pump. Each receive clones the `Value` tree, so each `state` message is cloned two times.
4. `Hub::ingest` converts the tree to JSON text.

These are many large, short-lived allocations on the runtime workers. They are the main cause of the glibc arena growth in the soak (a jemalloc profile on 2026-12-08 showed only about 2.5 MB of live heap growth in 1000 s, but the resident memory grew by about 20 MB). They also take CPU time from the session actor, and the aim samples wait for the actor.

## What Changes

- **Bounded lists.** The `state` message, the `welcome` snapshot and the `snapshot` reply carry the last 20 `episodes` and the last 20 `sound_events`, with `episodes_offset` and `sound_events_offset`, as for shots (FR-NET-010). `GET /api/v1/session` and History keep the full lists.
- **The UI keeps its sound log.** The sound log keeps the older events of the same session when a `state` message has only the last 20. The rejected-shots list reads the sound log. The UI does not use `episodes` of `state`.
- **One serialization, no `Value` tree.** The actor serializes the wire view of the snapshot once into JSON text. The event carries the text in a shared buffer, so the channels clone a pointer, and the hub stores the text without a second conversion.
- **No copy of all episodes for each publish.** The snapshot gets only the episodes that changed since the last sync.
- `audit` and `corrections` stay full. They grow only with user actions. Task 1.1 measures them; the design gives the rule if they must be bounded too.
- **Spec:** the new requirement FR-NET-011 bounds the two lists. docs/17 §3.4 describes them.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `network`: new requirement FR-NET-011 (bounded `episodes` and `sound_events` in the session snapshot, next to the bounded shots of FR-NET-010). FR-NET-010 does not change.

The change does not modify NFR-REL-002, NFR-PERF-003 or NFR-PERF-004. Its goal is less CPU time and fewer large allocations for each `state` message.

## Impact

- Station: `session_actor/view.rs` (`wire_value`), `session_actor/mod.rs` (`publish_state`, `emit`, the staging channel), `session_actor/lifecycle.rs` (`sync_snapshot`), `session_actor/episodes.rs`, `hub.rs` (`ServerEvent`, `ingest`), the `welcome` and `snapshot` replies.
- UI: `web/src/soundLog.ts` (`mergeSoundLog`), `web/src/SessionRuntime.tsx` and `web/src/App.tsx` (`RejectedShots` reads the sound log), `web/src/types.ts` (protocol types).
- Tests: `session_actor/tests_revision.rs`, `session_actor/tests_sound.rs`, `what_if_tests.rs`, `hub_tests.rs`, `web/src/soundLog.test.ts`, e2e tests that read `state` lists.
- Docs: docs/17 §3.4, `openspec/GAPS.md` ("Soak").

## Out of scope

- Bounded `audit` and `corrections`, unless task 1.1 shows them as a large part (design D1).
- The `state` ring size of the hub (`other_max_bytes`, 8 MiB). A smaller message lets the ring keep more messages in the same bytes; the memory bound does not change.
- Fewer `state` messages for each shot (a publish rate limit). It changes when clients see a change. A later change can do it with a latency check.
- A binary batch of `aim` samples for each actor tick.
- The thread count (change `runtime-threads`) and the History write (change `actor-flush-load`).
