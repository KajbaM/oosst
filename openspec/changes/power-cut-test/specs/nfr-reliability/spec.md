## MODIFIED Requirements

### Requirement: NFR-REL-001 No loss of an accepted shot on a crash
The station SHALL commit each accepted shot to the library before it sends `shot.created`, so a crash or a power loss after `shot.created` loses no shot. A crash SHALL lose at most 1 s of trace when each commit takes at most 100 ms, and else at most 1 s plus the time of the last two commits.

Priority: M (Must) · Milestone: - · Origin: `docs/archive/05-non-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the station process is killed with SIGKILL while a simulator session records, at three different moments of the flush cycle, and the station starts again after each kill
- **THEN** each interrupted session is `recovered`, each shot that the station published with `shot.created` is stored with the same `score_tenths`, the stored trace ends at most 1 s before the last published aim sample, each published sample inside the stored spans is stored with the same time and position, and `PRAGMA integrity_check` is `ok`

#### Scenario: Durable commits
- **WHEN** the station opens the library
- **THEN** it sets `PRAGMA journal_mode=WAL` and `PRAGMA synchronous=FULL`, and it publishes nothing of a command that the library did not commit

#### Scenario: Crash during a slow commit
- **WHEN** another connection holds the write lock of the library, and the station process is killed with SIGKILL 2 s after the start of the commit that waits for the lock, and the station starts again
- **THEN** each shot that the station published with `shot.created` is stored with the same `score_tenths`, the stored trace ends at most 1 s plus the time of the last two commits before the last published aim sample, and `PRAGMA integrity_check` is `ok`

#### Scenario: A failed write with later changes
- **WHEN** a write is in progress, the station records a shot, and then the write fails
- **THEN** the shot command fails with "History write failed", the station publishes no `shot.created` for the shot, the session goes to `paused`, and the next write stores the trace samples of the failed write and the later samples

#### Scenario: Power cut
- **WHEN** the power of the computer fails at the arrival of `shot.created`, up to 1.7 s after it, or at the answer to a settings change (`tools/vm/power-cut.mjs`: QEMU is killed with SIGKILL), and the computer and the station start again
- **THEN** the session is `recovered`, each published shot is stored with the same `score_tenths`, the trace loses at most 1 s, the changed setting has its new value, and `PRAGMA integrity_check` is `ok`
