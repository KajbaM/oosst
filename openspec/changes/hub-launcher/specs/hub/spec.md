## ADDED Requirements

### Requirement: FR-HUB-010 Start of the hub without a terminal
The msi SHALL add the start menu entry "OOSST range hub", the Windows zip SHALL have a start file for the hub, and the `.deb` SHALL add an application menu entry for the hub.

Priority: S (Should) · Milestone: - · Ref: 14 §7 · Origin: project owner request, 2026-12-29

#### Scenario: Start menu of Windows
- **WHEN** the user installs the msi (`packaging/windows/msi-test.ps1`)
- **THEN** the start menu has "OOSST", "OOSST simulator" and "OOSST range hub", and an uninstall removes them

#### Scenario: Entries of the packages
- **WHEN** `cargo xtask package` makes the packages (`xtask/src/package.rs`)
- **THEN** the `.deb` has `oosst-hub.desktop` with `oosst-station --hub`, and the zip has `oosst-hub.cmd`
