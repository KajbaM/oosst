# Tasks: orderly-stop

- [x] 1.1 Handle the stop requests of Linux and Windows in `stop_request.rs`. Verify: `nfr_rel_012_a_signal_closes_the_library` and `nfr_rel_012_nohup_keeps_the_station_without_its_terminal` pass on Linux.
- [x] 1.2 Verify `nfr_rel_012_a_console_event_closes_the_library` on Windows.
- [x] 1.3 Handle `WM_ENDSESSION` in the tray window. Verify: `nfr_rel_012_the_end_of_the_windows_session_stops_the_station` passes on Windows.
- [x] 1.4 Limit the wait for device calls at the end. Verify: `nfr_rel_012_a_camera_that_hangs_does_not_stop_the_end` passes (before: the end took 9.7 s).
