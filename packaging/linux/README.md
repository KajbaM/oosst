# Linux packaging files

`cargo xtask package linux` uses these files to make the release artifacts (distribution-packaging, NFR-INST-007):

- `oosst.desktop`: the application menu entry (deb and AppImage).
- `oosst.svg`: the application icon.
- `AppRun`: the AppImage entry point.
- `copyright`: the Debian copyright file.

Build the web UI first (`npm --prefix web run build`). The AppImage needs `appimagetool` on the `PATH`; without it, the command makes the archive and the deb and tells that it skipped the AppImage.
