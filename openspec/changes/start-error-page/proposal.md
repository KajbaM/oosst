## Why
A user starts OOSST from an icon. When the start fails, the user sees nothing: the start menu of Linux gives no terminal, and on Windows the console window closes with the program. Only the log file has the reason. For a damaged library, the user must also open a terminal and type a command.

## What Changes
- When the station would open the browser and the start fails, the browser shows a page with the error and the path of the log file (NFR-INST-011).
- For a damaged library with a good backup, the page has a button. It does the same as `restore-library` and starts OOSST again. The user decides, so Q-DATA-14 stays as it is.
- The message for a used port names the port and the option `--port`. Before, it was only the text of the operating system.
- The note about LAN access names the page of the settings where the switch is.

## Impact
Capability: nfr-installability (new requirement NFR-INST-011). Code: `start_error_page.rs` (new), `history/repair.rs`, `network.rs`, `main.rs`. No new dependency and no new setting. A `--headless` station, `--no-open`, the dataset commands and a start in a Linux terminal have no page. The page server listens on loopback only.
