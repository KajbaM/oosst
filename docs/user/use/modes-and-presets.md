# Modes and presets

A mode (preset) gives a session its rules: phases such as preparation, sighting and match, the time limits, the series size and the signals.

## Built-in modes

OOSST has the ISSF qualification and final modes for 10 m air pistol and air rifle. It also has the 25 m pistol stages and rapid fire, 50 m pistol and the 25 m standard pistol. There are three drills:

- **Drill: shot within 10 s after beep**
- **Drill: 8 s hold without shooting**. It gives no shots. The results are in **Non-shot episodes** in [History](history-and-replay.md#look-at-a-hold-without-a-shot).
- **Drill: duel cycles 7 s / 3 s**

**Free training** has no limits. **Quick zero (5 shots) then free training** starts with 5 calibration shots. Aim at the centre. Then the Live view shows where the centre of the group is. Click **Move the zero** to correct the zero, or **Keep the zero**.

Free training and quick zero start immediately. Each other mode waits until you click **Start**.

## Make your own mode

1. Open **Settings**, then the group **Library**. The **Presets** section is in this group.
2. Click **Copy** on a built-in mode, type a name and click **Save copy**.
3. Click **Edit** on your copy. The editor has three tabs: **Form**, **JSON** and **Timeline**. The timeline shows the phases and the signal times.
4. Change the phases, times and signals. OOSST checks each change and shows a problem at its field.
5. Click **Save**. The **New session** dialog shows your mode.

You can **Export** a mode as a file. On another station, click **Import preset file** to add it.

To delete your own mode, click **Delete**, then **Delete preset**. You cannot delete or change a built-in mode. Stored sessions keep their mode.

## Signals

A match mode gives beeps, voice commands and light signals. **Signals** in the Live view selects **Play**, **Visual only** or **Mute** for this browser. At first, the computer of the station uses **Play**, and a paired tablet uses **Visual only**.

If the Live view shows **Turn on sound**, click it. The browser plays no sound before that.

## Change of the target face

Some 25 m modes use two target faces. At the change, the session stops and the dialog **Target change** opens.

1. Replace the target face with the one that the dialog names.
2. Click **Re-lock scale**, or **Lock scale** when the camera never had a scale for this target. Aim at the new target and hold the gun still for at least 1 second.
3. Click **Accept**.
4. Click **Confirm**. The session continues.

**Skip** continues without a new scale. If the camera has no scale for the new target, OOSST cannot score the shots on it.
