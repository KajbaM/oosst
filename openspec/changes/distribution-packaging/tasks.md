# Tasks

## 1. Executable

- [x] 1.1 Write the tests first: `--version` output, the Linux group diagnostic, the downgrade refusal and the upgrade backup. Implement them (NFR-INST-006, NFR-INST-008). Verify: station tests pass.

## 2. Linux packages

- [ ] 2.1 Add `packaging/linux/` (desktop file, icons, AppDir layout) and `cargo xtask package linux` (tar.gz, deb, AppImage, checksums). Verify: the three artifacts build; a clean Ubuntu 22.04 VM installs the deb, runs the AppImage and reaches the setup assistant (manual, recorded here).
- [x] 2.2 Add `cargo xtask licenses` and `cargo xtask sbom`. Verify: `THIRD_PARTY_LICENSES.txt` lists every crate and npm package of the build, and the SBOM validates.

- Progress (2026-11-21): `--version` and the Linux group diagnostic (`permissions.rs`, Diagnostics view, start-up log) are done; the downgrade refusal and the pre-migration backup had tests before. `cargo xtask package linux` builds the tar.gz and the deb here (the AppImage needs `appimagetool`, installed in `release.yml`); the packaged binary starts, serves the UI and writes its daily backup. The clean Ubuntu 22.04 VM check of 2.1 is open (manual). `cargo xtask licenses` lists 207 components; `cargo xtask sbom` writes CycloneDX 1.5.

## 3. Windows packages

- [ ] 3.1 After `windows-support`: add `packaging/windows/` (WiX) and `cargo xtask package windows` (zip, msi). Verify: install and uninstall on Windows 11 keep the data directory (manual, recorded here).

## 4. Docs

- [x] 4.1 Add the packaging ADR to docs/15, the per-package paths to docs/16 §2, and fill the install pages of the user guide. Verify: review.

## Workflow follow-up

- Archive this change with `/opsx:archive` after review.
