## ADDED Requirements

### Requirement: NFR-REL-011 Recovery from a failed write of the library
After a failed write of the library, the station SHALL pause the session and SHALL keep the recorded samples for the next write. It SHALL start at most one automatic write per second until a write is good. The UI SHALL show the storage error until the next good write, and the diagnostics SHALL keep the number of failed writes. The log SHALL have one line for the start and one for the end of the problem.

Priority: M (Must) · Milestone: - · Ref: 14 §10

#### Scenario: Disk stays full
- **WHEN** a write fails, the camera sends 100 samples per second, and the next writes fail too (`crates/oosst-station/src/session_actor/tests_outbox.rs`)
- **THEN** the clients get one error for each try, with one try per second, and the session is `paused`

#### Scenario: Space again
- **WHEN** the next write is good
- **THEN** the library has the samples of the failed write, `history.problem` of `GET /api/v1/diagnostics` is `null`, `history.errors` keeps its count, and the storage banner goes away (`web/e2e/ui.spec.ts`)

#### Scenario: Refused command
- **WHEN** the owner restores a damaged backup and the station refuses it
- **THEN** the answer of the command has the reason, and the storage banner does not show
