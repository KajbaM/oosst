# Tasks

The change has three pull requests in a stack on `shots-v13`. Pull request A (group 2) changes no behaviour. Pull request B (group 3) adds the outbox. Pull request C (groups 4 and 5) changes the input loop and the documents.

## 1. Evidence and corrections

- [x] 1.1 After the merge of #223 to #226, read three Windows Nightly soaks: the largest aim latency p95, the largest commit phase, the drops and the late camera frames. Record them in `openspec/GAPS.md`. The project owner asked for the implementation before these runs (2026-12-21), so this task comes before the merge of pull request B. When all three runs pass the latency check, tell the project owner before the merge. Verify: the GAPS entry has the three run ids and the values. Result (2026-12-21): runs 50844393120, 50844412283 and 50844430683, see `openspec/GAPS.md`, "Soak". No run passes the latency check.
- [x] 1.2 Correct `openspec/GAPS.md` ("Soak", Windows), ADR-024 and the documents of `session-shots-from-rows`: the actor wait delays the camera samples and can overwrite them at 250 fps, but it does not cause pipeline drops. Add the measurement of the proposal and the result of run 50762056922. Verify: a search for "drops" in these files shows no statement that the actor wait causes pipeline drops.

## 2. Pull request A: a write in two steps

- [x] 2.1 Add a test writer that commits only after the test releases it (`HistoryWriter`, `cfg(test)`), and that can then fail. Verify: a unit test shows that `commit` stays pending until the release.
- [x] 2.2 New module `session_actor/outbox.rs`: split `commit_history` and `periodic_write` into a start step and an end step (design D1). The loop still awaits the end step directly after the start step. `Saved` takes the snapshot and the engine of the request. Verify: the station tests pass without a change of a test.
- [x] 2.3 `CHANGELOG.md` line, `cargo xtask ci`, Windows clippy. Verify: all pass.

## 3. Pull request B: the outbox in the actor

- [x] 3.1 Write the tests with the writer of 2.1. Verify: each test fails before 3.2 to 3.4 and passes after them.
  - `nfr_lat_001_aim_goes_out_during_a_commit`: aim messages arrive while a write is in progress.
  - `nfr_rel_001_only_aim_goes_out_before_the_commit`: a shot, an undo, an episode end, a sound event and a pause during a write give no message and no answer before their commit.
  - `fr_data_002_shot_during_a_slow_commit`: the stored shot, its trace and its metrics are equal to a run without a slow commit.
  - `nfr_rel_001_failed_write_with_later_changes`: a shot during a write that fails gets "History write failed", no `shot.created` goes out, the session is `paused`, and the next write stores all samples.
  - `fr_data_002_changes_during_a_commit_give_one_write`: ten changes during one write give one more write.
  - `nfr_rel_001_end_and_shot_during_a_commit`: the order rule of design D3.
- [x] 3.2 The `select!` branch for the end of a write, the staged batch, and the message rule (design D1, D2). Metrics jobs start only without a write in progress. Verify: the tests of 3.1 for D1 and D2 pass.
- [x] 3.3 The command rule and the waiting list (design D3), and the waits that stay (design D6). Verify: the tests of 3.1 for D3 pass, and the replay and golden tests pass without a change.
- [x] 3.4 The failure path (design D4) and the limit (design D7) with the log and the counter. Verify: the failure test and a new test `nfr_rel_002_outbox_limit_stops_the_input` pass.
- [x] 3.5 `session.history_outbox` in the diagnostics (design D7) and in docs/17. Verify: a unit test reads the fields with and without a write in progress.
- [x] 3.6 Run the actor load test at 900 shots before and after. Verify: the limits of NFR-REL-002 pass, and the pull request has the values.
- [x] 3.7 `CHANGELOG.md` line, `cargo xtask ci`, Windows clippy, the e2e tests of Live and History. Verify: all pass. Result (2026-12-21): the CI runs of #229 and #230 pass, with the e2e suite on Ubuntu. On the development host, `FR-CAP-005 opens dynamic camera settings` fails also without this change, because its USB camera answers `Invalid argument (os error 22)`.

## 4. Pull request C: the input loop

- [x] 4.1 Write the integration test `nfr_lat_001_slow_commit_does_not_delay_aim` (`crates/oosst-station/tests/`): the scenario of NFR-LAT-001. A second SQLite connection holds the write lock with `BEGIN IMMEDIATE`, so the station needs no test hook. One stall covers a shot. Verify: the test fails before 4.3 and passes after it.
- [x] 4.2 Write the integration test `nfr_rel_001_kill_during_a_slow_commit`: the scenario of NFR-REL-001. Verify: it passes after 4.3.
- [x] 4.3 `ShotDecider` keeps one decision that waits for its answer (design D5). A lossless source awaits the answer. Verify: 4.1 passes, and the shot decision, replay and golden tests pass without a change.
- [x] 4.4 The soak lines show `forward_overruns` and `history_outbox`. Verify: a 60 s soak prints them.

## 5. Pull request C: documents and measurement

- [x] 5.1 ADR-025 (design D9), docs/14 §5.2, docs/16 §5 (writes, trace limit), docs/19 §2.7. `CHANGELOG.md` line. Verify: review.
- [x] 5.2 Repeat the measurement of the proposal: a stall of 2 s at 100 fps and of 3 s at 250 fps, on Linux and on the Windows 11 VM. Record it in `openspec/GAPS.md`. Verify: the p95 is at most 35 ms (100 fps) and 29 ms (250 fps), and `forward_overruns` is 0.
- [x] 5.3 `openspec validate --all --strict`, `cargo xtask ci`, `cargo xtask web`, Windows clippy, all e2e tests. Verify: all pass. Result (2026-12-21): the CI runs of #229 and #230 pass, with the e2e suite on Ubuntu. On the development host, `FR-CAP-005 opens dynamic camera settings` fails also without this change, because its USB camera answers `Invalid argument (os error 22)`.
- [ ] 5.4 After the merge, read the next Windows Nightly soak. Record the largest p95, `forward_overruns`, the drops and the late camera frames in `openspec/GAPS.md`. Verify: the GAPS entry has the run id and the values.

## Workflow follow-up

- Archive this change with `/opsx:archive` after 5.4, and delete the archive folder in the same pull request.
- When the Windows soak then fails only on pipeline drops with late camera frames, ask the project owner for the decision about option (b) in `openspec/GAPS.md`.
