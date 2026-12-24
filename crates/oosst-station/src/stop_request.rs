//! The requests that stop the station in the correct way (NFR-REL-012,
//! NFR-INST-002, docs/14 §10): Ctrl-C, the tray Quit action, and the stop
//! requests of the operating system.
//!
//! - Linux: `SIGTERM` (a service manager, the logout, the shutdown) and
//!   `SIGHUP` (the terminal closes).
//! - Windows: Ctrl-Break, and the close of the console window, the logout
//!   and the shutdown. tokio holds the console handler of the last three
//!   until the process ends. Windows sends the logout and the shutdown to
//!   the tray window as `WM_ENDSESSION` (`tray/win32.rs`).

use std::io::Write as _;

/// Waits for the first stop request. Returns its name.
pub async fn wait(quit: &tokio::sync::Notify) -> &'static str {
    tokio::select! {
        () = ctrl_c() => "Ctrl-C",
        name = system() => name,
        () = quit.notified() => "tray Quit",
    }
}

/// Prints the end of the station. The terminal can be closed already, and
/// `println!` stops the process then, before the library closes.
pub fn announce(reason: &str) {
    let _ = writeln!(std::io::stdout(), "OOSST station stops ({reason})");
}

async fn ctrl_c() {
    if let Err(error) = tokio::signal::ctrl_c().await {
        tracing::warn!(%error, "no Ctrl-C handler; use the tray Quit action to stop");
        std::future::pending::<()>().await;
    }
}

/// Waits for one kind of stop request. A kind without a handler never
/// ends, and the log tells it.
macro_rules! request {
    ($listener:expr, $name:literal) => {
        async {
            match $listener {
                Ok(mut listener) => {
                    if listener.recv().await.is_none() {
                        std::future::pending::<()>().await;
                    }
                }
                Err(error) => {
                    tracing::warn!(%error, request = $name, "no handler for a stop request");
                    std::future::pending::<()>().await;
                }
            }
            $name
        }
    };
}

#[cfg(unix)]
async fn system() -> &'static str {
    use tokio::signal::unix::{signal, SignalKind};
    let hangup = async {
        // `nohup` starts a program that must continue without its terminal.
        if hangup_ignored() {
            std::future::pending::<()>().await;
        }
        request!(signal(SignalKind::hangup()), "SIGHUP").await
    };
    tokio::select! {
        name = request!(signal(SignalKind::terminate()), "SIGTERM") => name,
        name = hangup => name,
    }
}

/// `true`: the parent process set `SIGHUP` to "ignore". A handler would
/// replace this.
#[cfg(target_os = "linux")]
fn hangup_ignored() -> bool {
    // SAFETY: an all-zero `sigaction` is a valid value. With a null new
    // action, `sigaction` only writes the current action into `current`.
    unsafe {
        let mut current: libc::sigaction = std::mem::zeroed();
        libc::sigaction(libc::SIGHUP, std::ptr::null(), &raw mut current) == 0
            && current.sa_sigaction == libc::SIG_IGN
    }
}

#[cfg(all(unix, not(target_os = "linux")))]
fn hangup_ignored() -> bool {
    false
}

#[cfg(windows)]
async fn system() -> &'static str {
    use tokio::signal::windows::{ctrl_break, ctrl_close, ctrl_logoff, ctrl_shutdown};
    tokio::select! {
        name = request!(ctrl_break(), "Ctrl-Break") => name,
        name = request!(ctrl_close(), "console window closed") => name,
        name = request!(ctrl_logoff(), "logout") => name,
        name = request!(ctrl_shutdown(), "shutdown of the computer") => name,
    }
}
