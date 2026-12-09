# Design: state-bounded-lists

## Context

See proposal.md, "Why", for the problem. The current code paths of a `state` message:

- `mark_changed()` sets `publish_pending`. After each command or tick, the actor loop calls `publish_state()` when `publish_pending` is true.
- `publish_state` calls `sync_snapshot`. It copies `tracker.stored` (all stored episodes) into `snapshot.episodes` with `clone_from`, and it refreshes the other derived fields.
- `Snapshot::wire_value` takes `shots`, puts a copy of the last `STATE_SHOTS` (20) shots in its place, converts the whole snapshot with `serde_json::to_value`, and puts the full list back.
- `emit` sends a `ServerEvent { data: Value, .. }` into the staging broadcast channel of the actor. The loop receives it (a clone), and sends it into the broadcast channel of the hub pump. The pump receives it (a second clone).
- `Hub::ingest` converts `data` to text (`to_string`), reads `session_id` from `data` for the clock reset, and keeps the text in the `state` ring (8 MiB).
- `sound_events` has at most `SOUND_EVENT_LIMIT` (200) entries. The sound decider can add the envelope of an event later.
- A stored episode can change after it is stored: a later shot can attach to it (`episodes.rs`, `shot_ids.push`, `kind = Shot`).
- The UI uses `state.sound_events` as the base of its sound log (`mergeSoundLog`, `LOG_LIMIT` 200). It keeps only the events of the message, plus newer events from `sound` messages. The rejected-shots list (`RejectedShots`) shows the last 5 rejected events of `state.sound_events`. The UI does not read `state.episodes` or `state.audit`. It reads `corrections.length` as a change signal (`NudgePad.tsx`, `App.tsx`).
- `GET /api/v1/session` uses `rest_snapshot()`, which returns the full snapshot. `welcome` and `snapshot.get` send the `state` text that the hub keeps.

## Goals / Non-Goals

**Goals:**

- The size and the cost of a `state` message do not grow with the episodes.
- One serialization for each `state` message, no `Value` tree, no clone of the tree.
- No copy of all episodes for each publish.
- The same UI behaviour.

**Non-Goals:**

- Fewer `state` messages (proposal, "Out of scope").
- A change of `GET /api/v1/session` or of the stored data.
- A change of the other events (`aim`, `shot`, `sound`, `episode`, `timer`). They keep `Value`.

## Decisions

### D1. The last 20 episodes and sound events, with an offset

`wire` puts the last `STATE_EVENTS` (20) entries of `episodes` and `sound_events` in the message, with `episodes_offset` and `sound_events_offset`: the number of earlier entries that the message leaves out. This is the rule of FR-NET-010 for shots, without a revision:

- Episodes: the UI does not keep a list from `state`. The `episode` channel and `GET /api/v1/session` have all episodes.
- Sound events: the UI merges them by `id`. An event that changes (the envelope) keeps its `id`. The new UI rule: keep the earlier events of the same session whose `id` is lower than the lowest `id` of the message, up to `LOG_LIMIT`. `RejectedShots` reads the sound log, not `state.sound_events`, so it still shows rejections older than the last 20 events.

The `summary` field also grows with the session: the core summary has the totals of each series. The measurement of task 1.1 gives about 17 bytes for each shot (16 kB at 900 shots, 2.2 kB at 100 shots). The UI shows these totals, so this change does not bound them. The size scenario of FR-NET-011 therefore checks the three bounded lists, not the whole message.

`audit` and `corrections` stay full. They grow only when a user acts (a correction, an exclusion, a lifecycle step), so a normal session has a few entries. Task 1.1 measures their bytes at 900 shots. If both together are more than 10 % of the `state` message in the measurement session, this change bounds them with the same rule, and the UI reads `corrections_offset + corrections.length` in place of `corrections.length`.

Alternative: remove `episodes` and `sound_events` from `state`. Rejected: a client that reads them breaks without a version change. The bound keeps the field and its type (docs/17 §3.4).

### D2. One serialization into shared text

`Snapshot::wire_json(&mut self) -> Arc<str>` replaces `wire_value`. It takes the three lists, puts a copy of their last entries in their place (at most 60 clones), runs `serde_json::to_string(&*self)`, and puts the full lists back. A copy of 20 entries is cheap, and the full lists stay in their place for REST and History.

`ServerEvent` gets two fields:

- `text: Option<Arc<str>>`: the JSON text of the data of a `state` message. `data` is then `Null`. All other events keep `data` and have `text` `None`.
- `session_id: Option<Value>`: the `session_id` of the `state` text, for the clock reset of the hub. The hub then does not read the JSON.

A clone of the event clones a pointer, so the two channel receives cost nothing. `Hub::ingest` uses the text as it is.

Test code reads `state` events as `Value`. `ServerEvent::value()` parses the text for them (tests only). The order of the JSON fields does not change, because the same `Serialize` implementation writes the text.

An `EventData` enum (`Value` or `Json`) in place of `data` was the first plan. Rejected during the implementation: about 60 test lines index `event.data[...]` directly, and an enum needs a change of each. The two fields change only the constructors.

Alternatives:

- `serde_json::value::RawValue` (feature `raw_value`). It needs a feature of a shared dependency and has the same effect as `Arc<str>`. Rejected for now.
- A borrowed wire struct (`WireState<'a>`) with slices of the lists. No clone at all, but it repeats each field of `Snapshot`, and a new field can be missed. Rejected: 60 clones are cheaper than a second list of 40 fields.

### D3. Copy only the changed episodes

`EpisodeTracker` keeps `changed_from: usize`: the lowest index of `stored` that changed since the last sync. A push sets it to the new index if it is lower; a shot that attaches to a stored episode sets it to that index. `sync_snapshot` truncates `snapshot.episodes` to `changed_from`, extends it with `stored[changed_from..]`, and sets `changed_from` to `stored.len()`. Usually the change is one of the last episodes, so a sync copies one or two entries.

A rollback after a failed write (NFR-REL-001) puts an earlier snapshot in place, but the tracker keeps its episodes. `rollback` therefore calls `resync_all`, and the next sync copies all episodes.

A test compares `snapshot.episodes` with `tracker.stored` after each step of a session with late shot attachments.

## Risks / Trade-offs

- [A third-party client used the full lists of `state`] → The REST snapshot has them, and docs/17 §3.4 states the bound. Clients of `oosst.v1` already handle `shots_offset`.
- [The UI sound log loses events at a reconnect] → `welcome` gives the last 20. The log keeps its events of the same session (D1). A new UI tab starts with the last 20 and the newer `sound` messages; the stored sound events of History are not affected.
- [A wrong `changed_from` gives a stale episode] → D3 test; `GET /api/v1/session` uses the same snapshot, so a stale episode is also visible there in tests.
- [Text in place of `Value` for one event type adds a branch in the hub] → Only `state` uses it, and the hub tests cover `welcome`, `snapshot.get`, replay and `gap` with a `state` event.

## Migration Plan

No data migration. The protocol keeps its version; the lists get shorter and two offset fields are new. To roll back, revert the pull request.

## Open Questions

None. The bound of `audit` and `corrections` follows the rule of D1.
