# Design: state-recent-shots

## Context

See proposal.md, "Why", for the cost of the full `state` message.

Current state of the code (2026-12-03):

- The session actor keeps one `Snapshot` (`session_actor/view.rs`). `publish_state` serialises all of it into each `state` message. The hub keeps the last `state` message and uses it for the `welcome` snapshot and the `snapshot` reply.
- `GET /api/v1/session` and the History store use the same `Snapshot` type. Both need all shots.
- The station keeps the shots in time order. A late or promoted decision is inserted before later shots (`shots.rs`, `partition_point`).
- The station sends `shot.created`, `shot.updated` and `shot.metrics_patch` on the `shot` channel. A deletion or a restore is a `shot.updated` with the new status.
- The placement correction (FR-CAL-014, `shots.rs` near line 966) changes the position and the score of shots in the snapshot directly. It sends a `correction` message for the trace, and the engine rescore may send `shot.updated`. No test proves that each changed shot gets a message.
- The UI (`App.tsx`) replaces its snapshot with each `state` message. It handles `shot.created` and `shot.updated` (it finds the shot by `number`). It has no handler for `shot.metrics_patch`.
- About 80 places in the UI read `snapshot.shots` and expect all shots of the session.
- The protocol types of the UI are in `web/src/types.ts`.

## Goals / Non-Goals

**Goals:**

- The size of a `state` message does not grow with the number of shots.
- The UI shows the same shots as now, in all views, during and after a long session.
- A missed message never leaves the UI with a wrong shot list. The UI detects it and loads the list again.

**Non-Goals:**

- No change of the History data format and no migration.
- No change of the UI components that read `snapshot.shots`.
- No bound for `episodes`, `audit`, `corrections` or `sound_events` in this change.

## Decisions

### D1. One `Snapshot` type, a bounded wire form

`Snapshot` gets two fields with serde defaults: `shots_offset: u32` and `shots_revision: u64`. The full snapshot (REST, History) has `shots_offset` 0. `publish_state` makes the wire form:

1. Take the full shot list out of the snapshot (`std::mem::take`, no copy).
2. Put a copy of the last 20 shots in its place, and set `shots_offset`.
3. Serialise.
4. Put the full list back.

Alternative: a second struct `StateView` with borrowed fields. It duplicates about 40 fields and their documentation, and each new field of `Snapshot` must go in both. Rejected.

Alternative: serialise the full snapshot to a `Value`, then cut the `shots` array. It still builds the 2.8 MB value each second. Rejected.

The limit 20 is a constant next to `Snapshot` (`STATE_SHOTS`), with a reference to docs/17 §3.4. It is not a setting: no user can see it, and docs/17 gives the number.

### D2. One revision counter for each session

The actor increments `snapshot.shots_revision` in one place: a method that sends a `shot.*` message. Each change of the shot list goes through this method. A new session starts at revision 0. A recovered or loaded session keeps its stored revision (old snapshots load as 0).

Each `shot.created` and `shot.updated` message carries the shot record plus `shots_revision`. A Rust struct `ShotEvent { #[serde(flatten)] shot: ShotView, shots_revision: u64, index: Option<u32> }` gives this form. Old clients that read the record ignore the new fields. `shot.created` also carries `index`, the position of the new shot in the full list, so that the UI does not need its own copy of the sort rule. `shot.metrics_patch` carries `shots_revision` next to `metrics`.

Alternative: a revision in the message envelope, next to `seq`. The envelope is the same for all channels, and only the `shot` channel needs it. Rejected.

Alternative: the UI uses the `seq` of the `shot` channel. The `seq` does not reset with a session, the REST response does not have it, and a change without a message (the current correction path) is not visible in it. Rejected.

### D3. Each change of a shot sends a message

The placement correction sends `shot.updated` for each moved shot after the rescore. The implementation checks the other paths that change `snapshot.shots` (`on_shot_created`, `on_shot_updated`, the follow-through update, the MPI metrics patch, the correction, a session load). A test in the actor proves the rule (D5).

### D4. The UI keeps the full list

A new module `web/src/liveShots.ts` keeps `{sessionId, revision, shots}` and has no React code. `App.tsx` calls it and sets `snapshot.shots` to its full list, so the components do not change.

Rules:

- Load (`GET /api/v1/session`): replace the list and the revision.
- `state` with the same revision: keep `shots[0 .. shots_offset]`, then append the shots of the message. If the list has fewer than `shots_offset` shots, load.
- `state` with a higher revision: load. `state` with a lower revision: keep the list (a load answered after the message).
- `shot.*` with revision + 1: apply it (`shot.created` at `index`; `shot.updated` by shot `id`; `shot.metrics_patch` by shot id). A lower revision: ignore it. A higher revision: load.
- Another `session_id`, or a `gap` on the `shot` or `state` channel: load.
- Only one load runs at a time. A message that arrives during a load and needs a load starts one more load after it.
- A snapshot with `shots_offset` 0 has the complete list. The UI takes it without a load when its revision is not lower, also for another session (added during the implementation: a short session and a new session need no load).
- The older message name `shot` (no revision; e2e mocks use it) appends a shot when no shot has its number, as before this change.
- A `shot.*` message during a load starts one more load only when its revision is higher than the revision of the loaded list.

`shot.updated` finds the shot by `id`, not by `number`. A late shot changes the numbers of the later shots.

### D5. Tests

- Rust, actor: a scripted session (shots, a late shot, a follow-through update, a correction, a deletion, a metrics patch, 25 shots in total). A test client applies each `shot.*` message to its own list, by the D4 rules. After each command its list is equal to the full snapshot, and its revision is equal to `shots_revision`.
- Rust, protocol: `state` with 25 shots has 20 shots and `shots_offset` 5; `GET /api/v1/session` has 25.
- Vitest: the rules of D4, one test for each rule.
- E2E: the existing tests with long sessions (History, coach, shot table) pass without a change.
- Soak: the nightly soak result goes into `openspec/GAPS.md` ("Soak").

## Risks / Trade-offs

- [A path changes a shot without a message] → The UI shows an old value until the next load. Mitigation: the D5 actor test compares the rebuilt list with the snapshot after each command. A new mutation path without a message fails it.
- [Third-party clients expect all shots in `state`] → docs/17 §3.4 already says "the last 20 shots". The changelog entry tells client authors to use `GET /api/v1/session` and the `shot` channel.
- [Many loads during a burst of missed messages] → One load at a time (D4). A load is a REST call of about 3 MB at 900 shots. It happens only after a missed message, not each second.
- [The UI keeps 900 shots] → This is the same as now. The UI already keeps the full list.

## Migration Plan

- No data migration: the new fields have serde defaults (A12).
- The station serves the UI of the same version, so the UI and the station change together.
- Rollback: revert the change. Stored sessions with the new fields still load, because unknown fields are ignored.

## Open Questions

- After this change, is the soak growth below 50 MB? If not, the next candidates are the hub rings of other channels and the allocator (proposal, "Out of scope").
