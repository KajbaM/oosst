# Exports

To save a session as a file, open it in [History](history-and-replay.md) and select an entry of the **Export** menu in its header:

| Entry | File | Use |
|---|---|---|
| **Shots (CSV)** | One row per shot with the score, position and metrics | Spreadsheets |
| **Trace (CSV)** | The trace samples of the selected shot, with the number and the kind of each shot | Your own analysis |
| **Shots (CSV, decimal comma)**, **Trace (CSV, decimal comma)** | The same data for a spreadsheet that writes "10,6" and not "10.6" | Excel or LibreOffice with a Slovenian, German, French or Italian region |
| **Summary (JSON)** | Session, series, shots and metrics | Other programs |
| **Target (PNG)** | The target picture as you see it | Sharing |
| **Target (SVG)** | The target and the shots in true size | Printing, sharing |
| **Session file (.oosst)** | The whole session with traces | Copy to another station, give to a coach |
| **Report (PDF)** | A printable report. See [Make a PDF report](#make-a-pdf-report). | Coaching records |

- To get the trace of all shots in one file, click **Shot group** before you export.
- If the spreadsheet puts all values in one column, or shows a position that is 1000 times too large, use the entry with **decimal comma**.
- The session file does not contain your heart rate, your breath or your ECG. See [Who sees the values](sensors.md#who-sees-the-values).

## Make a PDF report

1. In the **Export** menu, select **Report (PDF)**, or press Ctrl+P in History.
2. Select the **Sections**: **General information**, **All shots on one target**, **Series with shot details**, **Graphs** and **Coach notes**.
3. Click **Download PDF**.

The browser keeps the selection for the next report.

## Share a session

**Share image** next to the title of a History session makes an image for social media. OOSST looks for the best points of the session, for example a personal best, tens in a row or the best shot.

1. Click **Share image**.
2. Select the **Scores**: **Decimal (10.6)**, **Integer (10)** or **Decimal and integer**.
3. Select the **Headline**, or keep the automatic one.
4. Under **Facts below the target**, select what the image shows, for example the number of shots, the total or the average. You can select up to 8 facts. **Automatic selection** lets OOSST select.
5. To compare the session with a world record or with an Olympic qualification, select a **Comparison**. **Automatic: the strongest comparison** selects the competition in which you leave the largest share of the athletes behind. The session needs 10 shots or more. With fewer or more shots than the competition, OOSST uses your average, and the image says so.
6. Select the **Picture**: **Best shot with its trace** or **All shots**.
7. Select the **Format**: **Post (4:5)** or **Story (9:16)**.
8. Select if the image shows the name of the shooter, the name of the session and the date.
9. Click **Save image**. On this computer and on pages with HTTPS, **Share…** gives the image to another app.

The image shows your name only when you select **Show the shooter name**. You must select it for each image. The browser keeps the other choices for your next image. OOSST does not send the image. You decide where it goes.

### Compare with your own results

You can add results to the **Comparison** list, for example the championship of your club or a national record.

1. Make a file with the results. The link **Newest results of the project (opens a website)** in the dialog shows an example. Keep the line with `oosst.comparisons.v1`.
2. In the **Share image** dialog, click **Import results** and select the file.
3. Select the result under **Comparison**.

`scores_tenths` has each score multiplied by 10, the highest score first. A new import replaces the file before it. **Remove imported results** goes back to the results of OOSST. OOSST does not download results from the internet.

## Import a session file

In History, click **Import session file** and select the `.oosst` file. Only the owner of the station can do this.

If the library has the same session with other content, OOSST asks you what to do. **Replace** replaces the stored session. **Copy** keeps the stored session and imports the file as a new session. **Cancel** changes nothing.

## Settings and backups

- To copy your settings and your own presets to another station, go to Settings → **Station** → **Settings file**. Click **Export settings** there, and **Import settings** on the other station. To copy the equipment profiles too, select **Include equipment profiles** before the export. Before the import, OOSST shows what changes. The file does not contain the camera controls and the paired devices.
- Settings → **Station** → **Data** shows the backups. OOSST makes one automatic backup each day and keeps the newest 7. **Backup now** makes a backup at once. **Restore** replaces all sessions with the backup. OOSST makes a backup of the present library first. For the folders, see [Install OOSST on Linux](../install/linux.md#where-oosst-keeps-your-data) or [Install OOSST on Windows](../install/windows.md#where-oosst-keeps-your-data).
