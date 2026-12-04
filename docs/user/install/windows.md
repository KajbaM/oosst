# Install OOSST on Windows (experimental)

The Windows build of OOSST is experimental. It runs the station with a simulated camera and microphone. You can try the user interface, sessions, History and the tools with it.

## What does not work yet

- Cameras. The Windows camera adapter is not done, so OOSST shows no camera on Windows.
- The microphone is not tested on Windows.
- There is no installer, no entry in the start menu and no status tray icon.

To train with a real camera, use OOSST on a Linux computer. See [Install OOSST on Linux](linux.md).

## Before you start

- A 64-bit computer with Windows 10 (version 22H2) or Windows 11.
- A web browser.

## Steps

1. Download `oosst-<version>-windows-x86_64.zip` from the releases page of the project.
2. Extract the zip to a folder, for example `Documents\OOSST`.
3. In the folder, double-click `oosst-simulator.cmd`. A console window opens.
   - Windows can show "Windows protected your PC", because the files have no signature. Click **More info**, then click **Run anyway**.
4. The browser opens OOSST. If it does not open, open `http://127.0.0.1:8080` in your browser.
5. Start a session. The simulated camera starts with the session and shows a simulated aiming trace.
6. To stop OOSST, close the console window.

`oosst-station.exe` without options starts the station without the simulator. To see the options, run `oosst-station.exe --help` in a terminal.

## Where OOSST keeps your data

| What | Where |
|---|---|
| Sessions, shots and traces (the library) | `%LOCALAPPDATA%\OOSST\oosst.db` |
| Backups of the library | `%LOCALAPPDATA%\OOSST\backups\` |
| Settings | `%APPDATA%\OOSST\` |

Settings → **Data** shows the location of the library and its backups.

## Keep OOSST on a USB drive (portable use)

1. Extract the zip to a folder on the drive.
2. In the same folder, make an empty file with the name `portable` (no file extension).
3. Start OOSST. OOSST keeps the settings and the library in the folder `data\` beside `oosst-station.exe`.

## Uninstall

1. Delete the folder of OOSST.
2. Your data stays. To delete it too, delete the two folders of the table above.

## Check

OOSST opens at `http://127.0.0.1:8080`, and the top bar shows **STATION CONNECTED**.

## Next

- [Quick start](../quick-start.md)
