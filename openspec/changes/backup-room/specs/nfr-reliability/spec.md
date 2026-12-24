## MODIFIED Requirements

### Requirement: NFR-REL-014 The recording stops before the disk is full
The station SHALL pause a running session when the room is below 64 MB, and SHALL refuse a new session, a start, a resume and an import until the room is 96 MB. Room is the free space of the disk and the pages in the library without data. The end of a session, deletes and settings changes SHALL stay possible. A copy of the library SHALL NOT start without room for the copy and 64 MB.

Priority: M (Must) · Milestone: - · Ref: 14 §10

#### Scenario: Disk almost full
- **WHEN** a session runs and the room falls to 63 MB (`crates/oosst-station/src/session_actor/tests_outbox.rs`)
- **THEN** the session is `paused` with all samples stored, the clients get one error "The disk is almost full: 63 MB free", and `history.problem` of `GET /api/v1/diagnostics` has the same text

#### Scenario: Room again
- **WHEN** the user resumes the session with 95 MB of room, and then with 96 MB
- **THEN** the station refuses the first try with `storage_error`, and the second try gives a running session and no `history.problem`

#### Scenario: End without room
- **WHEN** the room is 10 MB and the user ends the paused session
- **THEN** the session is `ended` in the library, and the station refuses the next new session

#### Scenario: Deleted sessions give room
- **WHEN** the disk has 60 MB free and the user deletes sessions with 39 MB (`crates/oosst-station/src/history/room.rs`)
- **THEN** the station records again, because the library uses these pages again

#### Scenario: Copy of the library
- **WHEN** a library with 10 MB of data needs a backup and the disk has less than 74 MB free
- **THEN** no copy starts, and the error tells the needed and the free space

#### Scenario: Full disk at the start
- **WHEN** the station starts with less than 8 MB free, and the folder has 4 automatic backups
- **THEN** it deletes the oldest automatic backups until 64 MB are free, but keeps the newest one, and starts; without room after that, the message says that the disk is full
