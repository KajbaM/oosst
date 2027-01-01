# A training session

A session contains your shots, traces and notes from start to end. OOSST saves it while you shoot.

## Start a session

1. In the **Live** view, click **New session**. The dialog has the target, the mode, the shooter and the discipline of your last session.
2. Keep the **Input source** **Camera** for your gun, or select **Simulator** to try OOSST. If the dialog shows a missing item, click its button: **Select camera**, **Select microphone** or **Calibrate**.
3. Select the **Target**.
4. Select the **Mode**: **Free training**, or a match mode (see [Modes and presets](modes-and-presets.md)).
5. Change the **Session name** if necessary.
6. Optional: open **More details**. Select the **Shooter**, the **Equipment profile** and the **Discipline**, and write **Notes**, **Tags** and **Conditions**. Write each condition on its own line, for example `light: indoor`. OOSST labels each shot live or dry from its sound. See [Teach your shots](../setup/camera-and-microphone.md#steps-teach-your-shots).
7. Click **Create session**. Free training starts at once. A match mode waits for **Start**. If you do not want this session, click **Cancel session** before the start.

![The New session dialog](../images/sessions-new-session.png)

## During the session

| Control | What it does |
|---|---|
| **Undo shot** | Deletes the last valid shot. Each row in the shot table also has buttons to delete or restore the shot. Other buttons exclude the shot from the statistics or include it again. |
| **Sighters on** / **Sighters off** | Marks the next shots as sighters (S01, S02, …) in free training. A sighter does not count in the result. |
| **Preview on** / **Preview off** | Keeps the trace, but does not count shots. Use it for warm-up shots. |
| **Adjust last shot** | Moves the last shot to the real hole and corrects the zero for the next shots. |
| The pause button (**Pause session**, key P) | Stops the timers and refuses shots. Click **Resume** to continue. |
| **Next phase** | Ends the current phase of a match mode, for example the sighting phase. |
| **Capture camera shot** | Adds a shot at the present aim. Use it when OOSST cannot hear your shot. With the simulator, the button is **Simulate shot**. |
| The button with the red square (**End session**) | Ends the session and shows the summary. |

Free training starts with **Sighters on**. The target shows a triangle in the top right corner while the next shot is a sighter. When you are ready to count your shots, click **Sighters on**: the button then shows **Sighters off**. To start each session without sighters, turn off **Start free training with sighters** in Settings → **Station**.

OOSST keeps the computer and its screen awake during the session, and for 10 minutes after a pause or the end. Do not close the lid of a laptop: it then goes to sleep, and OOSST detects no shots. After the sleep, the session is paused. Select **Resume** to continue. The time of the phase does not run during the sleep. A connected tablet uses its own screen timeout.

## After the session

The summary shows the totals per kind of shot, the active time, the pauses, and the number of shots and sounds that do not count. To open it again, click **Summary**. When all shots are sighters, the summary tells you that the session has no value in **Progress**. **Keep session** closes the summary. **Discard session** deletes the session after a confirmation. To get it back, click **Undo discard** in the next 10 s. Every saved session is in [History](history-and-replay.md).

If the computer or the station stops during a session, the session is in History as **recovered** with all saved shots.
