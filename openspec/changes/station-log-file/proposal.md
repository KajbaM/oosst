## Why

The station writes its log to the standard output only. A station that starts from an icon has no terminal, so the user cannot see why the station does not start, and a bug report has no log. `docs/design/14` §11 and `docs/design/16` §2 describe rotating log files, but they were not built.

## What Changes

- The station writes its log to `logs/oosst.log` beside the library, with four older files. The files use 25 MB at most.
- An error that ends the start and each panic are in the log file.
- The diagnostics bundle has the last lines of the log.
- The Diagnostics view has the section "Log" with the file, its size and the lost lines.

## Capabilities

### Modified Capabilities
- `data-storage`: new requirement FR-DATA-010; FR-DATA-008 has the log.

## Impact

`log_file.rs` and `logging.rs` of the station, the Diagnostics view, and the documents. No new dependency. The file format of the library does not change.
