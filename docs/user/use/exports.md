# Exports

The **Export** menu in the header of a History session saves the session in these formats:

| Entry | File | Use |
|---|---|---|
| **Shots (CSV)** | One row per shot with the score, position and metrics | Spreadsheets |
| **Trace (CSV)** | The trace samples of the selected shot, or of all shots, with the number and the kind of each shot | Your own analysis |
| **Shots (CSV, decimal comma)**, **Trace (CSV, decimal comma)** | The same data for a spreadsheet that writes "10,6" and not "10.6" | Excel or LibreOffice with a Slovenian, German, French or Italian region |
| **Summary (JSON)** | Session, series, shots and metrics | Other programs |
| **Target (PNG)** | The target picture as you see it | Sharing |
| **Target (SVG)** | The target and the shots in true size | Printing, sharing |
| **Session file (.oosst)** | The whole session with traces | Backup, give to a coach |
| **Report (PDF)** | A printable report with the sections that you select | Coaching records |

If the spreadsheet puts all values in one column, or shows a position that is 1000 times too large, use the entry with **decimal comma**.

## Share a session

**Share image** next to the title of a History session makes an image for social media. OOSST looks for the best points of the session, for example a personal best, tens in a row or the best shot.

1. Click **Share image**.
2. Select the scores: **Decimal**, **Integer** or **Decimal and integer**.
3. Select the **Headline**, or keep the automatic one.
4. Under **Facts below the target**, select what the image shows, for example the number of shots, the total or the average. You can select up to 8 facts. **Automatic selection** lets OOSST select.
5. To compare the session with a world record or with an Olympic qualification, select a **Comparison**. **Automatic: the strongest comparison** selects the competition in which you leave the largest share of the athletes behind. The session needs 10 shots or more. With fewer or more shots than the competition, OOSST uses your average, and the image says so.
6. Select the picture: **Best shot with its trace** or **All shots**.
7. Select the format: **Post (4:5)** or **Story (9:16)**.
8. Click **Save image**. On this computer and on pages with HTTPS, **Share…** gives the image to another app.

The image shows your name only when you turn on **Show the shooter name**. The browser keeps the other choices for your next image. OOSST does not send the image. You decide where it goes.

### Compare with your own results

You can add results to the **Comparison** list, for example the championship of your club or a national record.

1. Make a JSON file with the results. The link **Newest results of the project** in the dialog shows an example. The schema is `oosst.comparisons.v1`.
2. In the **Share image** dialog, click **Import results** and select the file.
3. Select the result under **Comparison**.

`scores_tenths` has each score multiplied by 10, the highest score first. A new import replaces the file before it. **Remove imported results** goes back to the results of OOSST. OOSST does not download results from the internet.

## Import a session file

In History, click **Import session file** and select the `.oosst` file. If the library has the same session with other content, OOSST asks **Replace**, **Copy** or **Cancel**. **Copy** keeps the stored session and imports the file as a new session.

## Settings and backups

- Settings → **Station** → **Settings file** exports and imports your settings, presets and, optionally, equipment profiles.
- Settings → **Station** → **Data** shows the backups. OOSST makes one automatic backup each day and keeps the newest 7. **Backup now** makes a backup at once, and **Restore** restores a backup. For the folders, see [Install OOSST on Linux](../install/linux.md#where-oosst-keeps-your-data) or [Install OOSST on Windows](../install/windows.md#where-oosst-keeps-your-data).
