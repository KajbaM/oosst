## ADDED Requirements

### Requirement: NFR-REL-012 A stop request of the operating system closes the library
The station SHALL stop as it does for Quit when the operating system asks it to stop: it commits the open session, closes the library and ends with exit code 0. On Linux the requests are `SIGTERM` and `SIGHUP`. On Windows they are Ctrl-Break, the close of the console window, and, with the tray icon, the logout and the shutdown. The station SHALL ignore `SIGHUP` when its parent process set it to ignored.

Priority: M (Must) · Milestone: - · Ref: 14 §10

#### Scenario: Signal on Linux
- **WHEN** a session runs, the reader of the console output is gone, and the station gets `SIGTERM` or `SIGHUP` (`crates/oosst-station/tests/orderly_stop.rs`)
- **THEN** the station ends with exit code 0, and no `oosst.db-wal` file stays beside the library

#### Scenario: Station without its terminal
- **WHEN** `nohup` started the station and the station gets `SIGHUP`
- **THEN** the station continues and the session stays `running`

#### Scenario: Console event on Windows
- **WHEN** a session runs and the station gets Ctrl-Break
- **THEN** the station ends with exit code 0, and no `oosst.db-wal` file stays beside the library

#### Scenario: Logout from Windows
- **WHEN** the tray window gets `WM_ENDSESSION` (`crates/oosst-station/src/tray/win32.rs`)
- **THEN** the window deletes the icon and starts the Quit action, and it waits at most 10 s for the end of the station; a cancelled logout changes nothing

#### Scenario: Camera that does not answer
- **WHEN** a camera request waits 60 s for its answer and the station gets `SIGTERM`
- **THEN** the library closes, and the station ends at most 2 s later without the answer of the camera
