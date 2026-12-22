## 1. Actor load test

- [x] 1.1 Measure the start step and the end step of each write in `nfr_rel_002_actor_load_at_900_shots`, and apply the 15 ms limit to their sum. Verify: the test prints the work of the actor and the whole write.
- [x] 1.2 Add the test `nfr_rel_002_write_work_does_not_include_the_disk`: a commit of 500 ms is not in the work of the actor.
- [x] 1.3 Show that the check can fail: add a delay of 10 ms to the start step and 10 ms to the end step (not committed). Verify: the load test fails.
- [x] 1.4 Update docs/19 §2.7, the NFR-REL-002 delta and `openspec/GAPS.md`.

## 2. Verification

- [x] 2.1 Run `cargo xtask ci`, the Windows clippy and `openspec validate --all --strict`.
- [x] 2.2 Read the actor load test of a Windows Nightly run and record the work of the actor in `openspec/GAPS.md`.
