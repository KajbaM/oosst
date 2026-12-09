# Proposal: windows-tray

## Why

On Linux the station shows a status tray icon (NFR-INST-002, ADR-011). The icon shows the station state (Ready, Session runs, Session paused, Camera lost) and gives Open UI and Quit. On Windows the station shows no tray icon: the user sees only a console window (docs/21 Q-PLAT-2, ADR-011 consequences). The Windows zip README says "There is no ... status tray icon". The change `windows-support` makes the camera and the microphone work on Windows; it names the Windows tray as a separate change. Windows is not feature complete without it.

## What Changes

- On Windows, the station shows an icon in the notification area of the taskbar. It uses the same pure tray model as Linux (`tray.rs`: state, tooltip, menu, effects).
- The icon has one colour for each state. The station draws the icons from pixels, so the executable needs no icon files.
- A left click opens the UI. A right click shows the menu: the state line, Open UI and Quit. Quit stops the station as Ctrl-C does.
- After a restart of Windows Explorer, the station shows the icon again (`TaskbarCreated` message).
- `--no-tray` and `OOSST_NO_TRAY=1` disable the icon, as on Linux.
- ADR-021 in docs/15 records the Win32 notification icon through the `windows` crate. ADR-011 refers to it.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `nfr-installability`: NFR-INST-002 gets a scenario for the Windows notification area icon.

## Impact

- Station: `tray.rs` (model, icon pixels), new `tray/win32.rs` and `tray/icon.rs` (Win32 window, notification icon, menu, message loop on the thread `oosst-tray`). `Cargo.toml`: `windows` features `Win32_UI_Shell`, `Win32_UI_WindowsAndMessaging`, `Win32_Graphics_Gdi`, `Win32_System_LibraryLoader`.
- No new crate. No change on Linux.
- Docs: docs/14 §13, docs/15 (ADR-021, ADR-011 note), `packaging/windows/README.txt`, CHANGELOG.

## Out of scope

- A tray icon on macOS (Q-PLAT-1).
- An application icon in the executable resources and a start menu entry (`distribution-packaging` 3.1, the msi).
- Balloon notifications.
