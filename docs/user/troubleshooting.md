# Troubleshooting

| Symptom | Cause | Fix |
|---|---|---|
| The browser does not open when OOSST starts. | The desktop has no default browser, or OOSST started without a desktop. | Open a browser and go to `http://127.0.0.1:8080`. |
| OOSST is not at `http://127.0.0.1:8080`. | Another program uses port 8080. In that case, OOSST uses the first free port from 8081 to 8089. | Look at the line "OOSST station ready at …". On Windows, the console window of OOSST shows it. On Linux, start OOSST in a terminal. |
| After an update, the page **OOSST did not start** says that the old version still runs. | OOSST was not stopped before the update. | End the session. Right-click the icon of OOSST and select **Quit**. If you see no icon, restart the computer. Then start OOSST again. |
| The page says **OOSST does not start in this browser**. | The browser is too old, or the connection to OOSST stopped while the page loaded. | Load the page again. If the text comes back, update the browser or use another device. |
| The banner says that OOSST has another version now. | The page was open during an update of OOSST. | Click **Load the page again**. |
| The browser shows the page **OOSST did not start**. | The page shows the reason. | Do what the text tells you, then start OOSST again. If the text does not help, look for its message in this table, or [report the bug](faq.md#i-found-a-bug-what-do-i-do). |
| OOSST does not start, and the message says that another OOSST program uses the library. | An OOSST that does not answer still runs. | Stop it in the Task Manager (Windows) or the System Monitor (Linux), or restart the computer. Then start OOSST again. |
| The top bar shows **WAITING FOR STATION**. | The station is not running, or it stopped. | Start OOSST again. If it stops again, copy the messages and [report the bug](faq.md#i-found-a-bug-what-do-i-do). On Windows, the console window of OOSST shows the messages. On Linux, start OOSST in a terminal (`oosst-station`, or the AppImage file). |
| The camera is not in the **Camera device** list. | The camera is not connected, or another program uses it. | Connect the camera, close video call programs, and click **Rescan devices**. |
| On Windows, OOSST shows "Windows blocks access to the camera" or "Windows blocks access to the microphone". | The privacy settings of Windows block the camera or the microphone for desktop programs. | Allow desktop apps to use the camera and the microphone. See [Install OOSST on Windows](install/windows.md#allow-the-camera-and-the-microphone). |
| A tablet cannot open the LAN address of OOSST, or does not find OOSST by its `.local` name. | LAN access is off, the station did not restart after the change, or a firewall blocks OOSST. | Turn on **LAN access** and start OOSST again. On Windows, allow OOSST in Windows Defender Firewall: see [Allow LAN access](install/windows.md#allow-lan-access). On Linux, allow the TCP port of OOSST (8080) and, for mDNS, the UDP port 5353 in the firewall (`ufw` or `firewalld`). |
| The banner "Camera lost" or "Microphone lost" shows. | The USB cable is loose, or the device stopped. | Connect the device again. OOSST connects it again automatically. If this takes long, pause the session. |
| **Find target** finds no dark circle. | The image is too dark, too bright or not sharp, or the target is not in view. | Improve the light, turn the focus ring until the bar **Focus** has its highest value, aim at the target, and try again. |
| OOSST finds another dark object, not the target. | The object has a similar size, or the target has low contrast. | In Settings → **Detection** (advanced mode), set **Target radius** to **My limits**. Set **Minimum radius** and **Maximum radius** so that the black area of the target fits between the two dashed circles of the camera preview. The circles stay in the centre: compare only the size. |
| The trace jumps or breaks often. | Low light, a low frame rate, or reflections on the target. | Use more light without glare, keep **Noise filter** on **Automatic** in Settings → **Detection** (advanced mode), select a mode with a higher frame rate, and check the tracking quality in the footer. |
| OOSST tells that **The USB link is too slow for** the camera mode. | The mode sends more data than USB 2.0 can move. Modes without compression (YUYV, GREY) need the most. | Select the mode that the text names on the **Camera** page of **Settings**. Without a named mode, select a mode with MJPG or a lower frame rate. A change of the exposure does not help. |
| OOSST counts the first shot, but not the next one. | The aim stayed on the target after the shot. | Move the aim off the target for 1.5 seconds between two shots, for example lower the gun. To count a shot that OOSST rejected, click **Promote** in the list **Rejected shots**. |
| OOSST detects no shots. | The sound does not go above the threshold, or the gun was not aiming at the target. | Lower **Threshold (dBFS)** in Settings → **Sound**. A shot counts only while the trace is on the target. To count a shot that OOSST rejected, click **Promote** in the list **Rejected shots**. |
| OOSST detects shots that you did not fire. | Noise from neighbours or handling goes above the threshold. | Raise the threshold, or use a contact microphone. In the advanced mode, keep the gates **Gun aims at the target** and **Not much quieter than my shots** on. |
| OOSST labels your dry shots as live, or your live shots as dry. | OOSST did not learn your shots yet, or the fingerprint is old. | Teach the dry shot and the live shot again in Settings → **Sound** → **Teach your shots**. Before you teach, set **Shots before teaching count as**. |
| All shots are off in one direction. | The zero is not correct. | Do the **MPI zero** step of the [calibration](setup/calibration.md), or use **Adjust last shot**. |
| The shots are too far from the centre or too near it. | The scale is not correct, for example after a change of distance or lens. | Do the **Scale lock** step again. |
| The banner "OOSST could not read a settings file" shows. | A settings file is damaged, for example after a power cut. | Check the camera, the microphone and the settings, and set them again. The next save keeps the damaged file with `damaged` in its name. The sessions are not affected. Start OOSST again, and the banner goes away. |
| OOSST does not start, and the message says that the library is damaged. | The disk or a power cut damaged the file with your sessions. | Click **Use the backup from …** on the page **OOSST did not start**. OOSST puts the newest good backup in place, keeps the damaged file and starts again. The sessions after this backup are only in the damaged file. Without this page, run the command `restore-library` in a terminal: see [Run a command of OOSST](#run-a-command-of-oosst). For the Raspberry Pi, see [If the library is damaged](install/raspberry-pi.md#if-the-library-is-damaged). |
| OOSST pauses the session, and the banner says that the disk is almost full. | Less than 64 MB is free on the disk with your sessions. | Click **End** to save the session. Then delete old backups in Settings → **Station** → **Data**, or old sessions in **History**, or other files on the disk. OOSST records again when 96 MB are free. |
| The banner says that the clock of the station is behind or ahead. | The computer with OOSST or your device has a wrong time. A Raspberry Pi has no clock of its own: without internet, it continues with the time of its last stop. | Correct the clock that is wrong. For the Raspberry Pi, see [If the clock is wrong](install/raspberry-pi.md#if-the-clock-is-wrong). |
| A session in **History** has the status `unreadable`. | The stored data of this session is damaged, for example after a disk error. The other sessions are not affected. | Restore a backup from before the damage in Settings → **Station** → **Data**. Before the restore, OOSST makes a backup of the current library. |
| The score of a shot looks wrong. | The session has the wrong target. | Check the target in the session header. Create a new session with the correct target. |

## Run a command of OOSST

Some steps use a command, for example `restore-library`, or an option, for example `--hub`. Stop OOSST first. Then open a terminal and type the program and the command:

| Installation | Example |
|---|---|
| Linux, `.deb` package | `oosst-station restore-library` |
| Linux, AppImage | `./oosst-<version>-x86_64.AppImage restore-library`, in the folder of the AppImage |
| Windows, msi | `"%LOCALAPPDATA%\Programs\OOSST\oosst-station.exe" restore-library`, in the Command Prompt |
| Windows, zip | `oosst-station.exe restore-library`, in the Command Prompt, in the folder of the program |

When OOSST does not start from the menu and no page shows the reason, start it in a terminal without a command. The terminal then shows the message.
