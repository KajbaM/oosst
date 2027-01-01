# History and replay

History lists your saved sessions. You can replay every shot, see the statistics and compare sessions.

History has two tabs above the session: **Sessions** shows one session. **Progress** shows your progress over all sessions of the filters. The browser keeps the tab that you selected.

## Find a session

- The **Scope** filters limit the list by shooter, discipline, mode and date.
- Type in **Filter sessions** to search. Each word must be in the name, the notes, the tags, the target, the shooter, the discipline, the mode or the lane of the session.
- While a session runs, History shows it. Turn on **Browse other sessions** to open another session.
- **Refresh history** reads the list again. **Import session file** adds a session from a file ([Import a session file](exports.md#import-a-session-file)).

## The session page

The header of a session shows its title, its date, its duration, its target and its lane. Next to the title are **Share image** ([Share a session](exports.md#share-a-session)) and **Edit details** ([Correct the details](#correct-the-details-of-a-session)). The shooter, the notes, the tags and the conditions show below. After a pause or a change of the time in a timed match, it also shows **Does not conform to ISSF rules** with the reasons. Under the header, one row has **Shot group**, the [shot delay](#change-the-shot-delay-of-a-saved-session), the [Export](exports.md) menu and **Delete session**. The totals and the group values are in **Session info** under **Statistics** ([Statistics and charts](statistics-and-charts.md)).

## Replay a shot

1. Select a session.
2. Click the play button of a shot in the shot table, or use **Previous shot** and **Next shot** (PageUp and PageDown). The target shows the complete trace of the shot.
3. Press Space to play the trace. With the controls below the target, you can go one sample or 100 ms back or forward, or jump to the shot. You can also repeat a part around the shot, and set the speed from 0.1× to 4×.
4. The lanes under the target show distance, position, speed, sound and the values of your [sensors](sensors.md) over time. Click a lane to go to that time.
5. To see the values of a part of the trace, drag on a lane with the mouse or a finger. The target highlights this window. **Clear selection** removes it.
6. To see the hold directly before the shot, click **Zoom lanes in** some times. The shot stays in view. **Reset lane zoom** shows the full trace again.

**Shot group** shows all shots of the session on the target again.

## Look at a hold without a shot

The table **Non-shot episodes** is below the shot table. It shows each time that you aimed and did not shoot, with the values of the steadiest part of the hold. Click the play button of a row to replay the hold.

## Compare shots and sessions

- **Compare** overlays the traces of up to 10 shots. Tick the shots in the shot table. **All traces** overlays every shot of a series, a phase or the session. **Single trace** shows one shot again.
- For these overlays, **Position** selects where the traces are. **At shot point** puts all shots on the same point, so you can compare the movement. **Absolute** keeps each trace where it was on the target.
- The **Compare sessions** panel shows the values of a second session beside this one, with the difference. **Use as model** shows the second session as the model in the scope graphs.

## Progress

1. Click the **Progress** tab.
2. Select the **Value**, for example **Average score**, and **Group by**: **Session**, **Week** or **Month**.

The chart shows the value against the date. The line under the chart shows the newest value. Move the pointer on a point to see its date and value. The **Personal bests** table shows the best total, the best series and the best average per 10 shots of each discipline and session mode. The **Training calendar** shows the shots of each day in the last 26 weeks, and the share of dry and live shots.

Progress uses the sessions that the **Scope** filters and **Filter sessions** show. Some sessions do not count:

- A session with the simulator counts only when you select **Include … sessions with the simulator**.
- A session that has only sighters has no value.

Click a session in the list to open it on the **Sessions** tab.

## Correct the details of a session

You can correct the name, the shooter, the notes, the tags and the conditions of a saved session.

1. Open the session.
2. Click **Edit details**.
3. Change the fields. For example, select the correct **Shooter**.
4. Click **Save details**.

The scores and the shots do not change. The **Progress** and the filters use the new shooter.

## Correct a shot

When a saved shot is not where the hole is on the paper, move it:

1. Select the shot.
2. Click **Adjust shot**.
3. Click or drag on the target where the shot landed.
4. Click **Apply…**. In **Apply to**, select which shots move.
5. Click **Apply correction**. OOSST moves the stored shots and traces and calculates the scores again. The live calibration does not change.

**Shot kind** next to **Adjust shot** changes the kind of the selected shot, for example from a match shot to a sighter. To take a shot out of the statistics, click its exclude button in the shot table. Click the button again to include the shot.

## Recalibrate a session

Use this when the orientation, the tilt or the scale of the camera was wrong during the session.

1. Click **Recalibrate**.
2. In **Apply to**, select which shots change.
3. Select **Restore an earlier version** and a **Calibration version**, or select **Change the values** and enter the new values.
4. Click **Apply recalibration**. OOSST calculates the shots and traces again from the stored camera measurements.

A session without these measurements permits only **Adjust shot**.

## Change the shot delay of a saved session

The shot delay moves the shot time of each shot that OOSST found from the sound. Use it when the shots of a saved session are all early or all late. OOSST has one delay for live shots and one for dry shots. The row shows a delay only for a fire kind that the session has.

1. Select the session.
2. In **Shot delay of live shots (µs)** or **Shot delay of dry shots (µs)**, enter the new delay, from −20000 to 20000 µs (−20 ms to +20 ms). A positive value makes the shots later.
3. Click **Apply delay** next to that delay. Only the shots of that fire kind move. OOSST takes the position of each shot from the stored trace at the new time, and calculates the scores, totals and metrics again.

The control shows only for an ended or recovered session, and only to the owner of the station.

## Delete a session

Click **Delete session**, then **Delete**. To get the session back, click **Undo delete** in the next 10 s. Only the owner of the station can delete a session.

## Next

- [Statistics and charts](statistics-and-charts.md)
- [Exports](exports.md)
