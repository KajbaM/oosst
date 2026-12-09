# Tasks

## 1. Executable

- [x] 1.1 Write the tests first: `--version` output, the Linux group diagnostic, the downgrade refusal and the upgrade backup. Implement them (NFR-INST-006, NFR-INST-008). Verify: station tests pass.

## 2. Linux packages

- [x] 2.1 Add `packaging/linux/` (desktop file, icons, AppDir layout) and `cargo xtask package linux` (tar.gz, deb, AppImage, checksums). Verify: the three artifacts build; a clean Ubuntu 22.04 VM installs the deb, runs the AppImage and reaches the setup assistant (manual, recorded here).
  - Result (2026-12-03, agent): the clean VM check passed. Packages: the `linux` artifact of the release workflow run 47097063081 (`v0.9.0-rc.1`, `SHA256SUMS` OK). VM: a new overlay of the official Ubuntu 22.04.5 cloud image (`tools/vm/` image, user `test`), no desktop, deleted after the check.
    - deb: `sudo apt install ./oosst_0.9.0~rc.1_amd64.deb` installed it and `libasound2`. `oosst-station --version` gave `0.9.0-rc.1`. The station started, and the UI at `http://127.0.0.1:8080` showed the Live view with the readiness panel. With `--simulate basic_ap10.json`, Settings → Calibration wizard → Scale lock reached the setup assistant (black disk 101 px, setup range 60–250 px, the lens calculator link). `sudo apt remove oosst` kept `~/.local/share/oosst`.
    - AppImage: it started without `libfuse2` (the runtime of the current `appimagetool` is static), served the UI and gave the same version.
    - tar.gz: `oosst-station --version` in the extracted folder gave the same version.
    - Not checked (no desktop in the VM): the browser start and the tray icon. The station logged "could not open the browser" and "no status tray", as designed.
    - Found: `docs/user/install/linux.md` named the AppImage `OOSST-<version>-…`; the file is `oosst-<version>-…`, so the `chmod` command failed. Fixed.
- [x] 2.2 Add `cargo xtask licenses` and `cargo xtask sbom`. Verify: `THIRD_PARTY_LICENSES.txt` lists every crate and npm package of the build, and the SBOM validates.

- Progress (2026-11-21): `--version` and the Linux group diagnostic (`permissions.rs`, Diagnostics view, start-up log) are done; the downgrade refusal and the pre-migration backup had tests before. `cargo xtask package linux` builds the tar.gz and the deb here (the AppImage needs `appimagetool`, installed in `release.yml`); the packaged binary starts, serves the UI and writes its daily backup. The clean Ubuntu 22.04 VM check of 2.1 is open (manual). `cargo xtask licenses` lists 207 components; `cargo xtask sbom` writes CycloneDX 1.5.

## 3. Windows packages

- [x] 3.1 After `windows-support`: add `packaging/windows/` (WiX) and `cargo xtask package windows` (zip, msi). Verify: install and uninstall on Windows 11 keep the data directory (manual, recorded here).
  - Progress (2026-12-04, owner decision: release 0.8.0 has an experimental Windows zip with the simulator, no camera): `cargo xtask package windows` makes `oosst-<version>-windows-x86_64.zip` (station, `oosst-simulator.cmd`, the scenario `basic_ap10.json`, `README.txt`, licence and docs) and `SHA256SUMS`. The release workflow job `build-windows` builds it and runs `packaging/windows/smoke-test.ps1` (the station starts in portable mode, a session gets 100 processed simulator frames). `publish-draft` adds the zip and its checksum to the draft; a failed Windows job does not stop the Linux release. Open: the msi (WiX), and the install and uninstall check on Windows 11.
  - Progress (2026-12-08): `packaging/windows/oosst.wxs` (per-user msi, WiX 5.0.2, ADR-022), the icon `oosst.ico`, and `cargo xtask package windows` now builds the zip and the msi with one `SHA256SUMS`. `packaging/windows/msi-test.ps1` installs the msi without a dialog, starts the installed station, uninstalls it and checks that the library stays; the release job runs it. The README and `docs/user/install/windows.md` describe the camera, the microphone, the tray icon and the msi. Open: the run in the Windows 10 and Windows 11 VMs.
  - Windows 10 VM (2026-12-08, WiX 5.0.2 from `dotnet tool install`): `cargo xtask package windows` built the zip (8.6 MB) and the msi (7.2 MB) with one `SHA256SUMS`. `msi-test.ps1` passed: the msi installed in `C:\Users\test\AppData\Local\Programs\OOSST` without a dialog, with both start menu entries; the installed station gave `oosst-station 0.8.0 (core 0.8.0, library schema 10)` and answered; the uninstall removed the program folder and the start menu folder and kept `%LOCALAPPDATA%\OOSST\oosst.db`. Fixed: WiX wrote a `.wixpdb` file into `dist/` (now `-pdbtype none`).
  - Windows 11 VM (2026-12-08, stack head `8135f6d`): `cargo xtask package windows` built the zip (8.6 MB) and the msi (7.2 MB). `msi-test.ps1` passed: the msi installed in `C:\Users\test\AppData\Local\Programs\OOSST`, the installed station gave `oosst-station 0.8.0 (core 0.8.0, library schema 10)` and used `%APPDATA%\OOSST` and `%LOCALAPPDATA%\OOSST`; the uninstall kept `%LOCALAPPDATA%\OOSST\oosst.db`.

## 4. Docs

- [x] 4.1 Add the packaging ADR to docs/15, the per-package paths to docs/16 §2, and fill the install pages of the user guide. Verify: review.

## Workflow follow-up

- Archive this change with `/opsx:archive` after review.
