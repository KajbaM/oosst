## MODIFIED Requirements

### Requirement: NFR-DATA-002 Within a major version, newer apps read older .oosst files
Within a major version, the station SHALL read an older `.oosst` file or library: it SHALL migrate it to the current schema version without data loss. The station SHALL refuse a file, a library or a stream chunk of a newer version without a change, with a message that tells the user to install a newer station or update OOSST.

Priority: M (Must) · Milestone: - · Origin: `oosst-spec/docs/05-non-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the station opens the version-1 library fixture; a `.oosst` file has the same schema and the same migrations (`crates/oosst-station/src/history/tests.rs`)
- **THEN** `user_version` is `LATEST_VERSION`, `schema_migration` has one row per version, `backups/pre-migration-v1.db` exists, the integrity check gives `ok`, the 2 sessions and every `aim_sample` row stay, and the running session becomes `recovered`

#### Scenario: A newer file or library is refused with a clear message
- **WHEN** the user imports a `.oosst` file with `user_version` 999, and the station opens a library with `user_version` `LATEST_VERSION` + 1 (`crates/oosst-station/tests/session_archive.rs`, `crates/oosst-station/src/history/tests.rs`)
- **THEN** the import gives 400 with a message that contains "newer station" and the session list does not change, and the library is refused with a message that contains "newer station" and its bytes do not change

#### Scenario: A newer stream chunk is refused
- **WHEN** the decoder reads an `aim.v1` chunk with the container version 2 (`crates/oosst-core/src/stream/tests.rs`)
- **THEN** it gives `UnsupportedVersion(2)` with a message that contains "update OOSST", and a bad magic, unknown flags, a non-zero reserved field and a truncated chunk give their own errors
