## MODIFIED Requirements

### Requirement: NFR-INST-002 Starting the app opens the UI in the default browser automatically
The station SHALL open its local URL in the default browser when it is ready, unless `--no-open` is given, and SHALL print the URL on the console.

Priority: M (Must) · Milestone: - · Origin: `docs/archive/05-non-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the user starts `oosst-station` without options
- **THEN** the options have `open_browser` true (the schema default of `station.open_browser`), the station prints `OOSST station ready at http://127.0.0.1:<port>/ (listening on <address>)`, and it opens that URL with `xdg-open` on Linux

#### Scenario: No browser
- **WHEN** the user starts the station with `--no-open`, or the browser does not open
- **THEN** the station does not open a browser, or it logs a warning that tells the user to open the URL manually, and it still serves the UI

#### Scenario: Tray indicator
- **WHEN** the station runs on a Linux desktop with a status tray
- **THEN** a tray icon shows the station state and gives Open UI and Quit actions

#### Scenario: Windows notification area icon
- **WHEN** the station runs on Windows 10 or Windows 11 without `--no-tray` (`crates/oosst-station/src/tray/win32.rs`; `nfr_inst_002_tray_icon_pixels_have_one_colour_for_each_state`, manual check in the Windows VMs)
- **THEN** an icon in the notification area shows the station state in its colour and tooltip, a left click opens the UI, the right-click menu gives Open UI and Quit, and Quit stops the station as Ctrl-C does

#### Scenario: Tray of the range hub
- **WHEN** the program runs with `--hub` and 1 of 2 known lanes is online (`fr_hub_010_the_tray_of_a_hub_shows_the_lanes_that_are_online`)
- **THEN** the tray has the title "OOSST range hub", and its menu shows "Range hub: Lanes online: 1 of 2"
