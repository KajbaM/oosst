# Tasks

- [x] 1.1 The guard of the tasks and the stop after the end of the session actor. Verify: `nfr_rel_021_…` in `crates/oosst-station/src/task_guard.rs` pass.
- [x] 1.2 Check with a real program: a temporary panic in the input loop and in the session actor (2026-12-30). After the first one, the station recorded the next three shots of a simulated session. After the second one, it stopped with the exit code 1.
- [x] 1.3 The live stream and the tasks of the range hub. Verify: `nfr_rel_021_the_live_stream_goes_on_after_a_defect` in `crates/oosst-station/src/hub_tests.rs`.
- [x] 1.4 docs/14 §10, docs/17, changelog fragment
