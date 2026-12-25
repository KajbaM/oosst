## ADDED Requirements

### Requirement: NFR-PERF-013 History stays fast with a large library
With 500 stored sessions and 30 000 shots, the station SHALL give the session list and the progress data of History in 1 s or less on the reference computer. The time to open or delete one session SHALL NOT grow with the number of the other stored sessions: each table with rows of a session SHALL have an index for them.

Priority: S (Should) · Milestone: - · Ref: 16 §4.7a, 16 §5

#### Scenario: Session list and progress data
- **WHEN** the library has 500 sessions with 60 shots, 90 sounds and 15 minutes of samples each, and the release build reads the session list and the progress data (`crates/oosst-station/src/history/tests_large.rs`, an ignored test, because its library has 3.8 GB)
- **THEN** the median of three reads is 1 s or less for each of the two

#### Scenario: No read of all rows
- **WHEN** the station deletes a session, and the rows of the other tables go away with it (`crates/oosst-station/src/history/tests_reads.rs`)
- **THEN** each table finds these rows with an index, also in a library that an earlier version made

#### Scenario: Same values
- **WHEN** the station reads only the necessary parts of the stored texts for the session list
- **THEN** the totals and the texts of each entry are equal to the ones of the session, and a session whose text is not JSON is in the list with the status `unreadable`
