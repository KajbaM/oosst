# Tasks

- [x] 1.1 Wake the input loop after each frame (design D1, D2). Verify: `nfr_lat_001_camera_samples_do_not_wait_for_the_input_tick` fails before the change and passes after it.
- [x] 1.2 `CHANGELOG.md` line. Verify: review.
- [ ] 1.3 `cargo xtask ci` (with the golden and replay tests), `cargo xtask web`, Windows clippy, `openspec validate --all --strict`. Verify: all pass.
- [x] 1.4 Three Nightly runs of the branch. Record the p95 at the start and at the end in `openspec/GAPS.md`. Verify: the Linux soak passes the drift check in each run.
