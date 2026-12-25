//! FR-SEN-001, FR-SEN-004: the sensor batches in the session actor.

use super::tests::spec;
use super::*;
use crate::sensors::tests::{force, idle, rig, selection, wait_until, Rig};
use crate::session_api::default_target;
use oosst_core::stream::StreamKind;
use std::sync::Mutex;

/// An actor with one connected sensor. `ask` makes the sensor send one
/// frame of 10 samples, or lose 7 samples and then send the frame.
struct Bench {
    actor: Actor,
    rig: Rig,
    ask: std::sync::mpsc::Sender<bool>,
    events: broadcast::Receiver<ServerEvent>,
}

fn bench() -> Bench {
    let (ask, asked) = std::sync::mpsc::channel::<bool>();
    let asked = Mutex::new(asked);
    let rig = rig(&["a"], StreamKind::TriggerForce, move |_, _, sink| {
        sink.without_device_time();
        let asked = asked.lock().expect("requests");
        while let Ok(lose) = asked.recv() {
            if lose {
                sink.lost(0, 7);
            }
            let at = Instant::now();
            let end_us = sink.time_us(at);
            sink.push(0, force((0..10).map(|k| end_us - 9 + k), 2.0), at);
        }
        idle(sink)
    });
    rig.sensors.select("a", selection("a"));
    rig.sensors.enable(true);
    wait_until("the open", || !rig.sensors.streams().is_empty());
    let (sender, events) = broadcast::channel(4096);
    let mut actor = Actor::new(sender);
    actor.recording = true;
    actor.sensors = Some(Arc::clone(&rig.sensors));
    Bench {
        actor,
        rig,
        ask,
        events,
    }
}

impl Bench {
    fn frame(&self, lose: bool) {
        self.ask.send(lose).expect("sensor");
        wait_until("the batch", || self.rig.sensors.streams()[0].waiting() == 1);
    }

    /// (samples, lost before) of the batches that wait for the writer.
    fn waiting(&self) -> Vec<(usize, u64)> {
        let rows = &self.actor.pending_streams.sensors;
        rows.iter()
            .map(|row| (row.batch.samples.len(), row.lost_before))
            .collect()
    }
}

/// FR-SEN-004: only a session that records keeps the samples. A pause and
/// the end first take the samples that came before them. A loss shows
/// before the batch that comes after it, and a pause is not a loss.
#[test]
fn fr_sen_004_a_session_takes_each_batch_and_its_loss() {
    let mut bench = bench();
    bench.frame(false);
    bench.actor.tick();
    assert_eq!(bench.waiting(), []);
    bench
        .actor
        .new_session(spec("sensors", &default_target(), "camera"))
        .expect("session");
    bench.frame(false);
    bench.actor.tick();
    assert_eq!(bench.waiting(), [(10, 0)]);
    assert!(bench.actor.periodic_save_due());
    bench.frame(true);
    let pause = bench.actor.action("session.pause", &Value::Null);
    pause.expect("paused");
    assert_eq!(bench.waiting(), [(10, 0), (10, 7)]);
    bench.frame(false);
    bench.actor.tick();
    assert_eq!(bench.waiting().len(), 2);
    bench
        .actor
        .action("session.resume", &Value::Null)
        .expect("resumed");
    bench.frame(false);
    bench
        .actor
        .action("session.end", &Value::Null)
        .expect("ended");
    assert_eq!(bench.waiting(), [(10, 0), (10, 7), (10, 0)]);
    // The times are session times after the offset.
    let row = &bench.actor.pending_streams.sensors[0];
    let (first, _) = row.batch.samples.span().expect("samples");
    let t_us = first - row.offset_us;
    assert!((0..60_000_000).contains(&t_us), "{t_us}");
}

/// FR-SEN-001, FR-SEN-002: without a sensor, the tick adds nothing.
#[test]
fn fr_sen_002_a_session_without_a_sensor_has_no_new_work() {
    let (events, mut receiver) = broadcast::channel(4096);
    let mut actor = Actor::new(events);
    actor.recording = true;
    actor.sensors = Some(Arc::default());
    actor
        .new_session(spec("plain", &default_target(), "camera"))
        .expect("session");
    actor.tick();
    assert!(actor.pending_streams.sensors.is_empty());
    while let Ok(event) = receiver.try_recv() {
        assert!(event.frame.is_none(), "{}", event.ch);
    }
}

/// FR-SEN-005: the clients see a sensor from the start of the session clock
/// on, also in a pause. A frame has the loss before it.
#[test]
fn fr_sen_005_the_actor_sends_the_live_frames() {
    let mut bench = bench();
    bench.frame(false);
    bench.actor.tick();
    let frames = |bench: &mut Bench| -> Vec<ServerEvent> {
        std::iter::from_fn(|| bench.events.try_recv().ok())
            .filter(|event| event.frame.is_some())
            .collect()
    };
    // Without a session there is no time for a frame.
    assert!(frames(&mut bench).is_empty());
    bench
        .actor
        .new_session(spec("live", &default_target(), "camera"))
        .expect("session");
    Arc::make_mut(&mut bench.actor.settings).sensors.live_max_hz = 200;
    for lose in [false, true] {
        // The stream has 1000 Hz: an interval of 5 ms ends with a later one.
        std::thread::sleep(Duration::from_millis(6));
        bench.frame(lose);
        bench.actor.tick();
    }
    bench
        .actor
        .action("session.pause", &Value::Null)
        .expect("paused");
    std::thread::sleep(Duration::from_millis(6));
    bench.frame(false);
    bench.actor.tick();
    let frames = frames(&mut bench);
    assert_eq!(frames.len(), 2);
    let bytes = frames[0].frame.as_deref().expect("frame");
    assert_eq!((frames[0].ch, bytes[0]), ("sensor.trigger.force.v1", 0x15));
    let lost: Vec<u8> = frames
        .iter()
        .map(|event| event.frame.as_deref().expect("frame")[16])
        .collect();
    assert_eq!(lost, [7, 0]);
}
