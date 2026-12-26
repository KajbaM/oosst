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

## Import a session file

In History, click **Import session file** and select the `.oosst` file. If the library has the same session with other content, OOSST asks **Replace**, **Copy** or **Cancel**. **Copy** keeps the stored session and imports the file as a new session.

## Settings and backups

- Settings → **Station** → **Settings file** exports and imports your settings, presets and, optionally, equipment profiles.
- Settings → **Station** → **Data** shows the backups. OOSST makes one automatic backup each day and keeps the newest 7. **Backup now** makes a backup at once, and **Restore** restores a backup. For the folders, see [Install OOSST on Linux](../install/linux.md#where-oosst-keeps-your-data) or [Install OOSST on Windows](../install/windows.md#where-oosst-keeps-your-data).
