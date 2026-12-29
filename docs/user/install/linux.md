# Install OOSST on Linux

You download one file, start it, and OOSST opens in your browser.

> OOSST 1.0 is not released yet. The releases before 1.0, for example 0.8.0, are previews.

## Before you start

- A 64-bit Linux computer (x86-64), for example Ubuntu 22.04 or newer, Debian 12 or newer, or Fedora 39 or newer.
- A web browser.

## Steps

1. Download `oosst-<version>-x86_64.AppImage` from the releases page of the project.
2. Open a terminal in the download folder.
3. Make the file executable: `chmod +x oosst-*-x86_64.AppImage`.
4. Start the file: `./oosst-*-x86_64.AppImage`. The browser opens OOSST. An OOSST icon appears in the status area of the desktop.
5. To stop OOSST, right-click the icon and select **Quit**.

A click on the icon opens OOSST in the browser. The tooltip of the icon shows the state of OOSST and its address. On GNOME, the icon shows only with the AppIndicator extension. When you started OOSST in a terminal, Ctrl+C in the terminal also stops OOSST. When you close the terminal or log out, OOSST saves the open session and stops.

On Debian and Ubuntu, you can also install the `.deb` package: `sudo apt install ./oosst_<version>_amd64.deb`. Then start **OOSST** from the application menu. The entry **OOSST range hub** shows all lanes of a range on one screen: see [Run a range with the hub](../use/range-hub.md).

## Where OOSST keeps your data

| What | Where |
|---|---|
| Sessions, shots and traces (the library) | `~/.local/share/oosst/oosst.db` |
| Backups of the library | `~/.local/share/oosst/backups/` |
| Settings | `~/.config/oosst/` |

Settings → **Station** → **Data** shows the location of the library and its backups.

## Keep OOSST on a USB drive (portable use)

1. Put the AppImage in a folder on the drive.
2. In the same folder, make an empty file with the name `portable`: `touch portable`.
3. Start the AppImage. OOSST keeps the settings and the library in the folder `data/` beside the AppImage.

To keep only the library in another folder, set **Library folder (after a restart, empty for the system folder)** in Settings → **Station** → **Data storage**. Turn on **Advanced mode** first. See [Simple and advanced mode](../use/settings.md#simple-and-advanced-mode). Then start OOSST again.

## Update

Your sessions and settings stay. At the first start, a new version can change the library. OOSST then makes a copy of the library first. The older version cannot open the changed library.

1. End the session. Then stop OOSST: right-click its icon and select **Quit**.
2. Make sure that the disk has free space for one more copy of the library.
3. Install the new version:
   - AppImage: download the new file, make it executable and start it. If you use a USB drive, put the file in the same folder as before. Then delete the old file.
   - Package: `sudo apt install ./oosst_<version>_amd64.deb`. Then start **OOSST** from the application menu.
4. Wait until the browser shows OOSST. With a large library, the first start takes longer.

Settings → **Station** → **Data** shows this copy with the kind **BEFORE UPDATE**. The version is in Diagnostics → **About**.

## Uninstall

1. Delete the AppImage file, or remove the package: `sudo apt remove oosst`.
2. Your data stays. To delete it too, delete the two folders of the table above.

## Check

OOSST opens at `http://127.0.0.1:8080`, and the top bar shows the green connection symbol (on a wide screen with the text **STATION CONNECTED**).

## Next

- [Quick start](../quick-start.md)
