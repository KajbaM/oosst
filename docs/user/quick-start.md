# Quick start: your first scored shot

In 4 steps, you see scored shots with their aiming traces. A simulated shooter fires them, so you need no camera. Then OOSST leads you through the setup of your own camera.

## Before you start

- OOSST is installed. See [Install OOSST on Linux](install/linux.md), [on Windows](install/windows.md) or [on a Raspberry Pi](install/raspberry-pi.md).
- You have a web browser (Chromium, Chrome, Firefox or Edge).

## Steps: the demo

1. Start OOSST from the application menu (Linux) or the start menu (Windows). Your browser opens OOSST. If the browser does not open, type the address `http://127.0.0.1:8080` yourself.
2. In **See how it works**, click **Try a demo**. The session starts at once.

   ![The start guide on the Live view](images/quick-start-guide.png)

3. Watch the target. The simulated shooter lowers the gun onto the target, aims, and fires. The line shows the movement before the shot, and the shot appears with its score. To replay a shot, click the play button (▶) of its row in the shot table.
4. When you have some shots, click **End session** (the red button). The summary shows your totals.

![The Live view with a simulated session](images/quick-start-live.png)

If you do not see the start guide, click **New session**, select **Simulator**, and click **Create session**.

## Steps: your own camera

1. Connect the camera and the microphone.
2. In **Set up my camera** on the Live view, click the button for the next step. After the demo, click **Set up my camera** in the notice of the demo. A green mark shows each step that is done:
   - **Camera:** select the camera. See [Set up the camera and the microphone](setup/camera-and-microphone.md).
   - **Microphone:** select the microphone.
   - **Calibration:** start the calibration wizard. See [Calibrate the camera to the target](setup/calibration.md).
3. At the end of the wizard, click **Open the Live view**.
4. Click **New session**. The input source is **Camera**. Click **Create session** and shoot.

## Check

- The shot table at the right has one row for each shot.
- **History** in the top bar lists your sessions.
- The top bar shows **READY** when no session runs. For **CHECK** or **NOT READY**, click it. The list shows what is missing and has a button that opens the correct settings.

## Next

- [A training session](use/sessions.md)
- Learn the [Live view](use/live-view.md).
