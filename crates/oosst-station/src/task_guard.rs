//! The guard of the background tasks (NFR-REL-021, docs/14 §10).
//!
//! A panic ends only its own task, so without a guard the station looks
//! alive, but it takes no samples and no shots. The guard starts such a task
//! again, counts it and tells the user (A10). The session actor owns the
//! state of the session, so it cannot start again. Without it, the station
//! stops with an error, and the library has the session.

use crate::{diagnostics::StationStats, Command, ServerEvent};
use serde_json::json;
use std::{
    future::Future,
    sync::{atomic::Ordering, Arc},
    time::Duration,
};
use tokio::{
    sync::{broadcast, mpsc},
    task::JoinHandle,
    time,
};

/// The time before a task starts again. A defect that comes back at once
/// must not use all the processor time.
const RESTART_DELAY: Duration = Duration::from_secs(1);

/// Starts background tasks again after a defect.
#[derive(Clone)]
pub struct TaskGuard {
    /// Closed when the session actor stopped: the station ends then.
    commands: mpsc::Sender<Command>,
    events: broadcast::Sender<ServerEvent>,
    stats: Arc<StationStats>,
    delay: Duration,
}

impl TaskGuard {
    pub fn new(
        commands: mpsc::Sender<Command>,
        events: broadcast::Sender<ServerEvent>,
        stats: Arc<StationStats>,
    ) -> Self {
        Self {
            commands,
            events,
            stats,
            delay: RESTART_DELAY,
        }
    }

    /// Runs `task` until it ends without a panic.
    pub fn run<F, T>(&self, name: &'static str, task: F)
    where
        F: Fn() -> T + Send + 'static,
        T: Future<Output = ()> + Send + 'static,
    {
        drop(self.start(name, false, task));
    }

    /// Runs `task` while the session actor runs, also after an end without
    /// a panic.
    pub fn run_always<F, T>(&self, name: &'static str, task: F)
    where
        F: Fn() -> T + Send + 'static,
        T: Future<Output = ()> + Send + 'static,
    {
        drop(self.start(name, true, task));
    }

    fn start<F, T>(&self, name: &'static str, always: bool, task: F) -> JoinHandle<()>
    where
        F: Fn() -> T + Send + 'static,
        T: Future<Output = ()> + Send + 'static,
    {
        let guard = self.clone();
        tokio::spawn(async move {
            loop {
                let again = match tokio::spawn(task()).await {
                    Ok(()) => always,
                    // The other cause is the end of the runtime.
                    Err(error) => error.is_panic(),
                };
                if !again || guard.commands.is_closed() {
                    return;
                }
                guard.report(name);
                time::sleep(guard.delay).await;
            }
        })
    }

    /// The panic hook wrote the reason to the log.
    fn report(&self, name: &'static str) {
        self.stats.task_restarts.fetch_add(1, Ordering::Relaxed);
        tracing::error!(task = name, "a background task stopped; it starts again");
        let message = format!(
            "An internal error stopped a part of the station ({name}). \
             It starts again. The log has the reason."
        );
        // No receiver only means that no page is open.
        let _ = self.events.send(ServerEvent {
            kind: "error",
            ch: "state",
            seq: 0,
            t_us: 0,
            data: json!({ "message": message }),
            audience: crate::access::Class::Public,
            text: None,
            frame: None,
            session_id: None,
        });
    }
}

/// Waits for the end of the session actor. It ends before a stop request
/// only after a defect.
pub async fn actor_end(actor: JoinHandle<()>) -> anyhow::Error {
    let reason = match actor.await {
        Ok(()) => "without a reason",
        Err(_) => "after an internal error",
    };
    anyhow::anyhow!(
        "The session part of the station stopped {reason}, so the station stops. \
         The library has the session up to the last save. Start OOSST again. \
         The log has the reason."
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicU64;

    struct Rig {
        guard: TaskGuard,
        actor: Option<mpsc::Receiver<Command>>,
        events: broadcast::Receiver<ServerEvent>,
        runs: Arc<AtomicU64>,
    }

    fn rig() -> Rig {
        let (commands, actor) = mpsc::channel(1);
        let (sender, events) = broadcast::channel(16);
        let mut guard = TaskGuard::new(commands, sender, Arc::new(StationStats::new()));
        guard.delay = Duration::from_millis(1);
        Rig {
            guard,
            actor: Some(actor),
            events,
            runs: Arc::default(),
        }
    }

    impl Rig {
        /// The task counts its runs and calls `work` with the number.
        fn start(&self, always: bool, work: fn(u64)) -> JoinHandle<()> {
            let runs = Arc::clone(&self.runs);
            self.guard.start("test", always, move || {
                let run = runs.fetch_add(1, Ordering::Relaxed);
                async move { work(run) }
            })
        }

        fn restarts(&self) -> u64 {
            self.guard.stats.task_restarts.load(Ordering::Relaxed)
        }
    }

    #[tokio::test]
    async fn nfr_rel_021_a_task_starts_again_after_a_panic() {
        let mut rig = rig();
        let task = rig.start(false, |run| assert!(run >= 2, "a defect"));
        time::timeout(Duration::from_secs(5), task)
            .await
            .expect("the task ends")
            .expect("guard");
        assert_eq!(rig.runs.load(Ordering::Relaxed), 3);
        assert_eq!(rig.restarts(), 2);
        let event = rig.events.try_recv().expect("message");
        assert_eq!((event.kind, event.ch), ("error", "state"));
        let message = event.data["message"].as_str().expect("text");
        assert!(message.contains("(test)"), "{message}");
    }

    #[tokio::test]
    async fn nfr_rel_021_the_input_loop_runs_until_the_actor_stops() {
        let mut rig = rig();
        let task = rig.start(true, |_| ());
        time::timeout(Duration::from_secs(5), async {
            while rig.restarts() < 3 {
                time::sleep(Duration::from_millis(1)).await;
            }
        })
        .await
        .expect("the task starts again");
        drop(rig.actor.take());
        time::timeout(Duration::from_secs(5), task)
            .await
            .expect("the guard ends with the actor")
            .expect("guard");
    }

    #[tokio::test]
    async fn nfr_rel_021_the_end_of_the_actor_stops_the_station() {
        let defect = tokio::spawn(async { panic!("a defect") });
        let error = actor_end(defect).await.to_string();
        assert!(error.contains("after an internal error"), "{error}");
        assert!(error.contains("Start OOSST again"), "{error}");
    }
}
