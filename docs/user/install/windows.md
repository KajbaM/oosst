# Install OOSST on Windows (experimental)

The Windows build of OOSST is experimental. It works with a USB camera and a microphone, or with a simulated camera and microphone. We test it less than the Linux build. Tell us about problems: see [FAQ](../faq.md).

> OOSST 0.8.0 has only the Windows zip, and the zip works only with the simulator. The msi and the support for cameras come with the next release.

## Before you start

- A 64-bit computer with Windows 10 (version 22H2) or Windows 11.
- A web browser.
- For training: a USB camera (UVC) and a microphone. See [Camera](../hardware/camera.md) and [Microphone](../hardware/microphone.md).

## Steps: install with the msi

1. Download `oosst-<version>-windows-x86_64.msi` from the releases page of the project.
2. Double-click the msi.
   - Windows can show "Windows protected your PC", because the files have no signature. Click **More info**, then click **Run anyway**.
3. The installer needs no administrator rights. It installs OOSST for your Windows user in `%LOCALAPPDATA%\Programs\OOSST`. It adds two entries to the start menu: **OOSST** and **OOSST simulator**.
4. In the start menu, click **OOSST**. A console window opens, and the browser opens OOSST. If the browser does not open, open `http://127.0.0.1:8080` in your browser.

**OOSST simulator** starts OOSST with a simulated camera and microphone. Use it to try the user interface without a camera.

## Steps: use the zip (portable)

1. Download `oosst-<version>-windows-x86_64.zip` from the releases page of the project.
2. Extract the zip to a folder, for example `Documents\OOSST`.
3. In the folder, double-click `oosst-station.exe`. To use the simulator, double-click `oosst-simulator.cmd`.
   - Windows can show "Windows protected your PC". Click **More info**, then click **Run anyway**.

To see the options, run `oosst-station.exe --help` in a terminal.

## Allow the camera and the microphone

Windows can block the camera and the microphone for desktop programs. Then OOSST shows "Windows blocks access to the camera".

1. Open Windows **Settings**, then **Privacy** (Windows 10) or **Privacy & security** (Windows 11), then **Camera**.
2. Allow desktop apps to use the camera.
3. Do steps 1 and 2 again for the **Microphone**.
4. Start OOSST again.

## The icon in the notification area

While OOSST runs, an icon in the notification area of the taskbar shows its state:

| Icon | State |
|---|---|
| Green ring | Ready: no session runs. |
| Red circle | A session runs. |
| Two amber bars | The session is paused. |
| Orange triangle | The camera is lost. |

Windows can hide a new icon: then click the arrow **^** in the notification area to see it. To keep it visible, drag it from there to the taskbar.

Click the icon to open OOSST in the browser. Right-click the icon for the menu: **Open UI** and **Quit**. **Quit** stops OOSST and saves the open session. Closing the console window also stops OOSST.

## Where OOSST keeps your data

| What | Where |
|---|---|
| Sessions, shots and traces (the library) | `%LOCALAPPDATA%\OOSST\oosst.db` |
| Backups of the library | `%LOCALAPPDATA%\OOSST\backups\` |
| Settings | `%APPDATA%\OOSST\` |

Settings → **Station** → **Data** shows the location of the library and its backups.

## Keep OOSST on a USB drive (portable use)

1. Extract the zip to a folder on the drive.
2. In the same folder, make an empty file with the name `portable` (no file extension).
3. Start OOSST. OOSST keeps the settings and the library in the folder `data\` beside `oosst-station.exe`.

## Uninstall

1. If you installed the msi: open Windows **Settings** → **Apps**, select **OOSST** and click **Uninstall**. If you use the zip: delete the folder of OOSST.
2. Your data stays. To delete it too, delete the folders of the data table above.

## Check

OOSST opens at `http://127.0.0.1:8080`, and the top bar shows **STATION CONNECTED**.

## Next

- [Set up the camera and the microphone](../setup/camera-and-microphone.md)
- [Quick start](../quick-start.md)
