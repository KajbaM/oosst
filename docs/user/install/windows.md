# Install OOSST on Windows (experimental)

The Windows build of OOSST is experimental. It works with a USB camera and a microphone, or with a simulated camera and microphone. We test it less than the Linux build. Tell us about problems. See the [FAQ](../faq.md).

> OOSST 0.8.5 is the first release with the msi and with cameras and microphones on Windows. We tested it in Windows 10 and Windows 11 virtual machines with one USB camera. We did not test OOSST on real Windows hardware yet. OOSST 0.8.0 had only the zip, and the zip worked only with the simulator.

## Before you start

- A 64-bit computer with Windows 10 (version 22H2) or Windows 11.
- A web browser.
- For training: a USB camera (UVC) and a microphone. See [Camera](../hardware/camera.md) and [Microphone](../hardware/microphone.md).

## Steps: install with the msi

1. Download `oosst-<version>-windows-x86_64.msi` from the releases page of the project.
2. Double-click the msi.
   - Windows can show "Windows protected your PC", because the files have no signature. Click **More info**, then click **Run anyway**.
3. The installer needs no administrator rights. It installs OOSST for your Windows user in `%LOCALAPPDATA%\Programs\OOSST`. It adds three entries to the start menu: **OOSST**, **OOSST simulator** and **OOSST range hub**.
4. In the start menu, click **OOSST**. A console window opens, and the browser opens OOSST. If the browser does not open, open `http://127.0.0.1:8080` in your browser.

**OOSST simulator** starts OOSST with a simulated camera and microphone. Use it to try the user interface without a camera.

**OOSST range hub** shows all lanes of a range on one screen. See [Run a range with the hub](../use/range-hub.md).

## Steps: use the zip (portable)

1. Download `oosst-<version>-windows-x86_64.zip` from the releases page of the project.
2. Extract the zip to a folder, for example `Documents\OOSST`.
3. In the folder, double-click `oosst-station.exe`. To use the simulator, double-click `oosst-simulator.cmd`. To use the range hub, double-click `oosst-hub.cmd`.
   - Windows can show "Windows protected your PC". Click **More info**, then click **Run anyway**.

To see the options, run `oosst-station.exe --help` in a terminal.

## Allow the camera and the microphone

Windows can block the camera and the microphone for desktop programs. Then OOSST shows "Windows blocks access to the camera" or "Windows blocks access to the microphone".

1. Open Windows **Settings**, then **Privacy** (Windows 10) or **Privacy & security** (Windows 11), then **Camera**.
2. Allow desktop apps to use the camera.
3. Do steps 1 and 2 again for the **Microphone**.
4. Start OOSST again.

## Allow LAN access

A tablet or a phone can open OOSST when you turn on **LAN access** (see [Coach view on a tablet](../use/coach-view.md)). Windows Defender Firewall must allow `oosst-station.exe` on private networks. If the firewall does not allow it, the tablet cannot connect, and the tablet does not find OOSST by its `.local` name (mDNS).

When OOSST starts with LAN access on for the first time, Windows can show a firewall prompt. The text of the prompt depends on the Windows version:

- Windows 10: "Windows Defender Firewall has blocked some features of this app". If you are an administrator, select **Private networks** only, and click **Allow access**.
- Windows 11: "Do you want to allow public and private networks to access this app?". **Allow** also allows OOSST on public networks, for example the Wi-Fi of a café. To allow private networks only, click **Cancel** and do the steps below.
- If you are not an administrator, Windows asks for an administrator password. Ask the administrator of the computer.
- If you clicked **Cancel**, Windows made a rule that blocks OOSST. Do the steps below.

To allow OOSST later:

1. In OOSST, open **Settings**, then the group **Station**. The **Network** section shows the note **Windows Defender Firewall** with the path of `oosst-station.exe` and two commands.
2. Click **Start**, type `cmd`, right-click **Command Prompt** and click **Run as administrator**.
3. Copy the two commands from the note into the Command Prompt, one at a time, and press Enter after each.
   - The first command deletes the old rules of OOSST. If there are none, it shows "No rules match the specified criteria". This is correct.
   - The second command adds a rule that allows OOSST on private networks. It shows "Ok.".
4. Make sure that Windows uses the network as a private network. Open Windows **Settings**, then **Network & internet**, then **Wi-Fi** or **Ethernet**, then your network. Set **Network profile type** to **Private network**. Windows can ask for an administrator password.

Use the path from the note. Do not type `%LOCALAPPDATA%` in the Command Prompt of an administrator. If the administrator is another user, that folder is not your folder.

The msi installs OOSST for your user only, without administrator rights. Thus the msi cannot add the firewall rule.

## The icon in the notification area

While OOSST runs, an icon in the notification area of the taskbar shows its state:

| Icon | State |
|---|---|
| Green ring | Ready: no session runs. |
| Red circle | A session runs. |
| Two amber bars | The session is paused. |
| Orange triangle | The camera is lost. |

Windows can hide a new icon. Then click the arrow **^** in the notification area to see it. To keep it visible, drag it from there to the taskbar.

Click the icon to open OOSST in the browser. Right-click the icon for the menu: **Open UI** and **Quit**. **Quit** stops OOSST and saves the open session. When you close the console window, log out or shut down Windows, OOSST also saves the open session and stops.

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

## Update

Your sessions and settings stay. At the first start, a new version can change the library. OOSST then makes a copy of the library first. The older version cannot open the changed library.

1. End the session. Then stop OOSST: right-click its icon and click **Quit**.
2. Make sure that the disk has free space for one more copy of the library.
3. Install the new version:
   - msi: download the new msi and double-click it. It replaces the old version. If OOSST still runs, Windows shows a window with the name `oosst-station`. Keep **Automatically close applications** and click **OK**: OOSST closes its library first.
   - zip: extract the new zip to a new folder. If you use OOSST on a USB drive, first move the file `portable` and the folder `data` from the old folder to the new folder. Then delete the old folder.
4. Start OOSST. With a large library, the first start takes longer.

Settings → **Station** → **Data** shows this copy with the kind **BEFORE UPDATE**. The version is in Diagnostics → **About**.

If a tablet cannot connect after the update, do the steps of [Allow LAN access](#allow-lan-access) again.

## Uninstall

1. If you installed the msi: open Windows **Settings** → **Apps**, select **OOSST** and click **Uninstall**. If you use the zip: delete the folder of OOSST.
2. Your data stays. To delete it too, delete the folders of the data table above.

## Check

OOSST opens at `http://127.0.0.1:8080`, and the top bar shows the green connection symbol (on a wide screen with the text **STATION CONNECTED**). Settings → **Camera** names the camera back end **MEDIA FOUNDATION**.

## Next

- [Set up the camera and the microphone](../setup/camera-and-microphone.md)
- [Quick start](../quick-start.md)
