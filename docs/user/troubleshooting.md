# Troubleshooting

| Symptom | Cause | Fix |
|---|---|---|
| The browser does not open when OOSST starts. | The desktop has no default browser, or OOSST started without a desktop. | Open a browser and go to `http://127.0.0.1:8080`. |
| OOSST is not at `http://127.0.0.1:8080`. | Another program uses port 8080. In that case, OOSST uses the first free port from 8081 to 8089. | Look at the line "OOSST station ready at …". On Windows, the console window of OOSST shows it. On Linux, start OOSST in a terminal. |
| The top bar shows **WAITING FOR STATION**. | The station is not running, or it stopped. | Start OOSST again. If it stops again, copy the messages and [report the bug](faq.md#i-found-a-bug-what-do-i-do). On Windows, the console window of OOSST shows the messages. On Linux, start OOSST in a terminal (`oosst-station`, or the AppImage file). |
| The camera is not in the **Camera device** list. | The camera is not connected, or another program uses it. | Connect the camera, close video call programs, and click **Rescan devices**. |
| On Windows, OOSST shows "Windows blocks access to the camera" or "Windows blocks access to the microphone". | The privacy settings of Windows block the camera or the microphone for desktop programs. | Allow desktop apps to use the camera and the microphone. See [Install OOSST on Windows](install/windows.md#allow-the-camera-and-the-microphone). |
| A tablet cannot open the LAN address of OOSST, or does not find OOSST by its `.local` name. | LAN access is off, the station did not restart after the change, or a firewall blocks OOSST. | Turn on **LAN access** and start OOSST again. On Windows, allow OOSST in Windows Defender Firewall: see [Allow LAN access](install/windows.md#allow-lan-access). On Linux, allow the TCP port of OOSST (8080) and, for mDNS, the UDP port 5353 in the firewall (`ufw` or `firewalld`). |
| The banner "Camera lost" or "Microphone lost" shows. | The USB cable is loose, or the device stopped. | Connect the device again. OOSST connects it again automatically. If this takes long, pause the session. |
| **Find target** finds no dark circle. | The image is too dark, too bright or not sharp, or the target is not in view. | Improve the light, turn the focus ring, aim at the target, and try again. |
| The trace jumps or breaks often. | Low light, a low frame rate, or reflections on the target. | Use more light without glare, select a mode with a higher frame rate, and check the tracking quality in the footer. |
| OOSST detects no shots. | The sound does not go above the threshold, or the gun was not aiming at the target. | Lower **Threshold (dBFS)** in Settings → **Sound**. A shot counts only while the trace is on the target. |
| OOSST detects shots that you did not fire. | Noise from neighbours or handling goes above the threshold. | Raise the threshold, or use a contact microphone. In the advanced mode, keep the gates **Gun aims at the target** and **Not much quieter than my shots** on. |
| OOSST labels your dry shots as live, or your live shots as dry. | OOSST did not learn your shots yet, or the fingerprint is old. | Teach the dry shot and the live shot again in Settings → **Sound** → **Teach your shots**. Before you teach, set **Shots before teaching count as**. |
| All shots are off in one direction. | The zero is not correct. | Do the **MPI zero** step of the [calibration](setup/calibration.md), or use **Adjust last shot**. |
| The shots are too far from the centre or too near it. | The scale is not correct, for example after a change of distance or lens. | Do the **Scale lock** step again. |
| The score of a shot looks wrong. | The session has the wrong target. | Check the target in the session header. Create a new session with the correct target. |
