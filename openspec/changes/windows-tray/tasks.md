# Tasks

## 1. Implementation

- [x] 1.1 Write the tests first for `tray::icon_pixels` (size, transparent corners, a different shape and colour for each state), then implement it. Verify: the tests pass in the Linux `cargo test`.
  - Result (2026-12-08): `tray/icon.rs` with 2 tests; `tray/win32.rs` has 1 test of the id mapping.
- [x] 1.2 Windows tray (`tray/win32.rs`, design D1 to D7): the window and the thread `oosst-tray`, the notification icon, the tooltip, the menu, the `TaskbarCreated` message and the delete at the end. Verify: the cross clippy for `x86_64-pc-windows-gnu` passes; `cargo xtask ci` passes in the Windows 10 VM.
  - Result (2026-12-08): the cross clippy for `x86_64-pc-windows-gnu` passes.
  - Windows VMs (2026-12-08, stack head): `cargo xtask ci` passed in the Windows 11 VM. In the Windows 10 VM, two load-sensitive tests failed in the full run (both in `openspec/GAPS.md`) (`fr_data_009_replay_emits_the_shots_and_repeats_within_tolerance`, `fr_cal_010_at_cal_06_wizard_mpi_zero_through_the_station`); each passed 3 of 3 runs alone. All other tests passed.
- [x] 1.3 Docs: ADR-021 and the ADR-011 note in docs/15, docs/14 §13, `packaging/windows/README.txt`, CHANGELOG. Verify: `openspec validate --all --strict`.

## 2. Verification

- [x] 2.1 Manual check in the Windows 10 and Windows 11 VMs: the icon shows each state (Ready, Session runs, Session paused, Camera lost) with its tooltip; a left click opens the UI; the menu Quit stops the station and removes the icon; the icon comes back after a restart of Explorer. Record the result here.
  - Windows 10 VM (2026-12-08, release build of the stack, station started in the desktop session with a scheduled task): the icon showed the green ring with the tooltip "Ready. http://127.0.0.1:8080/", then the red circle after a session start, the amber bars after a pause, and the orange triangle with "Camera lost. http://127.0.0.1:8080/" during a simulated camera disconnect (`POST /api/v1/simulator/events`, `camera_disconnect`). The right-click menu showed "Station: Session runs" (disabled), Open UI and Quit. A click on the icon opened the UI in Edge. Quit stopped the station ("OOSST station stops (tray Quit)", "history library closed") and the icon was gone. After `Stop-Process -Name explorer`, the log showed "status tray icon shown" again and the icon was back. Windows 10 moved the icon behind the "^" arrow after some minutes; the user docs say this now.
  - Windows 11 VM (2026-12-08, release build of the stack head `8135f6d`, same method): Windows 11 put the new icon behind the "^" arrow at once. The icon showed the green ring, the red circle after a session start, the amber bars after a pause, and the orange triangle with the tooltip "Camera lost. http://127.0.0.1:18095/" during a simulated camera disconnect. The right-click menu showed "Station: Ready" (disabled), Open UI and Quit. A left click opened the UI in a new Edge tab. After `Stop-Process -Name explorer`, the log showed "status tray icon shown" again and the icon was back. Quit stopped the station ("OOSST station stops (tray Quit)", "history library closed").
