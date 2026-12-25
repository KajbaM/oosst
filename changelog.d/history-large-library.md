### Changed

- The session list and the progress page of History open faster when the library has many sessions (NFR-PERF-013, `history-large-library`).
- The library has the new schema version 14. An earlier version of OOSST cannot open it (NFR-PERF-013, `history-large-library`).

### Fixed

- The deletion of a session no longer reads the data of all other sessions (NFR-PERF-013, `history-large-library`).
- The text filter of the session list finds the characters `%` and `_` exactly (FR-NET-008, `history-large-library`).
