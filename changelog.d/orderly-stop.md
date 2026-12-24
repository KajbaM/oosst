### Fixed

- `systemctl stop`, a restart of the computer, the logout and the close of the terminal stop the station as Quit does (NFR-REL-012, `orderly-stop`). Before, the station ended at once and lost the last part of the trace of an open session.
- A camera driver that does not answer no longer delays the end of the station.
