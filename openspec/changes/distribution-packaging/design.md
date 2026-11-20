# Design

## Context

- The station embeds `web/dist` (rust-embed); the build is already one executable per target.
- docs/16 §2 defines the data directory and the portable mode (`station.portable`).
- CI builds on Linux and Windows (Windows non-blocking, Q-PLAT-2).

## Decisions

1. **Tools.** `cargo-deb` (deb metadata from `Cargo.toml`), `appimagetool` (AppDir from `packaging/linux/`), `cargo-wix` (WiX v3 source in `packaging/windows/`). Alternative: a general release tool such as cargo-dist. Rejected: it does not build AppImage or deb with the desktop file and group notes we need. The ADR records the choice.
2. **Naming.** `oosst-<version>-<os>-<arch>.<ext>`, except the conventional deb name `oosst_<version>_amd64.deb` and `oosst-<version>-x86_64.AppImage`.
3. **Licences and SBOM.** `cargo about generate` with an approved-licence list that matches `deny.toml`, plus `npx license-checker --production` for the web bundle, merged into `THIRD_PARTY_LICENSES.txt`. `cargo cyclonedx` for the SBOM.
4. **Linux permissions.** No udev rule is installed (UVC and ALSA devices are group-readable); the first-run diagnostic tells the user to join `video` and `audio`, with the exact command.
5. **Database version guard.** The station compares `PRAGMA user_version` with its own maximum; higher → refuse with the message; lower → backup, then migrate.

## Risks / Trade-offs

- [AppImage and old glibc] → Build on Ubuntu 22.04 (glibc 2.35) so the AppImage runs on 22.04 and newer.
- [Windows depends on new adapters] → The Windows artifacts are built only after `windows-support`; the 1.0 checklist blocks on them.

## Open Questions

- Windows code signing certificate (owner decision before 1.0).
