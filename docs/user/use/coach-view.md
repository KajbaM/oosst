# Coach view on a tablet

A coach can follow your training on a tablet or a phone on the same network.

## Pair the tablet

1. On the station, open **Settings**, then the group **Station**. The **Network** section is in this group.
2. Turn on **LAN access**.
3. Start the station again. The change applies after a restart.
4. In **Role of the new device**, select **Coach** (session control, notes and settings). **Viewer**, which is selected at first, permits only the live view and the replay.
5. Click **Add device**. The station shows a QR code and a PIN.
6. On the tablet, scan the QR code, or open the address and enter the PIN.

The PIN and the QR code work one time and for 5 minutes. The page shows the time that is left. To stop the pairing before that, click **Cancel pairing**.

On Windows, the firewall must allow OOSST on private networks. If the firewall blocks OOSST, the tablet cannot open the address. See [Allow LAN access](../install/windows.md#allow-lan-access).

If the tablet shows **This browser blocks site data**, allow cookies and site data for the address of the station in the settings of the browser. Then load the page again.

## Use the coach view

Click **Coach** in the top bar. The view is a set of panels. **Layout preset** selects the panels:

- **Tablet** shows the session controls, the live target, the shot table and the statistics.
- **Wide** is for a large screen. It also shows the **Composite** of the group.

To show, hide or move panels, click **Edit layout**. Each browser keeps its own layout.

| Panel | What it does |
|---|---|
| **Session controls** | Shows the phase, the time left and the shots left. Starts, pauses and ends the session. See [A training session](sessions.md#during-the-session). |
| **Live target** | The target with the trace and the shots. |
| **Composite** | All shots of the group on one target. |
| **Shot table** | The shots of the session. Click a shot to open its details: the score, the trace, the graphs, all metrics and the notes. There you can also change the kind of the shot, or delete and restore it. |
| **Statistics** | The values of the group. See [Statistics and charts](statistics-and-charts.md). |
| **Camera preview** | The image of the camera during a camera session. |
| **Live graphs** | The distance from the centre and the speed of the aim. |
| **Notes** | Notes and **Quick tags** for the selected shot. Without a selected shot, the note belongs to the present time of the session. OOSST saves the notes with the session, and the PDF report can contain them. |
| **Sound event log** | Each sound with its decision, the reason, the level and the waveform. It also shows the fire kind (**Live shot** or **Dry shot**) and the similarity to your taught shots. **Promote** makes a shot from a rejected sound. **Reject** deletes the shot of an accepted sound, and **Restore** brings it back. |
| **What-if** | Tests other values of the shot detection on the sounds of this session. See [Test the shot detection](#test-the-shot-detection). |
| **Calibration** | Corrects the zero during a session. See [Correct the zero from the tablet](#correct-the-zero-from-the-tablet). |
| **Sensors** | The newest values of the [sensors](sensors.md). This panel shows only on a station that can connect a sensor. |

A viewer sees the panels, but cannot use the controls.

## Test the shot detection

Use the **What-if** panel when OOSST misses shots or counts sounds that are not shots.

1. Change one or more values in the panel.
2. Click **Run**. The table shows the **Recorded decision** and the **New decision** of each sound. The settings do not change.
3. If the new decisions are better, click **Apply**. OOSST then uses the values for the next sounds. The recorded shots do not change.

The panel cannot test a sound that was too quiet for the detection.

## Correct the zero from the tablet

1. In the **Calibration** panel, select the **Calibration scope**: **From now**, **Current series** or **Whole session**.
2. Use one of these controls:
   - The arrow buttons move the zero in small steps.
   - **MPI zero** moves the centre of the last shots to the centre of the target. **MPI shots** sets the number of shots, from 3 to 20.
   - **Adjust last shot** moves the last shot to the real hole.

## Remove a device

In Settings → **Station** → **Network**, find the device in **Paired devices** and click **Revoke**.
