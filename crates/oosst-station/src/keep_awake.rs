//! The computer stays awake during a session (NFR-REL-019, docs/14 §10).
//!
//! A shooter does not use the keyboard or the mouse for a long time. A
//! laptop with its usual power settings then goes to sleep in the middle of
//! the session: the camera and the microphone stop. So the station asks the
//! operating system to stay awake while a session runs. The user can still
//! close the lid or select "Sleep".
//!
//! The request stays for [`AFTER`] when the session has a pause or ends. The
//! last key can be an hour ago, so the computer would go to sleep at once.
//!
//! - Linux: `Inhibit` of `org.freedesktop.ScreenSaver` on the D-Bus session
//!   bus, as a browser does it for a video. A computer without a desktop has
//!   no such service and does not go to sleep by itself.
//! - Windows: `SetThreadExecutionState`.
//!
//! The operating system removes the request when the station ends, also
//! after a crash.

use crate::{hub::Hub, tray::SessionStatus};
use std::{
    future::Future,
    time::{Duration, Instant},
};
use tokio::time::{self, MissedTickBehavior};

/// Interval of the check of the session status. It is short compared with
/// the shortest sleep time of an operating system (1 minute).
const CHECK: Duration = Duration::from_secs(2);

/// The computer stays awake for this time after a session ran.
const AFTER: Duration = Duration::from_secs(600);

/// True while a session runs and for [`AFTER`] after it. `last` is the time
/// of the last check with a running session.
fn stay_awake(running: bool, now: Instant, last: &mut Option<Instant>) -> bool {
    if running {
        *last = Some(now);
    }
    last.is_some_and(|last| now.saturating_duration_since(last) < AFTER)
}

/// Follows the status of the session until the station stops.
pub async fn run(hub: Hub) {
    let mut session = SessionStatus::default();
    let mut request = Request::default();
    let mut last = None;
    let mut ran = false;
    let mut ticker = time::interval(CHECK);
    ticker.set_missed_tick_behavior(MissedTickBehavior::Skip);
    loop {
        ticker.tick().await;
        let running = session.read(&hub) == "running";
        if running && !ran {
            request.ask_again();
        }
        ran = running;
        let awake = stay_awake(running, Instant::now(), &mut last);
        request.follow(awake, platform::ask).await;
    }
}

/// The request to the operating system.
#[derive(Default)]
enum Request<T> {
    /// The computer can go to sleep.
    #[default]
    None,
    /// The computer stays awake until the drop of the value.
    Held(#[allow(dead_code)] T),
    /// The operating system refused the request.
    Refused,
}

impl<T> Request<T> {
    /// A session starts or continues: a former refusal does not count. The
    /// desktop can be ready now.
    fn ask_again(&mut self) {
        if matches!(self, Self::Refused) {
            *self = Self::None;
        }
    }

    /// Asks one time when `awake` becomes true, and ends the request when it
    /// becomes false. A refusal is not an error of the session (A10: the log
    /// has it).
    async fn follow<F: Future<Output = Result<T, String>>>(
        &mut self,
        awake: bool,
        ask: impl FnOnce() -> F,
    ) {
        *self = match (awake, &self) {
            (true, Self::None) => match ask().await {
                Ok(held) => {
                    tracing::info!("the computer stays awake during the session");
                    Self::Held(held)
                }
                Err(error) => {
                    tracing::info!(%error, "the computer can go to sleep during the session");
                    Self::Refused
                }
            },
            (false, Self::Held(_) | Self::Refused) => Self::None,
            _ => return,
        };
    }
}

#[cfg(target_os = "linux")]
mod platform {
    use std::time::Duration;

    const NAME: &str = "org.freedesktop.ScreenSaver";
    const PATH: &str = "/org/freedesktop/ScreenSaver";
    const ANSWER: Duration = Duration::from_secs(5);

    /// The desktop ends the request when this connection closes.
    pub type Held = zbus::Connection;

    pub async fn ask() -> Result<Held, String> {
        let connection = tokio::time::timeout(ANSWER, zbus::Connection::session())
            .await
            .map_err(|_| "the desktop did not answer".to_owned())?
            .map_err(|error| error.to_string())?;
        inhibit(connection).await
    }

    pub(super) async fn inhibit(connection: zbus::Connection) -> Result<Held, String> {
        let body = ("OOSST", "A training session runs");
        let call = connection.call_method(Some(NAME), PATH, Some(NAME), "Inhibit", &body);
        tokio::time::timeout(ANSWER, call)
            .await
            .map_err(|_| "the desktop did not answer".to_owned())?
            .map_err(|error| error.to_string())?;
        Ok(connection)
    }
}

#[cfg(windows)]
mod platform {
    use std::sync::mpsc;
    use windows_sys::Win32::System::Power::{
        SetThreadExecutionState, ES_CONTINUOUS, ES_DISPLAY_REQUIRED, ES_SYSTEM_REQUIRED,
    };

    /// The request belongs to a thread. The thread ends when this sender
    /// drops, and Windows then removes the request.
    pub type Held = mpsc::Sender<()>;

    pub async fn ask() -> Result<Held, String> {
        let (sender, end) = mpsc::channel::<()>();
        let (answer, result) = tokio::sync::oneshot::channel();
        std::thread::Builder::new()
            .name("keep-awake".to_owned())
            .spawn(move || {
                // SAFETY: the function only takes flags.
                let former = unsafe {
                    SetThreadExecutionState(
                        ES_CONTINUOUS | ES_SYSTEM_REQUIRED | ES_DISPLAY_REQUIRED,
                    )
                };
                let accepted = former != 0;
                if answer.send(accepted).is_ok() && accepted {
                    // Waits until the sender drops.
                    let _ = end.recv();
                }
            })
            .map_err(|error| error.to_string())?;
        match result.await {
            Ok(true) => Ok(sender),
            _ => Err("Windows refused the request".to_owned()),
        }
    }
}

#[cfg(not(any(target_os = "linux", windows)))]
mod platform {
    pub type Held = ();

    pub async fn ask() -> Result<Held, String> {
        Err("no support on this platform".to_owned())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{
        atomic::{AtomicUsize, Ordering},
        Arc,
    };

    /// NFR-REL-019 "Pause and end": the computer does not go to sleep at once
    /// after a session.
    #[test]
    fn nfr_rel_019_the_computer_stays_awake_for_10_minutes_after_a_session() {
        let start = Instant::now();
        let mut last = None;
        // (time in s, session runs, the computer stays awake)
        for (at, running, awake) in [
            (0, false, false),
            (10, true, true),
            (4_000, true, true),
            (4_002, false, true),
            (4_598, false, true),
            (4_600, false, false),
            (4_700, true, true),
        ] {
            let now = start + Duration::from_secs(at);
            assert_eq!(stay_awake(running, now, &mut last), awake, "{at} s");
        }
    }

    /// NFR-REL-019 "Refused request": one request until the computer can go
    /// to sleep again.
    #[tokio::test]
    async fn nfr_rel_019_the_request_follows_the_session() {
        let asked = AtomicUsize::new(0);
        let token = Arc::new(());
        let ask = |accept: bool| {
            asked.fetch_add(1, Ordering::Relaxed);
            let held = Arc::clone(&token);
            async move { accept.then_some(held).ok_or_else(|| "refused".to_owned()) }
        };
        let mut request = Request::default();
        // (stay awake, answer, requests until now, the request is held)
        for (wanted, accept, count, held) in [
            (false, true, 0, false),
            (true, true, 1, true),
            (true, true, 1, true),
            (false, true, 1, false),
            (true, false, 2, false),
            (true, true, 2, false),
            (false, true, 2, false),
            (true, true, 3, true),
        ] {
            request.follow(wanted, || ask(accept)).await;
            assert_eq!(asked.load(Ordering::Relaxed), count);
            assert_eq!(Arc::strong_count(&token) > 1, held, "request {count}");
        }
        // A new session in the 10 minutes after a refusal asks again. An
        // accepted request stays.
        request.follow(false, || ask(false)).await;
        for (accept, count) in [(false, 4), (true, 5), (true, 5)] {
            request.ask_again();
            request.follow(true, || ask(accept)).await;
            assert_eq!(asked.load(Ordering::Relaxed), count);
        }
        drop(request);
        assert_eq!(Arc::strong_count(&token), 1);
    }

    /// The desktop service of the test.
    #[cfg(target_os = "linux")]
    // The macro of `zbus` uses a `HashMap`. No output has its order (A15).
    #[allow(clippy::disallowed_types)]
    mod desktop {
        use std::sync::{Arc, Mutex};

        #[derive(Default)]
        pub struct Desktop(pub Arc<Mutex<Vec<(String, String)>>>);

        #[zbus::interface(name = "org.freedesktop.ScreenSaver")]
        impl Desktop {
            fn inhibit(&self, application: String, reason: String) -> u32 {
                self.0.lock().expect("calls").push((application, reason));
                7
            }
        }
    }

    /// The call has the form of the desktop specification: two texts, and a
    /// number as the answer. The test uses no desktop.
    #[cfg(target_os = "linux")]
    #[tokio::test]
    async fn nfr_rel_019_the_desktop_gets_the_request() {
        let (station, desktop) = tokio::net::UnixStream::pair().expect("sockets");
        let service = desktop::Desktop::default();
        let calls = Arc::clone(&service.0);
        let desktop = zbus::connection::Builder::unix_stream(desktop)
            .server(zbus::Guid::generate())
            .expect("guid")
            .p2p()
            .serve_at("/org/freedesktop/ScreenSaver", service)
            .expect("service")
            .build();
        let station = zbus::connection::Builder::unix_stream(station)
            .p2p()
            .build();
        let (desktop, station) = tokio::join!(desktop, station);
        let _desktop = desktop.expect("desktop");
        let _held = platform::inhibit(station.expect("station"))
            .await
            .expect("accepted");
        let calls = calls.lock().expect("calls").clone();
        assert_eq!(
            calls,
            [("OOSST".to_owned(), "A training session runs".to_owned())]
        );
    }

    #[cfg(windows)]
    #[tokio::test]
    async fn nfr_rel_019_windows_accepts_the_request() {
        drop(platform::ask().await.expect("accepted"));
    }
}
