# Proposal: one-station

## Why

A user can start OOSST two times, for example with a second click on its icon. A run of two real stations with one library shows this:

- The second station takes the next free port and opens the same library.
- At its start it marks the running session of the first station as `recovered`. The two stations then write the same library and the same settings files, against rule A5.
- The second station does not get the camera, because the first one uses it. The user sees a page that does not work.

## What Changes

- The station holds a lock of the operating system beside the library while it runs.
- A second start with the same library opens the browser at the running station and ends. With `--no-open`, it ends with an error that has the address.
- A start directly after Quit waits until the old station closed the library.

## Capabilities

### New Requirements

- `nfr-reliability`: NFR-REL-013.

## Impact

- New `crates/oosst-station/src/library_lock.rs`, `main.rs`, new `tests/one_station.rs`.
- `docs/design/14-system-architecture.md` §10, `docs/design/16-data-model-and-storage.md` §2, `docs/user/troubleshooting.md`.
- A station and a hub on one computer still run together, because the hub has its own library.
