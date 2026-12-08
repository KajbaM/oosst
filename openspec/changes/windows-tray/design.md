# Design: windows-tray

## Context

ADR-011 gives the Linux tray: `ksni` (StatusNotifierItem over D-Bus) on the tokio runtime. The pure model in `oosst-station/src/tray.rs` maps the station state to the tooltip, the icon and the menu, and a menu action to its effect. ADR-011 names `tray-icon` as the first candidate for Windows. The station already depends on the `windows` crate 0.101 for the Media Foundation camera (ADR-019).

## Goals / Non-Goals

Goals:

- The Linux behaviour on Windows 10 and Windows 11: the state in the icon and the tooltip, Open UI, Quit.
- No new crate, no icon files, no change on Linux.
- No effect on the real-time path or the session actor (A4, A5).

Non-goals: macOS, an icon in the executable resources, a start menu entry (the msi, `distribution-packaging` 3.1), balloon notifications.

## Decisions

### D1. Win32 notification icon through the `windows` crate

The station calls `Shell_NotifyIconW` and the window and menu functions of `user32` through the `windows` crate. Alternatives:

| Option | Result |
|---|---|
| `tray-icon` 0.26 | Rejected: it adds `muda`, `png`, `crossbeam-channel` and other crates for a function of about 300 lines. It also needs a Win32 message loop on the calling thread, so the thread model is the same. |
| `windows` crate (chosen) | Already a dependency (ADR-019). Four more API features, no new crate. |

### D2. A hidden top-level window on its own thread

A notification icon sends its mouse events to a window. The thread `oosst-tray` makes a hidden top-level window and runs the Win32 message loop. A message-only window (`HWND_MESSAGE`) does not get the broadcast `TaskbarCreated`, so the window is a normal top-level window that the station never shows.

The thread is not on the async runtime: `GetMessageW` blocks. The thread does no other work, so it cannot block the actor, the hub or the real-time path (A4).

### D3. Data flow without locks

- The tray task on the tokio runtime reads the state once per second, as on Linux (`current_state`). When the state changes, it posts `WM_APP + 1` to the window, with the state in `wParam`. `PostMessageW` does not wait.
- The window procedure sends a menu action to the tray task with `tokio::sync::mpsc::Sender::try_send` (channel of 8). It does not wait. A full channel drops the click and logs a warning (A10).
- The tray task runs the effect (open the browser, or notify `quit`), as on Linux.

### D4. Icons from pixels

A pure function `tray::icon_pixels(state, size)` gives the RGBA pixels of a square icon, so Linux tests cover it:

- Ready: a green ring.
- Session runs: a red filled circle (the record symbol).
- Session paused: two amber bars.
- Camera lost: an orange triangle with a dark exclamation mark.

Each state has a different shape and colour, so the user can see the state also without colour vision. The Windows code makes an `HICON` with `CreateIconIndirect` from a 32-bit colour bitmap and a mask, in the small icon size of the system (`SM_CXSMICON`, 16 px at 100 % scale). The edges have alpha anti-aliasing (`libm`, A15).

### D5. Mouse and menu

The icon uses `NOTIFYICON_VERSION_4`:

- `NIN_SELECT` and `NIN_KEYSELECT` (left click, Enter): Open UI.
- `WM_CONTEXTMENU` (right click, Shift+F10): a popup menu from `TrayModel::menu`. A `Label` is a disabled item, a `Separator` is a separator, and an `Action` is an item with the action as its command id. Before `TrackPopupMenu`, the window calls `SetForegroundWindow`, so the menu closes when the user clicks elsewhere.

### D6. Restart of Explorer and end of the station

- The window registers the message `TaskbarCreated`. When Explorer starts again, the window adds the icon again.
- When the tray task stops (the station stops), a guard posts `WM_CLOSE`. The window deletes the icon (`NIM_DELETE`), and the thread ends. Without this, the old icon stays in the notification area until the mouse moves over it.

### D7. Errors

When the window or the icon cannot be made (for example in a service session without a desktop), the station logs one warning and continues without a tray, as on Linux.

## Risks / Trade-offs

- [A manual check only for the Win32 part] → The pure model and the pixels have Linux tests. The Win32 part is about 300 lines; the Windows VMs check it by hand (task 2.1).
- [The tooltip is limited to 127 characters] → The text is cut at 127 UTF-16 units. A station URL is short.
- [High-DPI screens] → The icon size comes from `SM_CXSMICON` of the system DPI. The station does not declare per-monitor DPI awareness, so Windows scales the icon on other monitors.
