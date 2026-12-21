# Proposal

## Why

The session actor waits for each History commit. During the wait it takes no camera sample, so the live trace stops and the aim latency grows by the time of the commit. The Windows Nightly run 50762056922 (2026-12-21, before `session-shots-from-rows`) failed only on this: the largest aim latency p95 was 309 ms (limit 35 ms), with commit waits up to 715 ms, 0 pipeline drops and 0 late camera frames.

A measurement on the unmodified station (Linux, release build, a second SQLite connection holds the write lock of the library) shows the effect of one slow commit:

| Commit stall | Largest aim latency p95 | `pipeline_drops` | `forward_overruns` |
|---|---|---|---|
| 2 s at 100 fps | 1791 ms | 0 | 0 |
| 3 s at 250 fps | 1957 ms | 0 | 220 samples |

`forward_overruns` counts the camera samples that the vision thread overwrote before the session actor got them. The ring between them holds 512 samples: 5.1 s at 100 fps and 2.0 s at 250 fps. So a slow commit at 250 fps loses trace samples. The soak does not show this counter.

**Correction of an earlier conclusion.** `openspec/GAPS.md`, ADR-024 and the proposal of `session-shots-from-rows` say or suggest that the actor wait causes the pipeline drops of the Windows soak. The measurement and the Nightly run do not support this. A pipeline drop occurs between the capture thread and the vision thread, and the vision thread does not wait for the actor. This change therefore does not claim to remove pipeline drops.

`session-shots-from-rows` (a2) makes the writes smaller. It cannot remove a slow sync of the disk: in the 30 min soak on the Windows 11 VM, one light write took 2.12 s, all of it in the commit. This change (a1) makes the live trace independent of the commit time.

## What Changes

- The actor starts a History write and continues with the camera samples while the writer commits (a write outbox). At most one write is in progress. All changes that occur during a write go into the next write.
- Commit before publish stays (NFR-REL-001). While a write is in progress, only aim samples go to the clients at once. The station holds all other messages and each command answer until the write that contains them is committed.
- A shot during a write is recorded at once, with its correct trace, and is published after the next write. Other commands wait for the end of the write, as they do now.
- After a failed write, the station discards the held messages, answers the held commands with "History write failed", goes back to the last stored state and pauses the session, as it does now.
- The input loop does not wait for the answer of a shot decision. It forwards the camera samples and makes the next decision after the answer.
- The outbox has a limit. When a write takes longer than 10 s, or 64 commands wait, the actor takes no more input until the write ends. The station counts and logs this (A10).
- `GET /api/v1/diagnostics` shows the state of the outbox. The soak lines also show `forward_overruns`.
- **Requirement change (approved by the project owner on 2026-12-21: "yes, approve the weaker trace-loss limit"):** NFR-REL-001 says that a crash loses at most 1 s of trace. During a commit that takes longer than 100 ms, the limit becomes 1 s plus the time of the last two commits. The limit of 1 s stays for normal commits, and no published shot can be lost. The real loss does not grow: now the samples of a slow commit wait in memory and are also lost in a crash, but the clients did not see them.

Requirement ids: NFR-LAT-001 (new scenario), NFR-REL-001 (changed limit, new scenario), FR-DATA-002 (changed text, new scenario), NFR-REL-002 (soak line only), A4, A5, A10.

Out of scope:

- The pipeline drops of the Windows soak. They come with stalls of the whole computer. The owner decision about them (option (b) in `openspec/GAPS.md`) stays open.
- `synchronous=NORMAL`, a checkpoint on a second connection, and episodes in their own rows.
- Immediate delivery of `timer` messages and start signals during a slow commit. They wait for the write, as they do now.
- `replay` and `record-raw --simulate`. They keep the present order, so the golden results do not change.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `nfr-latency`: NFR-LAT-001 gets the scenario of a slow commit.
- `nfr-reliability`: NFR-REL-001 gets the trace limit during a slow commit.
- `data-storage`: FR-DATA-002 gets the order of writes and messages during a slow commit.

## Impact

- Code: `crates/oosst-station/src/session_actor/mod.rs` (actor loop, `commit_history`, `periodic_write`), a new module `session_actor/outbox.rs`, `shot_decision.rs` and `main.rs` (input loop), `session_actor/diagnostics.rs`, `tests/soak.rs`.
- API: new diagnostics fields. No change of a message, a command or a stored format. No schema version.
- Docs: ADR-025 in docs/15, docs/14 §5.2, docs/16 §5, docs/17 (diagnostics), docs/19 §2.7, `openspec/GAPS.md`, `CHANGELOG.md`.
- Dependency: the stack #223 to #226. Task 1.1 reads the Nightly results of `session-shots-from-rows` before the merge of this change.
