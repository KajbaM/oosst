//! A sleep of the computer during a session (NFR-REL-020, docs/14 §10).

use super::tests::spec;
use super::tests_phase_end::{timed_phases, PRECISION};
use super::*;
use crate::sleep_clock::SleepClock;
use oosst_core::session::Command as EngineCommand;
use std::sync::atomic::{AtomicU64, Ordering};

const SLEEP: Duration = Duration::from_secs(60);

struct Rig {
    actor: Actor,
    events: broadcast::Receiver<ServerEvent>,
    /// All sleeps of the computer, s.
    slept_s: Arc<AtomicU64>,
}

impl Rig {
    /// A session with one timed phase of 4 s, 1 s after its start.
    fn new() -> Self {
        let (sender, events) = broadcast::channel(1 << 10);
        let mut actor = Actor::new(sender);
        let slept_s = Arc::new(AtomicU64::new(0));
        let read = Arc::clone(&slept_s);
        actor.sleep_clock =
            SleepClock::new(move || Some(Duration::from_secs(read.load(Ordering::Relaxed))));
        let mut spec = spec("sleep", PRECISION, "camera");
        spec.preset = Some(Box::new(timed_phases(&[PRECISION])));
        actor.new_session(spec).expect("session");
        let mut rig = Self {
            actor,
            events,
            slept_s,
        };
        rig.pass(Duration::from_secs(1));
        rig.actor.refresh_clock();
        assert_eq!(rig.status(), "running");
        rig.messages();
        rig
    }

    /// The session clock goes on by `time`.
    fn pass(&mut self, time: Duration) {
        let origin = self.actor.clock_origin.expect("session clock");
        self.actor.clock_origin = Some(origin.checked_sub(time).expect("uptime"));
    }

    /// The computer sleeps. On Windows, the session clock goes on.
    fn sleep(&mut self, clock_goes_on: bool) {
        self.slept_s.fetch_add(SLEEP.as_secs(), Ordering::Relaxed);
        if clock_goes_on {
            self.pass(SLEEP);
        }
        self.actor.refresh_clock();
        self.actor.sync_snapshot();
    }

    fn status(&mut self) -> String {
        self.actor.sync_snapshot();
        self.actor.snapshot.status.clone()
    }

    fn messages(&mut self) -> Vec<String> {
        std::iter::from_fn(|| self.events.try_recv().ok())
            .filter(|event| event.kind == "error")
            .map(|event| event.data["message"].as_str().unwrap_or("").to_owned())
            .collect()
    }
}

/// NFR-REL-020: the session pauses at the last moment before the sleep, so
/// a timed phase keeps its time, and it continues after a resume.
#[test]
fn nfr_rel_020_a_sleep_pauses_the_session_and_keeps_the_time_of_the_phase() {
    for clock_goes_on in [true, false] {
        let mut rig = Rig::new();
        rig.sleep(clock_goes_on);
        assert_eq!(rig.status(), "paused", "{clock_goes_on}");
        let messages = rig.messages();
        assert_eq!(messages.len(), 1, "{messages:?}");
        assert!(messages[0].starts_with("The computer went to sleep"));

        rig.actor
            .apply_command(EngineCommand::Resume)
            .expect("resume");
        rig.pass(Duration::from_secs(1));
        rig.actor.refresh_clock();
        assert_eq!(rig.status(), "running", "{clock_goes_on}");
        // 1 s before the sleep and 1 s after the resume. The test itself
        // needs less than 1 s.
        let elapsed = rig.actor.snapshot.elapsed_us;
        assert!((2_000_000..3_000_000).contains(&elapsed), "{elapsed}");
        assert!(rig.messages().is_empty());
        rig.pass(Duration::from_secs(3));
        rig.actor.refresh_clock();
        assert_eq!(rig.status(), "ended", "{clock_goes_on}");
    }
}

/// NFR-REL-020: a sleep during a pause or after the end changes nothing.
#[test]
fn nfr_rel_020_a_sleep_without_a_running_session_changes_nothing() {
    let mut rig = Rig::new();
    rig.actor
        .apply_command(EngineCommand::Pause)
        .expect("pause");
    rig.sleep(true);
    assert_eq!(rig.status(), "paused");
    rig.actor.apply_command(EngineCommand::End).expect("end");
    rig.sleep(true);
    assert_eq!(rig.status(), "ended");
    assert!(rig.messages().is_empty());
}
