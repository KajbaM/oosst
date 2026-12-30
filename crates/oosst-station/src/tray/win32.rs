//! The tray icon in the Windows notification area (NFR-INST-002, ADR-021,
//! windows-tray design D1 to D7).
//!
//! The thread `oosst-tray` makes a hidden top-level window, adds the
//! notification icon and runs the Win32 message loop. The tray task on the
//! async runtime reads the station state once per second and posts a
//! changed state to the window. The window sends the menu actions back to
//! the task through a bounded channel. No side waits for the other (A4).

use super::icon::icon_pixels;
use super::{current_state, effect, model, Effect, Inputs, MenuEntry, SessionStatus};
use super::{TrayAction, TrayState};
use std::cell::RefCell;
use std::time::Duration;
use tokio::sync::{mpsc, oneshot};
use tokio::time::{self, MissedTickBehavior};
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{
    GetLastError, ERROR_CLASS_ALREADY_EXISTS, HINSTANCE, HWND, LPARAM, LRESULT, WPARAM,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Shell::{
    Shell_NotifyIconW, NIF_ICON, NIF_MESSAGE, NIF_SHOWTIP, NIF_TIP, NIM_ADD, NIM_DELETE,
    NIM_MODIFY, NIM_SETVERSION, NIN_SELECT, NOTIFYICONDATAW, NOTIFYICON_VERSION_4,
    NOTIFY_ICON_DATA_FLAGS, NOTIFY_ICON_MESSAGE,
};
use windows::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreateIcon, CreatePopupMenu, CreateWindowExW, DefWindowProcW, DestroyIcon,
    DestroyMenu, DestroyWindow, DispatchMessageW, GetMessageW, GetSystemMetrics, PostMessageW,
    PostQuitMessage, RegisterClassExW, RegisterWindowMessageW, SetForegroundWindow, TrackPopupMenu,
    TranslateMessage, HICON, MF_GRAYED, MF_SEPARATOR, MF_STRING, MSG, SM_CXSMICON, TPM_NONOTIFY,
    TPM_RETURNCMD, TPM_RIGHTBUTTON, WINDOW_EX_STYLE, WM_APP, WM_CLOSE, WM_CONTEXTMENU, WM_DESTROY,
    WM_ENDSESSION, WM_NULL, WNDCLASSEXW, WS_OVERLAPPED,
};

/// The icon sends its mouse and keyboard events with this message.
const WM_TRAY: u32 = WM_APP + 1;
/// The tray task posts a new state with this message (`wParam`: the state
/// index).
const WM_STATE: u32 = WM_APP + 2;
/// `NIN_SELECT | NINF_KEY`: the user selected the icon with the keyboard.
const NIN_KEYSELECT: u32 = NIN_SELECT | 1;
/// The id of the one icon of the window.
const ICON_ID: u32 = 1;
/// The tray task reads the station state at this interval (as on Linux).
const POLL: Duration = Duration::from_secs(1);
/// The end of the station waits at most this long for the icon delete.
const CLOSE_WAIT: Duration = Duration::from_millis(500);
/// Windows can end the process when the window procedure returns from
/// `WM_ENDSESSION`. The window waits this long for the end of the station:
/// the limit of the shutdown. Windows itself waits about 5 s.
const END_SESSION_WAIT: Duration = crate::start::SHUTDOWN_TIMEOUT;
/// The states in the order of their index.
const STATES: [TrayState; 4] = [
    TrayState::Ready,
    TrayState::Running,
    TrayState::Paused,
    TrayState::CameraLost,
];

/// The index of the icon of `state`. A hub has the Ready icon.
fn state_index(state: TrayState) -> usize {
    STATES.iter().position(|item| *item == state).unwrap_or(0)
}

/// The menu command id of an action (0 is "no command").
fn command_id(action: TrayAction) -> usize {
    match action {
        TrayAction::OpenUi => 1,
        TrayAction::Quit => 2,
    }
}

fn command_action(id: usize) -> Option<TrayAction> {
    [TrayAction::OpenUi, TrayAction::Quit]
        .into_iter()
        .find(|action| command_id(*action) == id)
}

/// A null-terminated UTF-16 text.
fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(Some(0)).collect()
}

/// The data of the window. Only the thread `oosst-tray` uses it.
struct Window {
    hwnd: HWND,
    state: TrayState,
    url: String,
    icons: Vec<HICON>,
    actions: mpsc::Sender<TrayAction>,
    /// The id of the `TaskbarCreated` message (design D6).
    taskbar_created: u32,
    /// The window sends `()` here after it deleted the icon.
    closed: Option<std::sync::mpsc::Sender<()>>,
}

thread_local! {
    static WINDOW: RefCell<Option<Window>> = const { RefCell::new(None) };
}

/// Runs `read` on the window data. The borrow ends before the caller calls
/// Win32 again, because a Win32 call can dispatch a message to
/// [`window_proc`] on this thread.
fn with_window<T>(read: impl FnOnce(&mut Window) -> T) -> Option<T> {
    WINDOW.with(|cell| cell.borrow_mut().as_mut().map(read))
}

/// Makes an icon from the pixels of `state`: a 32-bit colour image with
/// alpha, and a 1-bit mask (rows of whole 16-bit words) that marks the
/// transparent pixels.
fn make_icon(state: TrayState, size: u32) -> windows::core::Result<HICON> {
    let rgba = icon_pixels(state, size);
    let bgra: Vec<u8> = rgba
        .chunks(4)
        .flat_map(|pixel| [pixel[2], pixel[1], pixel[0], pixel[3]])
        .collect();
    let row_bytes = size.div_ceil(16) * 2;
    let mut mask = vec![0_u8; (row_bytes * size) as usize];
    for y in 0..size {
        for x in 0..size {
            if rgba[((y * size + x) * 4 + 3) as usize] == 0 {
                mask[(y * row_bytes + x / 8) as usize] |= 0x80 >> (x % 8);
            }
        }
    }
    let side = i32::try_from(size).unwrap_or(16);
    // SAFETY: `mask` has `side` rows of `row_bytes` bytes, and `bgra` has
    // `side` × `side` pixels of 4 bytes. Both live for the call.
    unsafe { CreateIcon(None, side, side, 1, 32, mask.as_ptr(), bgra.as_ptr()) }
}

/// Sends one notification icon message. `false`: the shell refused it.
fn notify(message: NOTIFY_ICON_MESSAGE, hwnd: HWND, icon: HICON, tooltip: &str) -> bool {
    let mut flags = NOTIFY_ICON_DATA_FLAGS(0);
    if message == NIM_ADD || message == NIM_MODIFY {
        flags = NIF_ICON | NIF_TIP | NIF_SHOWTIP;
    }
    if message == NIM_ADD {
        flags |= NIF_MESSAGE;
    }
    let mut data = NOTIFYICONDATAW {
        cbSize: u32::try_from(std::mem::size_of::<NOTIFYICONDATAW>()).unwrap_or(0),
        hWnd: hwnd,
        uID: ICON_ID,
        uFlags: flags,
        uCallbackMessage: WM_TRAY,
        hIcon: icon,
        ..NOTIFYICONDATAW::default()
    };
    // The tooltip has at most 127 UTF-16 units and a null (design, risks).
    for (slot, unit) in data.szTip.iter_mut().zip(tooltip.encode_utf16().take(127)) {
        *slot = unit;
    }
    data.Anonymous.uVersion = NOTIFYICON_VERSION_4;
    // SAFETY: `data` is a complete `NOTIFYICONDATAW` with its size in
    // `cbSize`, and it lives for the call.
    unsafe { Shell_NotifyIconW(message, &raw const data) }.as_bool()
}

/// Adds the icon (at the start, and after a restart of Explorer).
fn add_icon() {
    let Some((hwnd, icon, tooltip)) = with_window(|window| {
        let icon = window.icons[state_index(window.state)];
        (window.hwnd, icon, model(window.state, &window.url).tooltip)
    }) else {
        return;
    };
    if notify(NIM_ADD, hwnd, icon, &tooltip) {
        notify(NIM_SETVERSION, hwnd, icon, &tooltip);
        tracing::info!("status tray icon shown");
    } else {
        tracing::warn!(
            "the notification area refused the tray icon; it shows when Explorer starts again"
        );
    }
}

fn set_state(state: TrayState) {
    let Some((hwnd, icon, tooltip)) = with_window(|window| {
        window.state = state;
        let icon = window.icons[state_index(state)];
        (window.hwnd, icon, model(state, &window.url).tooltip)
    }) else {
        return;
    };
    if !notify(NIM_MODIFY, hwnd, icon, &tooltip) {
        tracing::debug!(?state, "the notification area refused the icon change");
    }
}

/// Sends an action to the tray task without a wait (design D3).
fn send(action: TrayAction) {
    let sent = with_window(|window| window.actions.try_send(action));
    if let Some(Err(error)) = sent {
        tracing::warn!(?action, %error, "tray action dropped");
    }
}

/// Shows the menu of the tray model at the point `x`, `y` (design D5).
fn show_menu(hwnd: HWND, x: i32, y: i32) {
    let Some((state, url)) = with_window(|window| (window.state, window.url.clone())) else {
        return;
    };
    // SAFETY: a plain Win32 call; the menu is destroyed below.
    let menu = match unsafe { CreatePopupMenu() } {
        Ok(menu) => menu,
        Err(error) => {
            tracing::warn!(%error, "could not make the tray menu");
            return;
        }
    };
    for entry in model(state, &url).menu {
        let (flags, id, text) = match &entry {
            MenuEntry::Label(text) => (MF_STRING | MF_GRAYED, 0, wide(text)),
            MenuEntry::Separator => (MF_SEPARATOR, 0, Vec::new()),
            MenuEntry::Action { label, action } => (MF_STRING, command_id(*action), wide(label)),
        };
        let pointer = if text.is_empty() {
            PCWSTR::null()
        } else {
            PCWSTR(text.as_ptr())
        };
        // SAFETY: `text` is null terminated and lives for the call.
        if let Err(error) = unsafe { AppendMenuW(menu, flags, id, pointer) } {
            tracing::warn!(%error, "could not fill the tray menu");
        }
    }
    // SAFETY: plain Win32 calls on the window and the menu of this thread.
    // The foreground window makes the menu close on a click elsewhere, and
    // `WM_NULL` after the menu is the documented work-around for a menu
    // that does not close (design D5).
    let command = unsafe {
        let _ = SetForegroundWindow(hwnd);
        let command = TrackPopupMenu(
            menu,
            TPM_RETURNCMD | TPM_RIGHTBUTTON | TPM_NONOTIFY,
            x,
            y,
            None,
            hwnd,
            None,
        );
        let _ = DestroyMenu(menu);
        let _ = PostMessageW(Some(hwnd), WM_NULL, WPARAM(0), LPARAM(0));
        command
    };
    if let Some(action) = usize::try_from(command.0).ok().and_then(command_action) {
        send(action);
    }
}

/// The signed 16-bit low and high words of a message parameter.
fn point_of(value: usize) -> (i32, i32) {
    let low = i32::from((value & 0xffff) as u16 as i16);
    let high = i32::from(((value >> 16) & 0xffff) as u16 as i16);
    (low, high)
}

/// Deletes the icon and tells it to [`CloseOnDrop`].
fn delete_icon() {
    let closed = with_window(|window| (window.hwnd, window.closed.take()));
    if let Some((hwnd, closed)) = closed {
        notify(NIM_DELETE, hwnd, HICON::default(), "");
        if let Some(closed) = closed {
            let _ = closed.send(());
        }
    }
}

/// The user logs out or the computer stops (NFR-REL-012): the station
/// stops as with Quit. Windows does not send the console events of the
/// logout and the shutdown to a program that has a window.
fn end_session() {
    tracing::info!("Windows ends the session");
    delete_icon();
    send(TrayAction::Quit);
}

extern "system" fn window_proc(
    hwnd: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match message {
        WM_TRAY => {
            // NOTIFYICON_VERSION_4: the low word of `lParam` is the event,
            // and `wParam` has the anchor point of the icon.
            let event = u32::try_from(lparam.0 & 0xffff).unwrap_or(0);
            if event == NIN_SELECT || event == NIN_KEYSELECT {
                send(TrayAction::OpenUi);
            } else if event == WM_CONTEXTMENU {
                let (x, y) = point_of(wparam.0);
                show_menu(hwnd, x, y);
            }
            LRESULT(0)
        }
        WM_STATE => {
            if let Some(state) = STATES.get(wparam.0) {
                set_state(*state);
            }
            LRESULT(0)
        }
        WM_ENDSESSION => {
            // `wParam` 0: another program cancelled the logout.
            if wparam.0 != 0 {
                end_session();
                // The process ends during this wait.
                std::thread::sleep(END_SESSION_WAIT);
            }
            LRESULT(0)
        }
        WM_CLOSE => {
            delete_icon();
            // SAFETY: the window belongs to this thread.
            let _ = unsafe { DestroyWindow(hwnd) };
            LRESULT(0)
        }
        WM_DESTROY => {
            // SAFETY: ends the message loop of this thread.
            unsafe { PostQuitMessage(0) };
            LRESULT(0)
        }
        _ => {
            let taskbar = with_window(|window| window.taskbar_created).unwrap_or(0);
            if taskbar != 0 && message == taskbar {
                add_icon();
                return LRESULT(0);
            }
            // SAFETY: the default handling of all other messages.
            unsafe { DefWindowProcW(hwnd, message, wparam, lparam) }
        }
    }
}

/// Makes the window and the icons of the thread. Returns the window.
fn create(
    state: TrayState,
    url: String,
    actions: mpsc::Sender<TrayAction>,
    closed: std::sync::mpsc::Sender<()>,
) -> Result<HWND, String> {
    // SAFETY: plain Win32 calls. The class name and the window name are
    // static texts. The window procedure is a `extern "system"` function.
    unsafe {
        let size = u32::try_from(GetSystemMetrics(SM_CXSMICON))
            .ok()
            .filter(|size| (16..=64).contains(size))
            .unwrap_or(16);
        let icons = STATES
            .iter()
            .map(|state| make_icon(*state, size))
            .collect::<windows::core::Result<Vec<_>>>()
            .map_err(|error| format!("could not make the tray icons: {error}"))?;
        let instance: HINSTANCE = GetModuleHandleW(None)
            .map_err(|error| format!("no module handle: {error}"))?
            .into();
        let class = w!("OOSST.StationTray");
        let class_info = WNDCLASSEXW {
            cbSize: u32::try_from(std::mem::size_of::<WNDCLASSEXW>()).unwrap_or(0),
            lpfnWndProc: Some(window_proc),
            hInstance: instance,
            lpszClassName: class,
            ..WNDCLASSEXW::default()
        };
        if RegisterClassExW(&raw const class_info) == 0
            && GetLastError() != ERROR_CLASS_ALREADY_EXISTS
        {
            return Err(format!(
                "could not register the tray window class: {}",
                windows::core::Error::from_thread()
            ));
        }
        let hwnd = CreateWindowExW(
            WINDOW_EX_STYLE(0),
            class,
            w!("OOSST station"),
            WS_OVERLAPPED,
            0,
            0,
            0,
            0,
            None,
            None,
            Some(instance),
            None,
        )
        .map_err(|error| format!("could not make the tray window: {error}"))?;
        let taskbar_created = RegisterWindowMessageW(w!("TaskbarCreated"));
        WINDOW.with(|cell| {
            *cell.borrow_mut() = Some(Window {
                hwnd,
                state,
                url,
                icons,
                actions,
                taskbar_created,
                closed: Some(closed),
            });
        });
        Ok(hwnd)
    }
}

/// The thread `oosst-tray`: the window, the icon and the message loop.
fn thread_main(
    state: TrayState,
    url: String,
    actions: mpsc::Sender<TrayAction>,
    closed: std::sync::mpsc::Sender<()>,
    ready: oneshot::Sender<Result<isize, String>>,
) {
    let hwnd = match create(state, url, actions, closed) {
        Ok(hwnd) => hwnd,
        Err(error) => {
            let _ = ready.send(Err(error));
            return;
        }
    };
    add_icon();
    let _ = ready.send(Ok(hwnd.0 as isize));
    let mut message = MSG::default();
    // SAFETY: the standard message loop of this thread. `GetMessageW`
    // returns 0 after `WM_QUIT` and -1 on an error.
    unsafe {
        while GetMessageW(&raw mut message, None, 0, 0).0 > 0 {
            let _ = TranslateMessage(&raw const message);
            DispatchMessageW(&raw const message);
        }
    }
    if let Some(window) = WINDOW.with(|cell| cell.borrow_mut().take()) {
        for icon in window.icons {
            // SAFETY: the icons belong to this thread and are not used
            // after this.
            let _ = unsafe { DestroyIcon(icon) };
        }
    }
}

/// Closes the window when the tray task ends, and waits a short time for
/// the icon delete (design D6).
struct CloseOnDrop {
    hwnd: isize,
    closed: std::sync::mpsc::Receiver<()>,
}

impl Drop for CloseOnDrop {
    fn drop(&mut self) {
        // SAFETY: `PostMessageW` to a window of another thread does not
        // wait. A window that is gone gives an error, which is ignored.
        let posted = unsafe {
            PostMessageW(
                Some(HWND(self.hwnd as *mut core::ffi::c_void)),
                WM_CLOSE,
                WPARAM(0),
                LPARAM(0),
            )
        };
        if posted.is_ok() {
            let _ = self.closed.recv_timeout(CLOSE_WAIT);
        }
    }
}

/// Shows the tray and runs its actions until the station stops.
pub(super) async fn run(inputs: Inputs) {
    let (actions, mut clicks) = mpsc::channel(8);
    let (closed_sender, closed) = std::sync::mpsc::channel();
    let (ready_sender, ready) = oneshot::channel();
    let mut session = SessionStatus::default();
    let mut shown = current_state(&inputs, &mut session);
    let url = inputs.url.clone();
    let spawned = std::thread::Builder::new()
        .name("oosst-tray".to_owned())
        .spawn(move || thread_main(shown, url, actions, closed_sender, ready_sender));
    if let Err(error) = spawned {
        tracing::warn!(%error, "no status tray; could not start its thread");
        return;
    }
    let hwnd = match ready.await {
        Ok(Ok(hwnd)) => hwnd,
        Ok(Err(error)) => {
            tracing::warn!(
                %error,
                "no status tray; the station runs without a tray icon (use --no-tray to stop this message)"
            );
            return;
        }
        Err(_) => {
            tracing::warn!("no status tray; its thread stopped");
            return;
        }
    };
    let _close = CloseOnDrop { hwnd, closed };
    let mut ticker = time::interval(POLL);
    ticker.set_missed_tick_behavior(MissedTickBehavior::Skip);
    loop {
        tokio::select! {
            Some(action) = clicks.recv() => match effect(action, &inputs.url) {
                Effect::OpenBrowser(url) => {
                    if let Err(error) = crate::cli::open_browser(&url) {
                        tracing::warn!(%error, "could not open the browser; open the URL manually");
                    }
                }
                Effect::Shutdown => inputs.quit.notify_one(),
            },
            _ = ticker.tick() => {
                let state = current_state(&inputs, &mut session);
                if state != shown {
                    // SAFETY: `PostMessageW` to the tray window does not
                    // wait (design D3).
                    let posted = unsafe {
                        PostMessageW(
                            Some(HWND(hwnd as *mut core::ffi::c_void)),
                            WM_STATE,
                            WPARAM(state_index(state)),
                            LPARAM(0),
                        )
                    };
                    if let Err(error) = posted {
                        tracing::warn!(%error, "status tray stopped");
                        return;
                    }
                    shown = state;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nfr_inst_002_windows_tray_ids_round_trip() {
        for (index, state) in STATES.iter().enumerate() {
            assert_eq!(state_index(*state), index);
        }
        for action in [TrayAction::OpenUi, TrayAction::Quit] {
            assert_eq!(command_action(command_id(action)), Some(action));
        }
        assert_eq!(command_action(0), None);
        assert_eq!(point_of(0xffff_0010), (16, -1));
    }

    #[test]
    fn nfr_rel_012_the_end_of_the_windows_session_stops_the_station() {
        let (actions, mut clicks) = mpsc::channel(8);
        let (closed_sender, closed) = std::sync::mpsc::channel();
        let hwnd = create(
            TrayState::Ready,
            "http://127.0.0.1/".to_owned(),
            actions,
            closed_sender,
        )
        .expect("tray window");
        // A cancelled logout changes nothing.
        window_proc(hwnd, WM_ENDSESSION, WPARAM(0), LPARAM(0));
        assert!(clicks.try_recv().is_err());
        assert!(closed.try_recv().is_err());
        end_session();
        assert_eq!(clicks.try_recv(), Ok(TrayAction::Quit));
        assert_eq!(closed.try_recv(), Ok(()));
    }
}
