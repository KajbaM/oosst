## Why
A spreadsheet of a region with a decimal comma, for example Slovenia or Germany, does not read the CSV files correctly. In a test, LibreOffice with a Slovenian region read the position "1.250" mm as 1250 and the score "10.6" as text. Such a spreadsheet can also expect a semicolon between the fields, and then it puts each line in one column. Without the UTF-8 mark, a spreadsheet can show a name such as "Črt" with wrong characters.

## What Changes
- The Export menu of History has two more entries: "Shots (CSV, decimal comma)" and "Trace (CSV, decimal comma)" (FR-DATA-004).
- The files "Shots (CSV)" and "Trace (CSV)" do not change, so a program that reads them continues to work.

## Impact
Capability: data-storage (FR-DATA-004). Code: `export.rs` in the core, the two CSV functions of `oosst-wasm`, and the Export menu. No new setting and no change of stored data. The user selects the form: the browser does not know the region of the spreadsheet.
