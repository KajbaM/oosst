# Tasks

## 1. Frame loop

- [x] 1.1 Write the tests first: `fr_sim_001_frame_loop_is_off_by_default_and_bounded`, `fr_sim_001_frame_loop_follows_the_phase_of_each_shot` (core) and `fr_sim_001_frame_loop_renders_each_frame_once_and_plays_it_again` (station). Then add `camera.frame_loop`, `Trajectory::loop_frame_index` and the kept frames of the simulated camera. Verify: the tests pass.
- [x] 1.2 Set the frame loop in the soak (`OOSST_SOAK_FRAME_LOOP`). Verify: a short soak on the development host has the same shot count as without the loop, and the `sim-render` threads use almost no CPU after the first pass.
  - Result (2026-12-20, development host, 200 s at 250 fps, release): with the loop of 250 frames the soak had 17 shots, the same as without the loop. The `sim-render` threads used 1.1 s of CPU in the run (0.00 core); `cam-vision` used 0.15 core. Aim latency p95 6.45 ms at the end.
- [ ] 1.3 Run the 30 min soaks at 60 and 100 fps on the Raspberry Pi 4 again. Verify: the results are in `raspberry-pi-station` task 1.1 and in `openspec/GAPS.md`.
  - Progress (2026-12-20): MJPEG 60 fps, YUYV 100 fps and a part of MJPEG 100 fps are done; the results are in `openspec/GAPS.md` (Soak). The open item is the decision of the owner about the aim count check at 60 fps.
  - Progress (2026-12-24): both runs again, with 0 drops and 0 late camera frames. YUYV 100 fps passes all checks. MJPEG 60 fps fails only the aim count check.
  - Progress (2026-12-25): the same result, with all simulated sensors and with a fixed clock of the processor (docs/19 §2.7). Only the decision about the aim count check at 60 fps is open.
