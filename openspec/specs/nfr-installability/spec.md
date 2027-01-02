# NFR Installability Specification

## Purpose
Installation of the station: the download per OS, the browser start, the data directory, updates and Linux device permissions. Narrative: `docs/design/16-data-model-and-storage.md` §2 and `docs/design/14-system-architecture.md` §13.

## Requirements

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

### Requirement: NFR-INST-002 Starting the app opens the UI in the default browser automatically
The station SHALL open its local URL in the default browser when it is ready, unless `--no-open` is given, and SHALL print the URL on the console.

Priority: M (Must) · Milestone: - · Origin: `docs/archive/05-non-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the user starts `oosst-station` without options
- **THEN** the options have `open_browser` true (the schema default of `station.open_browser`), the station prints `OOSST station ready at http://127.0.0.1:<port>/ (listening on <address>)`, and it opens that URL with `xdg-open` on Linux

#### Scenario: No browser
- **WHEN** the user starts the station with `--no-open`, or the browser does not open
- **THEN** the station does not open a browser, or it logs a warning that tells the user to open the URL manually, and it still serves the UI

#### Scenario: Tray indicator
- **WHEN** the station runs on a Linux desktop with a status tray
- **THEN** a tray icon shows the station state and gives Open UI and Quit actions

#### Scenario: Windows notification area icon
- **WHEN** the station runs on Windows 10 or Windows 11 without `--no-tray` (`crates/oosst-station/src/tray/win32.rs`; `nfr_inst_002_tray_icon_pixels_have_one_colour_for_each_state`, manual check in the Windows VMs)
- **THEN** an icon in the notification area shows the station state in its colour and tooltip, a left click opens the UI, the right-click menu gives Open UI and Quit, and Quit stops the station as Ctrl-C does

#### Scenario: Tray of the range hub
- **WHEN** the program runs with `--hub` and 1 of 2 known lanes is online (`fr_hub_010_the_tray_of_a_hub_shows_the_lanes_that_are_online`)
- **THEN** the tray has the title "OOSST range hub", and its menu shows "Range hub: Lanes online: 1 of 2"

### Requirement: NFR-INST-003 Library and backups in one data directory (16-data-model-and-storage.md §2)
The station SHALL keep the library `oosst.db` and its `backups/` folder in one data directory (`16-data-model-and-storage.md` §2): on Linux `$XDG_DATA_HOME/oosst/`. The settings files SHALL be in the settings folder of the OS (on Linux `$XDG_CONFIG_HOME/oosst/`). Portable mode SHALL keep everything next to the executable.

Priority: M (Must) · Milestone: - · Origin: `docs/archive/05-non-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the station starts with `XDG_DATA_HOME` set to a folder and without `OOSST_HISTORY_PATH` (`crates/oosst-station/tests/calibration_wizard.rs`, `start_with_default_library` in `crates/oosst-station/tests/common/mod.rs`)
- **THEN** the library is `oosst/oosst.db` in that folder

#### Scenario: Backups are next to the library
- **WHEN** the station migrates the version-1 library fixture, and lists and prunes the backups of a library (`crates/oosst-station/src/history/tests.rs`, `crates/oosst-station/src/history/backups.rs`)
- **THEN** the migration writes `backups/pre-migration-v1.db` next to the library, the list has the automatic backup `backups/oosst-20261121T101500Z-auto.db` and the pre-migration copy with the kind `update`, and the prune keeps 7 automatic backups and every manual backup

#### Scenario: Portable mode and library folder
- **WHEN** the station starts with `--portable`, then with `station.data_dir` set, then with `station.portable` true (`crates/oosst-station/tests/locations.rs`)
- **THEN** `--portable` keeps the settings and the library in `data/` beside the executable and writes nothing to the OS folders; `station.data_dir` puts the library in that folder; `station.portable` puts only the library in `data/` beside the executable

### Requirement: NFR-INST-004 Updates are manual (download new version)
The station SHALL have no automatic update function: the user installs a new version. A new version SHALL back up and migrate an older library automatically when it opens it.

Priority: M (Must) · Milestone: - · Origin: `docs/archive/05-non-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** a new station version opens a library of an older schema version
- **THEN** it writes `backups/pre-migration-v<old>.db` next to the library before the first migration, then it runs each migration in one transaction with its `user_version` change, and the stored sessions stay readable

#### Scenario: Older station and newer library
- **WHEN** a station opens a library with a schema version above its latest version
- **THEN** it refuses the library with "Install a newer station. No changes made", and the file does not change

#### Scenario: Update without room
- **WHEN** the disk has no room for the copy before the migration, and the folder has 4 automatic backups (`crates/oosst-station/src/history/backups.rs`)
- **THEN** the station deletes the oldest automatic backups until the copy has room, but keeps the newest one and every manual backup; when their size is not sufficient, it deletes none, does not start, and tells the needed and the free space

#### Scenario: Restore of an older backup
- **WHEN** a station that updated the library restores another backup of the older schema version (`crates/oosst-station/src/history/tests_v13.rs`)
- **THEN** the copy of the update does not change, and the owner can restore it too

### Requirement: NFR-INST-005 Linux check of the camera and audio groups
On Linux the station SHALL show a missing `video` or `audio` group with the command that adds it only when the process is not a member and no device node of that kind gives it read and write access. The missing membership alone SHALL NOT give a hint, because logind gives the user of the seat an ACL entry on the device nodes (`uaccess`).

Priority: S (Should) · Milestone: - · Origin: `docs/archive/05-non-functional-requirements.md`; refined 2026-12-16 (`ui-settings-consistency`)

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the station process on Linux is not a member of the `video` and `audio` groups of `/etc/group`, and no `/dev/video*` node and no `/dev/snd/pcmC*D*c` node gives it read and write access (`crates/oosst-station/src/permissions.rs`)
- **THEN** `station.permissions` of `GET /api/v1/diagnostics` has `missing` `["video", "audio"]`, `video_access` and `audio_access` false, and the hint "Join the groups with `sudo usermod -aG video,audio <user>`, then log out and log in again.", the station logs the hint at start, and the Diagnostics view shows it

#### Scenario: No missing group
- **WHEN** the process is a member of both groups, or the system has no group of that name
- **THEN** the check has no hint, and a group that the system does not have has the value `null`

#### Scenario: Access through an ACL entry
- **WHEN** the process is not a member of the `video` and `audio` groups, and a device node of each kind gives it read and write access, for example through the ACL entry `user:<user>:rw-` of logind
- **THEN** `missing` is empty, `video_access` and `audio_access` are true, the check has no hint, and the Diagnostics view shows no permission warning

#### Scenario: No device node
- **WHEN** the system has no device node of a kind, for example before the camera is connected
- **THEN** the access of that kind is `null`, and the check gives no hint for its group; an open error of the device gives its own hint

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

#### Scenario: Service without its data folder
- **WHEN** the user deletes `/var/lib/oosst` and then installs the `.deb` again or starts the service (`packaging/linux/deb-test.sh`)
- **THEN** systemd makes the folder for the user `oosst`, and the station starts with an empty library

### Requirement: NFR-INST-008 Upgrades keep the data and refuse downgrades
A new version SHALL open the data directory of an older version, back up the database and migrate it. An older version SHALL refuse a newer database with a message that names the schema version of the database and the highest schema version that it reads.

Priority: M (Must) · Milestone: M9 · Ref: 16 §2, A12 · Origin: project owner request, 2026-11-20

#### Scenario: Upgrade
- **WHEN** version 1.1.0 starts on the data directory of version 1.0.0
- **THEN** it writes a backup, migrates the database, and the saved sessions open in History

#### Scenario: Update with the packages
- **WHEN** the `.deb` or the msi of the new version replaces the package of the last published release, which has a shooter, a changed setting and, in the `.deb` test, a session (`packaging/linux/deb-test.sh`, `packaging/windows/msi-test.ps1`)
- **THEN** one version is installed, the service of the `.deb` runs the new version without a command of the user, and the data is the same

#### Scenario: Downgrade
- **WHEN** version 1.0.0 starts on a database of version 1.1.0
- **THEN** it does not open the database and shows "The history database has schema version 11; this station reads versions up to 10. Install a newer station. No changes made" (the database stores its schema version, not the release that wrote it)

### Requirement: NFR-INST-011 A failed start shows its reason in the browser
When the station would open the browser and its start fails, it SHALL open a page with the error and the path of the log file. For a damaged library with a good backup, the page SHALL have a button that restores the backup (NFR-REL-010) and starts the station again with the same options. Another web site SHALL NOT be able to start the restore. A start in a Linux terminal shows the error only there.

Priority: S (Should) · Milestone: - · Ref: 14 §10

#### Scenario: Start from an icon
- **WHEN** the station starts without a terminal and its library is damaged (`crates/oosst-station/tests/one_station.rs`)
- **THEN** the browser opens a page with the title "OOSST did not start" and the text of the error, and the program ends with exit code 1

#### Scenario: Restore button
- **WHEN** the library is damaged, a good backup exists, and the user clicks "Use the backup from <time>" (`crates/oosst-station/tests/one_station.rs`)
- **THEN** the library has the sessions of the backup, the damaged library stays as `oosst.damaged-1.db`, and the station starts again with the same options

#### Scenario: Other web site
- **WHEN** a request has another host name or a wrong token (`crates/oosst-station/src/start_error_page.rs`)
- **THEN** the answer has the status 404, and the library does not change

#### Scenario: Used port
- **WHEN** another program uses the port of the option `--port` (`crates/oosst-station/src/network.rs`)
- **THEN** the error names the port and tells the user to select another port with `--port`

#### Scenario: Restore that fails
- **WHEN** the restore cannot move a file of the library (`crates/oosst-station/src/history/tests_repair.rs`)
- **THEN** all files of the library have their old names again, the page shows the reason, and the user can click the button again

#### Scenario: Power cut in a restore
- **WHEN** the power fails after the damaged library got its new name, and before the backup got the name of the library
- **THEN** the next start puts the backup in place, and does not make an empty library
