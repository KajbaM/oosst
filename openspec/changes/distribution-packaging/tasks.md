# Tasks

## 1. Executable

- [ ] 1.1 Write the tests first: `--version` output, the Linux group diagnostic, the downgrade refusal and the upgrade backup. Implement them (NFR-INST-006, NFR-INST-008). Verify: station tests pass.

## 2. Linux packages

- [ ] 2.1 Add `packaging/linux/` (desktop file, icons, AppDir layout) and `cargo xtask package linux` (tar.gz, deb, AppImage, checksums). Verify: the three artifacts build; a clean Ubuntu 22.04 VM installs the deb, runs the AppImage and reaches the setup assistant (manual, recorded here).
- [ ] 2.2 Add `cargo xtask licenses` and `cargo xtask sbom`. Verify: `THIRD_PARTY_LICENSES.txt` lists every crate and npm package of the build, and the SBOM validates.

## 3. Windows packages

- [ ] 3.1 After `windows-support`: add `packaging/windows/` (WiX) and `cargo xtask package windows` (zip, msi). Verify: install and uninstall on Windows 11 keep the data directory (manual, recorded here).

## 4. Docs

- [ ] 4.1 Add the packaging ADR to docs/15, the per-package paths to docs/16 §2, and fill the install pages of the user guide. Verify: review.

## Workflow follow-up

- Archive this change with `/opsx:archive` after review.
