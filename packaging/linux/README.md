# Linux packaging files

`cargo xtask package linux` uses these files to make the release artifacts (distribution-packaging, NFR-INST-007):

- `oosst.desktop`: the application menu entry (deb and AppImage).
- `oosst-hub.desktop`: the application menu entry of the range hub (deb, FR-HUB-010). The AppImage can have only one entry.
- `oosst.svg`: the application icon, the mark of the top bar of the station UI. `web/public/favicon.svg` is the same file (a test checks it).
- `oosst.png`: the same mark as a 256 × 256 PNG, for the AppImage (`appimagetool` makes `.DirIcon` from it). It is the 256 × 256 image of `packaging/windows/oosst.ico` (a test checks it).
- `AppRun`: the AppImage entry point.
- `copyright`: the Debian copyright file.
- `oosst.service`: the systemd unit of a station without a screen (deb only, NFR-INST-010).
- `postinst` and `prerm`: the maintainer scripts of the deb. `postinst` makes the system user `oosst`. `prerm` stops and disables the service.
- `deb-test.sh`: the install, update and remove test of the deb. The release workflow runs it with the deb of the last published release. It installs a service and deletes `/var/lib/oosst`: run it on a test computer only, for example the Ubuntu VM of `tools/vm/`.

Build the web UI first (`npm --prefix web run build`). The AppImage needs `appimagetool` on the `PATH`; without it, the command makes the archive and the deb and tells that it skipped the AppImage.
