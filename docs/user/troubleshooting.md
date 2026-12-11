# Troubleshooting

| Symptom | Cause | Fix |
|---|---|---|
| The browser does not open when OOSST starts. | The desktop has no default browser, or OOSST started without a desktop. | Open a browser and go to `http://127.0.0.1:8080`. |
| OOSST is not at `http://127.0.0.1:8080`. | Another program uses port 8080. Then OOSST uses the first free port from 8081 to 8089. | Start OOSST in a terminal. The line "OOSST station ready at …" shows the address. |
| The top bar shows **WAITING FOR STATION**. | The station is not running, or it stopped. | Start OOSST again. If it stops again, start it in a terminal (`oosst-station`, or the AppImage file), copy the messages, and [report the bug](faq.md#i-found-a-bug-what-do-i-do). |
| The camera is not in the **Camera device** list. | The camera is not connected, or another program uses it. | Connect the camera, close video call programs, and click **Rescan devices**. |
| On Windows, OOSST shows "Windows blocks access to the camera". | The privacy settings of Windows block the camera for desktop programs. | Allow desktop apps to use the camera and the microphone. See [Install OOSST on Windows](install/windows.md#allow-the-camera-and-the-microphone). |
| The banner "Camera lost" or "Microphone lost" shows. | The USB cable is loose, or the device stopped. | Connect the device again. OOSST connects it again automatically. If this takes long, pause the session. |
| **Find target** finds no dark circle. | The image is too dark, too bright or not sharp, or the target is not in view. | Improve the light, turn the focus ring, aim at the target, and try again. |
| The trace jumps or breaks often. | Low light, a low frame rate, or reflections on the target. | Use more light without glare, select a mode with a higher frame rate, and check the tracking quality in the footer. |
| No shots are detected. | The sound does not go above the threshold, or the gun was not aiming at the target. | Lower **Threshold (dBFS)** in the microphone section. A shot counts only while the trace is on the target. |
| Shots are detected without a shot. | Noise from neighbours or handling goes above the threshold. | Raise the threshold, use a contact microphone, or select the correct **Fire mode**. |
| All shots are off in one direction. | The zero is not correct. | Do the **MPI zero** step of the [calibration](setup/calibration.md), or use **Adjust last shot**. |
| The shots are too far from the centre or too near it. | The scale is not correct, for example after a change of distance or lens. | Do the **Scale lock** step again. |
| The score of a shot looks wrong. | The wrong target is selected for the session. | Check the target in the session header. Create a new session with the correct target. |
