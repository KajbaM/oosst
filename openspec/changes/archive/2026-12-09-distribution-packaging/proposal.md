# Proposal

## Why

The station already builds as one executable with the web UI embedded (rust-embed of `web/dist`). Users still need a download they can install without a toolchain, on each supported OS, with desktop integration, correct device permissions, the licence notices of all dependencies, and a clear upgrade path. NFR-INST-001…005 state the goals but not the deliverables. M9 lists "Windows zip + MSI, Linux AppImage + deb".

## What Changes

- Define the release artifacts per platform:
  - Linux x86-64: AppImage (no install), `.deb` (Ubuntu 22.04+ and Debian 12+; desktop entry, icon, group notes; no udev rule, design decision 4), `.tar.gz` (the bare binary).
  - Windows 10/11 x64: `.zip` (portable) and `.msi` (Start menu entry, uninstall keeps the data). Windows needs the Windows device adapters first (Q-PLAT-2; change `windows-support`, before 1.0).
  - Each artifact: a SHA-256 checksum, an SBOM (CycloneDX) and `THIRD_PARTY_LICENSES` (generated offline by `cargo xtask licenses` and `cargo xtask sbom`, design decision 3).
- One self-contained executable per platform: the UI and the user guide embedded, `oosst-station --version` prints the version and the core version, the data directory and portable mode as in docs/16 §2.
- First run: the station opens the browser (NFR-INST-002), shows the setup assistant, and on Linux explains missing `video`/`audio` group membership (NFR-INST-005).
- Upgrades: a new version opens the old data directory; the database migrates (A12) after an automatic backup (NFR-REL-006); a downgrade is refused with a message.
- `cargo xtask package <target>` builds the artifacts locally and in the release workflow (`ci-release-process`).
- A packaging ADR in docs/15 (ADR-017): the tools (`dpkg-deb`, `appimagetool`, `cargo-wix`, design decision 1) and why not a general installer framework.

Requirement ids: NFR-INST-006, NFR-INST-007, NFR-INST-008 (new); NFR-INST-001 and NFR-INST-005 got concrete scenarios in the main specs (`spec-consolidation` task 2.2), so this change has no MODIFIED delta.

Out of scope:
- macOS and Linux arm64 packages (NFR-PORT-004 keeps them possible; not release targets, Q-PLAT-1).
- Automatic updates (NFR-INST-004: manual).
- Code signing of the Windows installer: the owner decides on a certificate before 1.0; the workflow has the step behind a secret.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `nfr-installability`: NFR-INST-006, NFR-INST-007, NFR-INST-008 (ADDED).

## Impact

- `xtask`: `package`, `licenses`, `sbom` commands. `packaging/` folder: desktop file, icons, deb control files, WiX source.
- `crates/oosst-station`: `--version`, first-run group diagnostic on Linux, downgrade refusal.
- `docs/design/15` (ADR), `docs/16` §2 (paths per package), user guide install pages (`user-documentation`).
