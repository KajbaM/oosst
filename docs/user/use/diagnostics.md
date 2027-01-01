# The Diagnostics view

The Diagnostics view shows the health of the station: the camera, the microphone, the connections and the library. Use it when OOSST does not work as you expect, and when you report a problem.

Click **Diagnostics** in the top bar. The values come from the station and refresh every second.

## The sections

In the [simple mode](settings.md#simple-and-advanced-mode), the sections **Session**, **Live stream**, **Log** and **Browser** show only when they have a problem. To see all sections, turn on **Advanced mode** at the top right.

Each section has a mark at the right. Put the mouse pointer on the mark to see the reason.

| Mark | Meaning |
|---|---|
| **OK** | The part works. |
| **IDLE** | The part is not in use, for example when you did not select a camera or the microphone does not capture. |
| **WARN** | The part works, but something was lost or is missing, for example lost camera images. |
| **ERROR** | The part does not work. |

| Section | What it shows |
|---|---|
| **Station** | The **Build**, the **Platform** and the **Uptime**. The versions are only in **About**. On Linux, a warning shows only when your user cannot open the camera or the microphone. The warning gives the command that fixes it. |
| **Session** | The **Status** and the **Input** of the session, the number of **Shots**, and the state of the recording. |
| **Live stream** | The number of connected browsers and tablets (**Clients**), the sent messages, and the messages that a slow connection lost (**Lag events**, **Gaps sent**). Each connected browser or tablet has a row with its delay (latency p50 / p95 in ms) and its frame rate. |
| **Camera** | The selected **Device**, the frame rates (**FPS cap / vis / prev**: camera, tracking and preview), the **Decode helper threads** (more than 0 when one processor is too slow for the frames of the camera), and the lost frames (**Pipeline drops**, **Driver gaps**, **Decode errors**). **Last damaged frame** tells why OOSST refused the last frame with a decode error. |
| **Audio** | The microphone state, the **Sample rate**, the **Dropped samples**, the **Sound losses of the sound card**, the **Restarts of the sound clock**, the sound **Candidates** and the **Last decision** about a sound. When the losses or the restarts increase during a session, the computer is too busy, and OOSST can miss a shot. Close other programs. One restart after the sleep of the computer is normal. |
| **History** | The folder (**Path**) and the **Size** of the library, and the writes to it (**Queued writes**, **Commits**, **Last commit**). |
| **Settings** | Whether the settings files loaded. |
| **Log** | The **File** with the messages of OOSST, its **Size**, and the **Lost lines**. |
| **Browser** | The values of this browser: the version of the OOSST code in the browser, the screen size and the language. |
| **About** | The **OOSST version**, the **Core** and **Library schema** versions, the **Licence**, the **Source code**, and the **Licences of the third-party components**. Only this section shows the versions. |

When the station started with a simulated camera and microphone, the advanced mode also shows the **Simulator controls**. With them, a developer tests how OOSST reacts to a fault, for example a lost camera.

## Copy the diagnostics or download the bundle

- **Copy diagnostics** copies the values of the view to the clipboard. Paste them into a message or an issue.
- **Download diagnostics bundle** saves the file `oosst-diagnostics.json`. It has the diagnostics, the versions, your settings and the last messages of OOSST (the log), but no shots and no traces. The log can have folder names, device names and network addresses. Only the owner of the station sees this button. Read the file before you give it to another person.

## Record the camera images

Use this when OOSST does not find the target or loses it. The images show a developer what your camera sees.

1. Start a session with the camera.
2. Open **Diagnostics** and go to **Camera images**.
3. Click **Record camera images**. Aim at the target as usual for 10 seconds.
4. Click **Download the images**.
5. Give the file `oosst-camera-images.tar` to the developer. The file is often too large for an attachment. Then use a file sharing service, and give the link only to the developer.
6. Click **Delete the images**.

The file shows the room in front of the camera. It has no sound. It also has the content of the diagnostics bundle. OOSST does not send the file. OOSST deletes it from the station at the next start. Only the owner of the station sees this section.

A recording has 256 MB at most. With a very large image, it ends before 10 seconds.

## The log file

OOSST writes its messages to files in the folder `logs`, beside the library. When OOSST does not start, the browser shows a page with the reason and the path of this file. When you see no page, open the file `oosst.log` with a text editor. The last lines show the reason.

| System | Folder |
|---|---|
| Windows | `%LOCALAPPDATA%\OOSST\logs` |
| Linux | `~/.local/share/oosst/logs` |
| Raspberry Pi without a screen | `/var/lib/oosst/.local/share/oosst/logs` |

If you moved the library in the settings, the folder `logs` is in the new folder. OOSST keeps five files of 5 MB at most and deletes the oldest one.

## When to use the Diagnostics view

| You see | Look at |
|---|---|
| OOSST does not find the target, or it finds a wrong object. | **Camera images**: record the images for a problem report. |
| The trace jumps or the frame rate is low. | **Camera**: **Pipeline drops**, **Driver gaps** and the frame rates. Select a camera mode with a lower frame rate or resolution. |
| OOSST detects no shots. | **Audio**: the microphone must capture, and **Last decision** tells why OOSST rejected the last sound. |
| A tablet shows the trace late or with breaks. | **Live stream**: the row of the tablet, **Lag events** and **Gaps sent**. |
| The camera or the microphone is not available on Linux. | **Station**: the warning with the command for the user groups. The warning shows only when your user is not in the group `video` or `audio` and the device gives your user no access. On most desktop Linux systems, the user at the computer has access to the devices without the groups. Then no warning shows. |
| The camera or the microphone is not available on Windows. | Settings → **Camera** and Settings → **Sound** show "Windows blocks access to the camera" or "Windows blocks access to the microphone". See [Allow the camera and the microphone](../install/windows.md#allow-the-camera-and-the-microphone). Windows has no group warning. |
| OOSST does not save the sessions. | **History**: **Queued writes** and **Last commit**. |

See also [Troubleshooting](../troubleshooting.md). To report a problem, see [I found a bug. What do I do?](../faq.md#i-found-a-bug-what-do-i-do).
