### Fixed

- The import of a large session file needs only a few MB of memory (NFR-SEC-003, `session-import-memory`). Before, the station held the complete file in memory, which can stop a small computer such as a Raspberry Pi.
