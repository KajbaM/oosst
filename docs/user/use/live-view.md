# The Live view

The Live view shows the target with your aiming trace, the last shot and its values, and the shots of the session.

![The Live view](../images/quick-start-live.png)

## Before a session

- The top bar shows if the station is ready: **READY**, **CHECK** or **NOT READY**. Click it to see the readiness list: camera, microphone, calibration and disk space. Press Escape or click outside the list to close it.
- When an item is not ready, the Live view shows one red line with the next step. Click **Open settings** to go to the settings that fix it. "+1 more" tells that more items are not ready. The readiness list shows all of them.
- During a session, the top bar shows the input source: **SIMULATOR** or **CAMERA INPUT**. A screen of 900 px width or less does not show it.

## The target

- The **trace** shows where the gun aimed. **Trace colours** selects the colours: by time before the shot (default), by speed, by score zone or by distance from the group centre.
- After the shot, OOSST records the follow-through. **Auto replay** plays the trace of the shot again after a short pause. Press Space to replay the last shot yourself.
- **Shots** selects which shot markers show: none, the last shot, the series or all shots.
- Between two shots, move the aim off the target for 1.5 seconds, for example lower the gun. The text next to the trace colours tells you when OOSST is ready for the next shot. OOSST rejects a sound before that, because the noise of the gun after a shot is not a shot. In a rapid-fire series, for example 5 shots in 8 seconds, you can keep the gun on the target.
- **AAP** shows the average aiming point of the control time. **MPI** shows the centre of your group. **Group** shows the group overlays.
- Zoom with the buttons, the mouse wheel or the keys 1 to 9 and 0 (to a ring). Double-click to reset.
- The dashed circle in the 10 is the **inner ten**. The numbers show the value of each ring; the 10 shows when the zoom gives it space. **Display options** has a switch for the rings, the inner ten ring and the ring numbers.
- A **triangle** in the top right corner shows that the next shot is a sighter. It is black on the paper and white on the black.
- **Display options** set the line width, the trace length, the shot marker size, the trace heading and more. These settings are for this browser only.
- In the simple mode, the toolbars and **Display options** show only the basic settings: **Trace colours**, **Shots**, **Auto replay**, the trace length, the shot marker, the scores, the rings and the zoom. To see all display settings, turn on **Advanced mode** at the top of **Display options**. A hidden setting still applies. When hidden settings are not at their default value, **Display options** shows **Advanced settings changed:** and their number. See [Settings](settings.md#simple-and-advanced-mode).

## The last shot

The right column shows the last shot:

- the score,
- the direction (clock position),
- the values **T** (aiming time), **10.0** (percent of the control time in the 10.0 zone), **S1** (speed) and **DA**.

The control-time cards show more values. The graphs show the distance from the centre and the speed before and after the shot. The [metrics reference](metrics-reference.md) tells what each value means.

## Go to a different view and back

The Back button of the browser returns to the view before. The back gesture of a tablet does the same. The session continues while a different view shows.

## The shot table

The tabs below the graphs show the **Shots**, the **Statistics** and the **Session graphs**. The composite of the group is in the [Coach view](coach-view.md).

Each row is one shot. The column button in the header selects the columns. **Show deleted** shows deleted shots. The play button replays a shot. The mark **Outside** shows a shot outside its time window. Put the mouse pointer on the mark to see if the shot counts as 0.

## Phone

On a phone, the session bar shows the main controls only, so the target fits on the screen. Tap **More controls** (the button with three dots) to see the others, for example **Undo shot** and the switch **Decimal | Integer**.

## Keys

Press ? to see all keys. You can change each key for this browser.

## Decimal or integer scores

The switch **Decimal | Integer** in the session bar selects how OOSST shows scores. Press **D** to change it with the keyboard.

- **Decimal** shows the tenths, for example 10.6.
- **Integer** counts whole points only, for example 10. The totals, the averages, the best series and the personal bests also use whole points.

The switch is also in the Coach view, in History and in Settings → **Scoring and display**. All of them change the same setting, and each browser has its own. OOSST always stores both scores, so you can change the switch at any time, also for old sessions.

## Distance mode

The screen button (or F2) shows a large score, the series total and the time. You can read them from the shooting position.
