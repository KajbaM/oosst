# Quick start: your first scored shot

In 10 steps, you start OOSST, open a training session with the simulator, and see scored shots with their aiming traces. You do not need a camera for this.

## Before you start

- OOSST is installed. See [Install OOSST on Linux](install/linux.md) or [Install OOSST on Windows](install/windows.md).
- You have a web browser (Chromium, Chrome, Firefox or Edge).

## Steps

1. Start OOSST from the application menu (Linux) or the start menu (Windows). The station starts, and your browser opens OOSST at `http://127.0.0.1:8080`.
2. Make sure that the top bar shows the green connection symbol. On a wide screen, the text **STATION CONNECTED** is beside it. If the browser does not open, type the address yourself.
3. Click **Live** in the top bar. The top bar shows the readiness: **READY**, **CHECK** or **NOT READY**. Click it to see the **Readiness** list: camera, microphone, calibration and disk space. A green mark means ready. For an amber or red item, read its line and click **Open settings** to fix it. For the simulator, you can ignore the calibration.

   ![The Readiness list before a session](images/quick-start-02-readiness.png)

4. Click **New session**. The New session dialog opens.

   ![The New session dialog](images/quick-start-03-new-session.png)

5. Select the input source **Simulator**. The dialog starts with **Camera**, which needs a camera and a calibration.
6. Select the target **10 m Air Pistol**. Keep the mode **Free training**.
7. In **Session name**, type a name, for example "First try".
8. Click **Create session**. The session starts, and the session time runs.
9. Watch the target. The simulated shooter lowers the gun onto the target, aims, and fires. The trace shows the movement before the shot, and the shot appears with its score.
10. When you have some shots, click **End session**. The summary shows your totals.

![The Live view with a simulated session](images/quick-start-live.png)

## Check

- The shot table at the right has one row for each shot.
- **History** in the top bar lists your session.

## Next

- Set up the [camera and the microphone](setup/camera-and-microphone.md) to train with your own gun.
- Learn the [Live view](use/live-view.md).
