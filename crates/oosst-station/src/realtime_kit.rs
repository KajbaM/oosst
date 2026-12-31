//! Priorities from the desktop (NFR-PERF-011, docs/14 §3).
//!
//! A user of a Linux desktop has no right to raise the priority of a
//! thread. RealtimeKit is the service of the desktop that does it for this
//! user: the sound system uses it. The station asks for nice −10 and not for
//! a real-time policy: with that policy, the kernel stops a program whose
//! thread computes longer than 200 ms.
//!
//! The real-time thread does not wait for the answer (A4). One task asks for
//! all threads.

use std::collections::VecDeque;
use std::future::Future;
use std::path::PathBuf;
use std::sync::OnceLock;
use std::time::Duration;
use tokio::sync::mpsc;
use tokio::time::{sleep_until, timeout, Instant};

const NAME: &str = "org.freedesktop.RealtimeKit1";
const PATH: &str = "/org/freedesktop/RealtimeKit1";
const ANSWER: Duration = Duration::from_secs(5);

/// RealtimeKit answers 25 requests in 20 s for all programs of a user. The
/// camera threads start again each second while the camera is lost, so the
/// station leaves most of them for the other programs.
const MAX_REQUESTS: usize = 10;
const PERIOD: Duration = Duration::from_secs(20);
/// Threads that wait for their request.
const QUEUE: usize = 32;

/// A thread that needs the priority.
pub struct Request {
    thread: libc::pid_t,
    name: String,
    /// Runs when the thread has its priority.
    raised: Box<dyn FnOnce() + Send>,
}

static REQUESTS: OnceLock<mpsc::Sender<Request>> = OnceLock::new();

/// Starts the task that asks RealtimeKit. Before this call, [`ask`] gives
/// false.
pub fn start() {
    let (sender, requests) = mpsc::channel(QUEUE);
    if REQUESTS.set(sender).is_ok() {
        tokio::spawn(serve(requests, PERIOD, is_alive, high_priority));
    }
}

/// Asks for the priority of the current thread. False when no task takes the
/// request.
pub fn ask(raised: impl FnOnce() + Send + 'static) -> bool {
    // SAFETY: the call has no parameter and always succeeds.
    let thread = unsafe { libc::gettid() };
    ask_for(thread, std::thread::current().name().unwrap_or(""), raised)
}

/// As [`ask`], for the thread with the id `thread` of this program.
pub fn ask_for(thread: libc::pid_t, name: &str, raised: impl FnOnce() + Send + 'static) -> bool {
    let Some(requests) = REQUESTS.get() else {
        return false;
    };
    let request = Request {
        thread,
        name: name.to_owned(),
        raised: Box::new(raised),
    };
    requests.try_send(request).is_ok()
}

/// Gives the requests to RealtimeKit, at most [`MAX_REQUESTS`] in each
/// `period`. A thread that ended before its turn uses no request.
async fn serve<F: Future<Output = Result<(), String>>>(
    mut requests: mpsc::Receiver<Request>,
    period: Duration,
    is_alive: impl Fn(libc::pid_t) -> bool,
    high_priority: impl Fn(libc::pid_t) -> F,
) {
    let mut sent = VecDeque::with_capacity(MAX_REQUESTS);
    while let Some(request) = requests.recv().await {
        if !is_alive(request.thread) {
            continue;
        }
        if sent.len() == MAX_REQUESTS {
            if let Some(oldest) = sent.pop_front() {
                sleep_until(oldest + period).await;
            }
            if !is_alive(request.thread) {
                continue;
            }
        }
        sent.push_back(Instant::now());
        match high_priority(request.thread).await {
            Ok(()) => {
                tracing::debug!(
                    thread = request.name,
                    "RealtimeKit raised the thread priority"
                );
                (request.raised)();
            }
            // The thread can end during the request.
            Err(error) if is_alive(request.thread) => {
                super::thread_priority::refused(&request.name, &error);
            }
            Err(_) => {}
        }
    }
}

fn is_alive(thread: libc::pid_t) -> bool {
    PathBuf::from(format!("/proc/self/task/{thread}")).exists()
}

async fn high_priority(thread: libc::pid_t) -> Result<(), String> {
    let request = async {
        let connection = zbus::Connection::system().await?;
        make_high_priority(&connection, thread).await
    };
    timeout(ANSWER, request)
        .await
        .map_err(|_| "RealtimeKit did not answer".to_owned())?
        .map_err(|error| error.to_string())
}

/// Nice −10, as the station sets it when it has the right.
async fn make_high_priority(
    connection: &zbus::Connection,
    thread: libc::pid_t,
) -> zbus::Result<()> {
    let thread = u64::try_from(thread).unwrap_or(0);
    let body = (thread, super::thread_priority::NICE);
    connection
        .call_method(
            Some(NAME),
            PATH,
            Some(NAME),
            "MakeThreadHighPriority",
            &body,
        )
        .await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{Arc, Mutex};

    fn request(thread: libc::pid_t, raised: &Arc<Mutex<Vec<libc::pid_t>>>) -> Request {
        let raised = Arc::clone(raised);
        Request {
            thread,
            name: "test-thread".to_owned(),
            raised: Box::new(move || raised.lock().expect("raised").push(thread)),
        }
    }

    /// NFR-PERF-011: a camera that is lost starts its threads each second.
    /// The other programs of the user keep most of the requests.
    #[tokio::test]
    async fn nfr_perf_011_the_station_leaves_requests_for_other_programs() {
        let (sender, requests) = mpsc::channel(QUEUE);
        let raised = Arc::default();
        let times = Arc::new(Mutex::new(Vec::new()));
        let start = Instant::now();
        // The threads with an odd number ended before their turn.
        for thread in 0..24 {
            assert!(sender.try_send(request(thread, &raised)).is_ok());
        }
        drop(sender);
        let ask = |_| {
            times.lock().expect("times").push(start.elapsed());
            async { Ok(()) }
        };
        let period = Duration::from_secs(2);
        serve(requests, period, |thread| thread % 2 == 0, ask).await;
        let expected: Vec<_> = (0..24).step_by(2).collect();
        assert_eq!(*raised.lock().expect("raised"), expected);
        let times = times.lock().expect("times");
        assert!(times[..MAX_REQUESTS].iter().all(|time| *time < period));
        assert!(times[MAX_REQUESTS..].iter().all(|time| *time >= period));
    }

    #[tokio::test]
    async fn nfr_perf_011_a_refused_thread_is_not_raised() {
        let (sender, requests) = mpsc::channel(QUEUE);
        let raised = Arc::default();
        assert!(sender.try_send(request(1, &raised)).is_ok());
        drop(sender);
        serve(
            requests,
            PERIOD,
            |_| true,
            |_| async { Err("no service".to_owned()) },
        )
        .await;
        assert!(raised.lock().expect("raised").is_empty());
    }

    #[test]
    fn nfr_perf_011_only_a_thread_of_this_program_is_alive() {
        // SAFETY: the call has no parameter and always succeeds.
        assert!(is_alive(unsafe { libc::gettid() }));
        assert!(!is_alive(1));
    }

    /// The service of the test.
    // The macro of `zbus` uses a `HashMap`. No output has its order (A15).
    #[allow(clippy::disallowed_types)]
    mod service {
        use std::sync::{Arc, Mutex};

        #[derive(Default)]
        pub struct Kit(pub Arc<Mutex<Vec<(u64, i32)>>>);

        #[zbus::interface(name = "org.freedesktop.RealtimeKit1")]
        impl Kit {
            fn make_thread_high_priority(&self, thread: u64, priority: i32) {
                self.0.lock().expect("calls").push((thread, priority));
            }
        }
    }

    /// The call has the form of the service: the thread as a 64-bit number,
    /// and the nice value. The test uses no service of the computer.
    #[tokio::test]
    async fn nfr_perf_011_the_service_gets_the_thread_and_the_nice_value() {
        let (station, desktop) = std::os::unix::net::UnixStream::pair().expect("sockets");
        let kit = service::Kit::default();
        let calls = Arc::clone(&kit.0);
        let desktop = zbus::connection::Builder::unix_stream(desktop)
            .server(zbus::Guid::generate())
            .p2p()
            .serve_at(PATH, kit)
            .build();
        let station = zbus::connection::Builder::unix_stream(station)
            .p2p()
            .build();
        let (desktop, station) = tokio::join!(desktop, station);
        let _desktop = desktop.expect("desktop");
        make_high_priority(&station.expect("station"), 4711)
            .await
            .expect("accepted");
        assert_eq!(*calls.lock().expect("calls"), [(4711, -10)]);
    }
}
