# Proposal: orderly-stop

## Why

A run of the real station shows this:

- Ctrl-C and the tray Quit action commit the open session, close the library and withdraw the mDNS record.
- `SIGTERM` ends the process at once. `systemctl stop`, a restart of a Raspberry Pi, a package update and the logout from a desktop send this signal. The last part of the trace is lost, and the write-ahead log stays beside the library.
- The close of the terminal (`SIGHUP`) has the same result. On Windows, the close of the console window, the logout and the shutdown have it too.

No accepted shot is lost (NFR-REL-001), but these are normal ends of the station, not crashes.

## What Changes

- The station handles each of these requests as it handles Ctrl-C.
- On Windows, the tray window gets the logout and the shutdown, because Windows does not send the console events to a program that has a window.
- A station that `nohup` started continues when its terminal closes.

## Capabilities

### New Requirements

- `nfr-reliability`: NFR-REL-012.

## Impact

- New `crates/oosst-station/src/stop_request.rs`, `main.rs`, `tray/win32.rs`, new `tests/orderly_stop.rs`.
- `docs/design/14-system-architecture.md` §10, `docs/user/install/`.
- Not built: without the tray (`--no-tray`), a Windows logout ends the station as a crash does.
