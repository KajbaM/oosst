## Why
A test started the station with damaged library files. Two results were wrong:

- A library file of 0 bytes, for example after a power cut, gave a new empty library without a message, although a good backup was there.
- One damaged column in one row of the session table stopped the complete session list of History (500).

## What Changes
- The station does not start with an empty library file when a good backup exists. It gives the same message as for a damaged library, and `restore-library` accepts the file (NFR-REL-010).
- A session with a damaged column is in the list as an unreadable session. The other sessions stay in the list (FR-HIST-001).

## Impact
Capabilities: nfr-reliability, history. Code: `history/repair.rs`, `history/mod.rs`, `history/query.rs`, `history/stored.rs`. No change of the schema.
