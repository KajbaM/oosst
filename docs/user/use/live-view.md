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
- Between two shots, move the aim off the target for 1.5 seconds, for example lower the gun. The text next to the trace colours shows **READY FOR THE NEXT SHOT** when you can aim again. OOSST rejects a sound before that, because the noise of the gun after a shot is not a shot. In a rapid-fire series, for example 5 shots in 8 seconds, you can keep the gun on the target.
- **MPI** shows the centre of your group. **Group** shows the group overlays. **AAP** shows the average aiming point of the control time; this button shows only in the advanced mode.
- To zoom, use the buttons, the mouse wheel, two fingers, or the keys 1 to 9 and 0 (to a ring). Double-click a ring to zoom to it. Hold Shift and drag to zoom to a rectangle. Drag to move the target.
- To see the full target again, click **Fit target** or press F. On a touch screen, tap two times.
- The dashed circle in the 10 is the **inner ten**. The numbers show the value of each ring; the 10 shows when the zoom gives it space. **Display options** has a switch for the rings, the inner ten ring and the ring numbers.
- A **triangle** in the top right corner shows that the next shot is a sighter. It is black on the paper and white on the black.
- **Display options** set the line width, the trace length, the shot marker size, the trace heading and more. These settings are for this browser only.
- In the simple mode, the toolbars and **Display options** show only the basic settings: **Trace colours**, **Shots**, **Auto replay**, the trace length, the shot marker, the scores, the rings and the zoom. **MPI** and **Group** also stay. To see all display settings, turn on **Advanced mode** at the top of **Display options**. A hidden setting still applies. When hidden settings are not at their default value, **Display options** shows **Advanced settings changed:** and their number. See [Settings](settings.md#simple-and-advanced-mode).

## The last shot

The right column shows the last shot:

- the score,
- the direction (clock position),
- the values **T** (aiming time), **10.0** (percent of the control time in the 10.0 zone), **S1** (speed) and **DA**.

Below it, the series strip shows the shots and the total of the series. The control-time cards show more values. **Control time** selects the length of the last part of the aiming that these values use. The graphs show the distance from the centre and the speed before and after the shot. The [metrics reference](metrics-reference.md) tells what each value means.

## Go to a different view and back

The Back button of the browser returns to the view before. The back gesture of a tablet does the same. The session continues while a different view shows.

## The shot table

The tabs below the graphs show the **Shots**, the **Statistics** and the **Session graphs**. The composite of the group is in the [Coach view](coach-view.md).

Each row is one shot. The column button in the header selects the columns. **Show deleted** shows deleted shots. The mark **Outside** shows a shot outside its time window. Put the mouse pointer on the mark to see if the shot counts as 0.

The buttons of a row:

- The play button opens the shot in [History](history-and-replay.md) and replays it there.
- The exclude button takes the shot out of the statistics. Click it again to include the shot.
- The delete button deletes the shot. With **Show deleted**, you can restore it.

## Rejected shots

When OOSST hears a sound and does not count it as a shot, **Rejected shots** shows the newest of these sounds with the reason. Click **Older** to see the others. If the sound was a real shot, click **Promote**. OOSST then adds the shot to the session. To get fewer wrong decisions, see [Troubleshooting](../troubleshooting.md).

## Correct the zero

If all shots are off in the same direction, move the zero:

1. Press K, or click the button **Nudge the zero (K)**. The **Calibration nudge pad** opens.
2. Select the **Step**, and in **Scope** select which shots move: **From now**, **Current series** or **Whole session**.
3. Click the arrows. You can also hold Shift and press an arrow key.

To move only by the position of one hole, use **Adjust last shot**. OOSST can also [correct the zero from the holes](../setup/calibration.md#automatic-correction-in-live-fire).

## The status bar

The bar at the bottom of each view shows the state of the station. Put the mouse pointer on an item to see its full meaning. An item changes its colour when its value is not good.

| Item | Meaning |
|---|---|
| **STREAMING** | The browser gets data from the station. **RECONNECTING** or **DISCONNECTED** shows when it does not. |
| **LATENCY** | The delay from the camera image to this screen. |
| **cam**, **proc** | The camera images and the tracked images in each second. |
| **drop** | The images that were lost in the last 60 seconds. |
| **track** | The part of the images in which OOSST found the target. |
| **lat** | The delay in the station. |
| **cal** | The calibration for this camera and target, and its age. |
| **cpu** | The load of the computer, in percent of one processor core. |
| **mic** | The level of the microphone. |
| **rec** | The storage of the session. |
| **devices** | The simulated devices, when the station uses them. |
| **clients** | The connected browsers and tablets. |

Settings → **Station** has the limits for the warnings. See the [Diagnostics view](diagnostics.md) for more values.

## Phone

On a phone, the session bar shows the main controls only, so the target fits on the screen. Tap **More controls** (the button with three dots) to see the others, for example **Undo shot** and the switch **Decimal | Integer**.

## Keys

Press ? to see all keys, and the mouse and touch actions. Click **Change** to use a different key in this browser. A presenter or a foot pedal that sends these keys also works.

## Decimal or integer scores

The switch **Decimal | Integer** in the session bar selects how OOSST shows scores. Press **D** to change it with the keyboard.

- **Decimal** shows the tenths, for example 10.6.
- **Integer** counts whole points only, for example 10. The totals, the averages, the best series and the personal bests also use whole points.

The switch is also in the Coach view, in History and in Settings → **Scoring and display**. All of them change the same setting, and each browser has its own. OOSST always stores both scores, so you can change the switch at any time, also for old sessions.

## Distance mode

The screen button (or F2) shows a large score, the series total and the time. You can read them from the shooting position.
