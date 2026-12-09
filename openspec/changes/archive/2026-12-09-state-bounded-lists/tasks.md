# Tasks

One pull request, at or below about 800 changed lines. If the UI part makes it larger, split it into two stacked pull requests: station first (tasks 1 to 3), then the UI (task 4).

## 1. Measurement

- [x] 1.1 Extend the ignored test `nfr_rel_002_actor_load_at_900_shots` of change `actor-flush-load` (`session_actor/tests_flush.rs`; it already runs an actor with a manual clock and a camera session, a shot every 8 s up to 900 shots, and prints `publish_state`). At 100, 300, 600 and 900 shots, print the JSON length of the `state` message and of each list field (`shots`, `episodes`, `sound_events`, `audit`, `corrections`). Verify: `cargo test --release -p oosst-station --bin oosst-station nfr_rel_002_actor_load_at_900_shots -- --ignored --nocapture` prints all values; write them in `openspec/GAPS.md` ("Soak"). Apply the rule of design D1 for `audit` and `corrections`.

## 2. Bounded lists and one serialization (design D1, D2)

- [x] 2.1 Write the tests first:
  - `fr_net_011_long_session_sends_bounded_lists` and `fr_net_011_short_session_sends_full_lists` (`state` message);
  - `fr_net_011_rest_keeps_the_full_lists` (`GET /api/v1/session`);
  - `fr_net_011_welcome_and_snapshot_reply_are_bounded` (hub);
  - `fr_net_011_state_lists_do_not_grow_with_the_session` (300 and 900 shots, the three lists at most 10 % larger).
  Verify: they fail on `main`.
- [x] 2.2 Add `ServerEvent.text` and `ServerEvent.session_id` (design D2); make `Hub::ingest` keep the text as it is. Verify: the hub tests pass (replay, `gap`, `welcome`, `snapshot.get`, clock reset at a new session).
- [x] 2.3 Replace `wire_value` with `wire_json` (`STATE_EVENTS` = 20, the two offsets), and send `state` as text. Update the tests that read `state` lists (`tests_sound.rs`, `what_if_tests.rs`, `tests_revision.rs`). Verify: 2.1 passes; `cargo test -p oosst-station`.

## 3. Copy only the changed episodes (design D3)

- [x] 3.1 Write `fr_trk_003_snapshot_episodes_follow_the_tracker`: a session with non-shot episodes and late shot attachments; after each step, `snapshot.episodes` equals `tracker.stored`. Then add `changed_from` to `EpisodeTracker` and use it in `sync_snapshot`. Verify: the test passes; it fails when `sync_snapshot` copies nothing.

## 4. UI sound log

- [x] 4.1 Write the vitest first: `mergeSoundLog` keeps the 25 events of a session when a snapshot with the last 20 arrives, drops them at a new session id, and keeps at most `LOG_LIMIT`. Then change `mergeSoundLog`, and let `RejectedShots` read the sound log in place of `state.sound_events`. Update the protocol types (`episodes_offset`, `sound_events_offset`). Verify: `npm --prefix web test`; the e2e tests that show the sound log pass.

## 5. Docs and verification

- [x] 5.1 Update docs/17 §3.4 (the two bounded lists, the offsets, the client rule for sound events) and add the `CHANGELOG.md` line. Verify: `cargo xtask links`; `openspec validate --all --strict`.
- [x] 5.2 Run 1.1 again and write the numbers next to those of 1.1 in `openspec/GAPS.md`. Run a 1 h soak and write the resident memory, the aim latency p95 and, with change `runtime-threads`, the CPU for each thread name. Verify: the GAPS entry has the before and after values.
  - Result (2026-12-09): the `state` sizes before and after are in `openspec/GAPS.md` ("Soak", 2026-12-08). In place of a local 1 h soak, the Nightly 2 h soaks on `main` with the three changes (runs 48235679817 and 48325367778) give the resident memory, the p95 and the CPU for each thread name (`openspec/GAPS.md`, "Soak", 2026-12-09).
- [x] 5.3 Run `cargo xtask ci`, Windows clippy, `npm --prefix web test` and `npm --prefix web run e2e`. Verify: all pass.
  - Result (2026-12-09, `main` at `ac70f89` with the merged changes, idle 22-core Linux host): `cargo xtask ci` passed, `cargo xtask web` passed (81 files, 314 tests), the e2e suite gave 177 passed and 1 skipped (E2E-02 included), and the clippy for `x86_64-pc-windows-gnu` passed.

## Workflow follow-up

- The project owner approves this change before the implementation starts.
- Archive this change after the merge of its last pull request.
