### Fixed

- A range hub writes each session file that it collects to the disk, not to the memory (FR-HUB-007, `hub-collect-memory`). Before, two large files could fill the memory of a small computer.
- An import and a collection use a folder next to the library, not the temporary folder of the OS, which is in the memory on a Raspberry Pi (NFR-SEC-003). The next start deletes the folder when a power cut stops an import.
