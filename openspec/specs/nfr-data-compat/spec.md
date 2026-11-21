# Nfr Data Compat Specification

## Purpose
Requirements for nfr data compat. Migrated from `oosst-spec/docs`. Narrative detail stays in the referenced documents.

## Requirements

### Requirement: NFR-DATA-001 Schema versioned (user_version)
The library database SHALL record its schema version in `PRAGMA user_version`, SHALL migrate only forward in numbered steps, and each migration SHALL be tested with the fixture databases of the earlier versions.

Priority: M (Must) · Milestone: - · Origin: `oosst-spec/docs/05-non-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the station opens the version-1 fixture `testdata/storage/history-v1.db` or the version-2 fixture `testdata/storage/history-v2.db`
- **THEN** the station migrates the library one version at a time to `LATEST_VERSION`, writes a row in `schema_migration` for each version, keeps a backup `backups/pre-migration-v<n>.db` of the fixture version `<n>`, and the library keeps all sessions, shots and aim data of the fixture

#### Scenario: Newer schema is refused
- **WHEN** the station opens a library with a `user_version` above `LATEST_VERSION`
- **THEN** the station refuses the library with a message that tells the user to install a newer station, and does not change the file

### Requirement: NFR-DATA-002 Within a major version, newer apps read older .oosst files
The system SHALL satisfy this requirement: Within a major version, newer apps read older `.oosst` files. Older apps reject newer files with a clear message.

Priority: M (Must) · Milestone: - · Origin: `oosst-spec/docs/05-non-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the behaviour is exercised as the referenced document describes
- **THEN** the result satisfies the requirement text above

### Requirement: NFR-DATA-003 Storage ≤ 50 MB per 90-minute session with default settings
The recorded streams of a 90-minute session with the default settings SHALL take 50 MB or less.

Priority: S (Should) · Milestone: - · Origin: `oosst-spec/docs/05-non-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the chunk writers record 90 minutes of aim records at 250 fps, the audio envelope at its nominal rate and one system performance record each second, with the default `storage.chunk_target_ms`
- **THEN** the chunks take 50 000 000 bytes or less before compression
