## ADDED Requirements

### Requirement: NFR-INST-006 One self-contained executable
Each platform build SHALL be one executable that contains the web UI and the user guide, needs no runtime other than the operating system libraries, and prints its version and the core version with `--version`.

Priority: M (Must) · Milestone: M9 · Ref: 14, 16 §2 · Origin: project owner request, 2026-11-20

#### Scenario: Run from a fresh machine
- **WHEN** a user downloads the Linux `.tar.gz`, unpacks it and starts `oosst-station` on a clean Ubuntu 22.04
- **THEN** the station starts, opens the browser and serves the UI with no other install step

#### Scenario: Version
- **WHEN** the user runs `oosst-station --version`
- **THEN** it prints the release version, the core version and the library schema version, for example `oosst-station 1.0.0 (core 1.0.0, library schema 10)`

### Requirement: NFR-INST-007 Release artifacts per platform
Each release SHALL publish, per supported platform, the artifacts of the packaging table (Linux: AppImage, `.deb`, `.tar.gz`; Windows: `.zip`, `.msi`), each with a SHA-256 checksum, an SBOM and the third-party licence notices.

Priority: M (Must) · Milestone: M9 · Ref: 20 M9 · Origin: project owner request, 2026-11-20

#### Scenario: Linux artifacts
- **WHEN** the release workflow builds version 1.0.0
- **THEN** the release has `oosst-1.0.0-x86_64.AppImage`, `oosst_1.0.0_amd64.deb` and `oosst-1.0.0-linux-x86_64.tar.gz`, each with a `.sha256` file, and one `oosst-1.0.0.cdx.json` and `THIRD_PARTY_LICENSES.txt`

#### Scenario: Deb install and remove
- **WHEN** the user installs the `.deb` and then removes it
- **THEN** the install adds a desktop entry and an icon, and the removal keeps the data directory

### Requirement: NFR-INST-008 Upgrades keep the data and refuse downgrades
A new version SHALL open the data directory of an older version, back up the database and migrate it. An older version SHALL refuse a newer database with a message that names the schema version of the database and the highest schema version that it reads.

Priority: M (Must) · Milestone: M9 · Ref: 16 §2, A12 · Origin: project owner request, 2026-11-20

#### Scenario: Upgrade
- **WHEN** version 1.1.0 starts on the data directory of version 1.0.0
- **THEN** it writes a backup, migrates the database, and the saved sessions open in History

#### Scenario: Downgrade
- **WHEN** version 1.0.0 starts on a database of version 1.1.0
- **THEN** it does not open the database and shows "The history database has schema version 11; this station reads versions up to 10. Install a newer station. No changes made" (the database stores its schema version, not the release that wrote it)
