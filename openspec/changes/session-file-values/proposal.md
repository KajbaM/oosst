## Why
A test sent damaged session files to the station. The import accepted some of them, because SQLite stores a value of each type in each column. One session with a wrong value then stopped the complete session list of History (500), and the user could not open or delete it there. A target definition with a size of 1e300 mm made the scoring panic: a file did not get the checks of the target editor.

## What Changes
- The import runs the integrity check of SQLite and reads each value of the file one time. It refuses a file with a wrong value and names the column (FR-DATA-005).
- The import decodes the parts of the `aim.v1` and `audio.env.v1` streams, and checks the header and the compression of the other streams.
- A target definition in a file must pass the same check as a custom target. A size in a target definition can be 10 000 mm at most (FR-SCO-008).
- `GET /api/v1/sessions` answers 400, not 500, for a `cursor` that no answer gave.

## Impact
Capabilities: data-storage, scoring. Code: `history/file_values.rs` (new), `history/archive.rs`, `history/aim.rs`, `targets.rs` of the core, `sessions_api.rs`. No change of the schema. The libraries of the test data and a real library have no value that the new checks refuse.
