# Tasks

## 1. Cause

- [x] 1.1 Compare the station with and without raised priorities under a CPU load on the Windows 11 VM. Verify: the proposal has the values.
- [x] 1.2 Find the program that uses the CPU or the disk of the Windows runner at about 118 min (branch `diag-windows-stalls`). Record it in `openspec/GAPS.md`. Verify: the entry names the process, or states that no process explains the stall.

## 2. Station

- [x] 2.1 `thread_priority.rs` with the tests of NFR-PERF-011, used by `cam-capture`, `cam-vision`, `audio-worker` and `sim-camera`. Verify: the unit tests pass on Linux and on Windows.
- [x] 2.2 The frame queue holds `camera.buffer_count` + 2 frames. Verify: `fr_cap_003_frame_queue_holds_a_burst_of_the_driver` passes.
- [x] 2.3 `max_queue_wait_us` and `vision_priority_raised` in the diagnostics and in the soak line. Verify: a soak prints them.
- [x] 2.4 `OOSST_SOAK_CPU_LOAD`, and the load step in the Windows Nightly job. Verify: on the VM, the station before this change fails and the station after it passes.
- [x] 2.5 `LimitRTPRIO` in the systemd unit, docs/14 §3 and `CHANGELOG.md`. Verify: review.
- [x] 2.6 `cargo xtask ci`, `cargo xtask web`, Windows clippy, `openspec validate --all --strict`. Verify: all pass.
- [x] 2.7 The simulated camera renders its frame loop before its first frame and keeps it when it closes (design D5). Verify: `fr_sim_001_frame_loop_is_rendered_before_the_first_frame_and_kept` and `fr_sim_001_frame_loop_sources_hold_each_loop_frame` pass, and on the VM the load soak has 0 late camera frames.

## 3. Result

- [ ] 3.1 Three Nightly runs of the branch. Record the drops, the largest p95 and `max_queue_wait_us` in `openspec/GAPS.md`. Verify: the entry has the run ids, and the Windows soak passes in each run.
