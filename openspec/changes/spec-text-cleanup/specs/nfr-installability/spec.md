## MODIFIED Requirements

### Requirement: NFR-INST-001 One download per OS
Each supported OS SHALL have one download that runs the station. The portable variant SHALL run without admin rights. The station SHALL need no runtime dependency other than a browser.

Priority: M (Must) · Milestone: - · Ref: 15, 16 §2 · Origin: `docs/archive/05-non-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** `cargo xtask package linux` builds the Linux artifacts (`xtask/src/package.rs`; `nfr_inst_007_debian_metadata`, `nfr_port_001_deb_needs_glibc_2_35_only`)
- **THEN** `oosst-<version>-linux-x86_64.tar.gz` holds the one station executable (the UI is embedded), the licences, the docs and the desktop file, and the deb depends only on `libc6 (>= 2.35)`

#### Scenario: Portable mode needs no admin rights
- **WHEN** a file named `portable` is beside the executable, or the user starts it with `--portable` (`crates/oosst-station/src/locations.rs`, `nfr_inst_007_flag_or_marker_file_is_the_full_portable_mode`)
- **THEN** the settings and the library go to `data/` beside the executable, and the station writes no system folder

#### Scenario: Windows download
- **WHEN** a user downloads the Windows zip and starts the executable without admin rights
- **THEN** the station starts and the browser opens the UI

## RENAMED Requirements

- FROM: `### Requirement: NFR-INST-005 Linux`
- TO: `### Requirement: NFR-INST-005 Linux check of the camera and audio groups`
