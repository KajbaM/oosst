# Tasks: live-send-at-once

- [x] 1.1 Turn on `TCP_NODELAY` for the accepted connections and for the hub relay (`nfr_lat_002_an_accepted_connection_sends_at_once`).
- [x] 1.2 Confirm the last sample before a tracking loss and release it in the hub (`fr_det_009_a_confirmed_last_sample_is_released_without_a_next_aim_message`, `fr_det_009_a_frame_without_a_target_confirms_the_sample_before_it`).
- [x] 1.3 Correct the log capture of the settings tests (`a10_a_callsite_used_first_by_another_thread_is_still_logged`).
- [x] 1.4 Measure the browser latency before and after, and repeat the end-to-end check 25 times on 4 processors: 25 passed, p95 24.0 to 48.1 ms.
- [x] 1.5 Update docs/08 §6.2, docs/17 §3.9 and the flaky test entry in `openspec/GAPS.md`.
