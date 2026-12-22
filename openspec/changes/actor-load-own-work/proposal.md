# Proposal

## Why

The actor load test `nfr_rel_002_actor_load_at_900_shots` checks that the work of the session actor does not grow with the session (NFR-REL-002). It measures a write after a change from its start to its commit, so the time includes the disk sync of the History writer. Since `history-write-outbox` (ADR-025) the actor does not wait for the commit in a session. The check then measures the disk of the computer and not the actor.

On the Windows runner the whole write has a p50 of 12.18 to 15.91 ms, and the limit is 15 ms. The commit is 9 to 13 ms of it. Two Nightly runs of 2026-12-21 and 2026-12-22 failed on this check, and all their other results of the History were normal.

The project owner approved on 2026-12-22 that the limit applies only to the work of the actor.

## What Changes

- The load test measures the start step and the end step of each write, each with its own clock. The wait for the History writer between the two steps is not in the time.
- The 15 ms limit applies to this time. The value of the limit does not change.
- The test prints the time of the whole write and of its phases as before, so a slow disk stays visible. These times have no limit in this test.

This is a weaker check, approved by the project owner (AGENTS.md workflow rule 6). The load test no longer fails when the statements, the commit or the checkpoint of the writer become slow.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `nfr-reliability`: NFR-REL-002, the limit of a write after a change in the actor load test.

## Impact

- `crates/oosst-station/src/session_actor/tests_flush.rs`: `timed_write` and the test `nfr_rel_002_write_work_does_not_include_the_disk`.
- `crates/oosst-station/src/session_actor/outbox.rs`: `start_light` is visible to the tests. The behaviour of the station does not change.
- `docs/design/19-testing-and-quality.md` §2.7, `openspec/GAPS.md`.
- Archive order of the open deltas of NFR-REL-002: `session-shots-from-rows`, `drop-count-restart`, `soak-drift-floor`, then this change. The delta of this change contains the text of the other three.
