//! One `aim.v1` record for each processed camera frame (A9, FR-DATA-003,
//! docs/16 §5.3): the traces keep their samples, and the other frames are
//! stored with their flags.

use super::tests_flush::library;
use super::*;
use oosst_core::vision::flags;

const FRAME_US: i64 = 10_000;

/// What the camera sees in one frame.
#[derive(Clone, Copy, PartialEq)]
enum Seen {
    /// A valid sample at this x.
    At(f64),
    /// A detection that failed the jump gate.
    Jump,
    /// No target in the image.
    Nothing,
}

/// The camera frame `seq`, `seq` × 10 ms after the session origin.
fn frame(origin: Instant, seq: u64, seen: Seen) -> camera::CameraSample {
    let mut sample = camera::valid_test_sample(seq, 48.0, 48.0, 20.0);
    match seen {
        Seen::At(_) => {}
        Seen::Jump => sample.flags = flags::REJECTED | flags::REJ_JUMP,
        Seen::Nothing => {
            sample.flags = flags::REJECTED | flags::REJ_NO_CANDIDATE;
            (sample.u_px, sample.v_px, sample.r_px) = (f32::NAN, f32::NAN, f32::NAN);
            (sample.conf, sample.methods) = (0, 0);
        }
    }
    camera::CameraSample {
        at: origin + Duration::from_micros(seq * FRAME_US.unsigned_abs()),
        vision_end: None,
        sample,
        aim: match seen {
            Seen::At(x_mm) => Some(oosst_core::AimPosition { x_mm, y_mm: 0.0 }),
            _ => None,
        },
        interpolated_join: false,
        provisional: false,
        raw_frame: None,
        unscaled: None,
    }
}

/// The camera runs before the session starts. The last frames from before
/// the start arrive after the start. They had the session time 0, so they
/// were in the trace, and the writer refused the rejected ones as frames out
/// of time order.
#[test]
fn fr_data_003_a_frame_from_before_the_start_is_not_in_the_session() {
    let (events, mut received) = broadcast::channel(1 << 10);
    let mut actor = Actor::new(events);
    actor.recording = true;
    let target = crate::session_api::default_target();
    actor
        .new_session(super::tests::spec("before", &target, "camera"))
        .expect("session");
    let origin = actor.clock_origin.expect("session clock");
    while received.try_recv().is_ok() {}
    for (seq, before_us) in [(1, 25_000), (2, 15_000), (3, 5_000), (4, 1)] {
        let seen = if seq == 2 {
            Seen::Nothing
        } else {
            Seen::At(3.0)
        };
        let mut early = frame(origin, seq, seen);
        early.at = origin
            .checked_sub(Duration::from_micros(before_us))
            .expect("instant");
        actor.camera_sample(early);
    }
    assert!(actor.recorded_points.is_empty() && actor.recorded_frames.is_empty());
    assert!(actor.trace_gate.is_empty());
    assert!(received.try_recv().is_err(), "no message");
    // The first frame of the session.
    actor.camera_sample(frame(origin, 0, Seen::At(1.0)));
    assert_eq!(actor.recorded_points.len(), 1);
    assert_eq!(actor.recorded_points[0].point.t_us, 0);
}

/// FR-DATA-003 "One record for each processed frame".
#[tokio::test]
async fn fr_data_003_each_processed_frame_has_one_aim_record() {
    let path = library("frames");
    let (store, writer) = history::HistoryStore::open(path.clone()).expect("database");
    let (events, _) = broadcast::channel(1 << 16);
    let mut actor = Actor::new(events);
    actor.recording = true;
    actor
        .new_session(super::tests::spec(
            "frames",
            &crate::session_api::default_target(),
            "camera",
        ))
        .expect("session");
    let origin = actor.clock_origin.expect("session clock");
    let seen = |seq: u64| match seq {
        // A trace with two rejected frames in it, a loss of 0.5 s, then the
        // aim comes back and leaves the canvas.
        50 | 51 => Seen::Jump,
        100..=149 => Seen::Nothing,
        200..=219 => Seen::At(1000.0),
        _ => Seen::At(seq as f64 * 0.01),
    };
    let mut saved = Saved::default();
    let count = 300_u64;
    for seq in 1..=count {
        actor.camera_sample(frame(origin, seq, seen(seq)));
        // Two writes in the session: a full one and a light one.
        if seq == 120 {
            commit_history(&mut actor, Some(&writer), &mut saved)
                .await
                .expect("full write");
        } else if seq == 210 {
            periodic_write(&mut actor, Some(&writer), &mut saved)
                .await
                .expect("periodic write");
        }
    }
    let live = actor.trace_gate.points();
    commit_history(&mut actor, Some(&writer), &mut saved)
        .await
        .expect("full write");
    let id = actor.snapshot.session_id.clone().expect("session id");
    let connection = rusqlite::Connection::open(&path).expect("reader");
    let records = history::aim::read_records(&connection, &id, i64::MIN, i64::MAX)
        .expect("read")
        .expect("aim stream");
    // A break marker has the flag REJECTED only.
    let frames: Vec<_> = records
        .iter()
        .filter(|record| record.flags != flags::REJECTED)
        .collect();
    assert_eq!(frames.len() as u64, count, "one record for each frame");
    for (index, record) in frames.iter().enumerate() {
        let seq = index as u64 + 1;
        assert_eq!(record.t_us, seq as i64 * FRAME_US, "frame {seq}");
        match seen(seq) {
            Seen::At(x_mm) => {
                assert_ne!(record.flags & flags::VALID, 0, "frame {seq}");
                assert_eq!(record.x_mm, x_mm as f32, "frame {seq}");
            }
            Seen::Jump => {
                assert_eq!(record.flags, flags::REJECTED | flags::REJ_JUMP);
                assert!(record.x_mm.is_nan());
                assert_ne!(record.methods, 0, "the detection is stored");
            }
            Seen::Nothing => {
                assert_eq!(record.flags, flags::REJECTED | flags::REJ_NO_CANDIDATE);
                assert_eq!((record.conf, record.methods), (0, 0));
            }
        }
    }
    // The trace readers give the trace only: no sample off the canvas, and
    // the rejected frames do not break the trace.
    let points = history::aim::read_points(&connection, &id, i64::MIN, i64::MAX)
        .expect("read")
        .expect("aim stream");
    assert!(points.iter().all(|point| point.x_mm < 100.0));
    assert!(points.windows(2).all(|pair| pair[0].seq < pair[1].seq));
    let at = |seq: i64| {
        let point = points.iter().find(|point| point.t_us == seq * FRAME_US);
        *point.expect("trace sample")
    };
    assert!(!at(52).break_before, "two rejected frames are no break");
    assert!(at(150).break_before, "the loss is a break");
    assert_eq!(at(52).seq, 52, "the camera frame number");
    // The stored samples of the live trace equal the live samples.
    let stored: Vec<(i64, f32, bool)> = points
        .iter()
        .filter(|point| live.iter().any(|sample| sample.t_us == point.t_us))
        .map(|point| (point.t_us, point.x_mm as f32, point.break_before))
        .collect();
    let live: Vec<(i64, f32, bool)> = live
        .iter()
        .map(|point| (point.t_us, point.x_mm as f32, point.break_before))
        .collect();
    assert_eq!(stored, live);
    drop((connection, writer, store));
    let _ = std::fs::remove_dir_all(path.parent().expect("folder"));
}

/// A10: a camera frame with a wrong time stamp does not stop the writes. A
/// frame that is too old is left out, and a trace sample stays.
#[tokio::test]
async fn fr_data_003_a_frame_out_of_time_order_does_not_stop_the_writes() {
    let path = library("frame-order");
    let (store, writer) = history::HistoryStore::open(path.clone()).expect("database");
    let (events, _) = broadcast::channel(1 << 16);
    let mut actor = Actor::new(events);
    actor.recording = true;
    actor
        .new_session(super::tests::spec(
            "frame-order",
            &crate::session_api::default_target(),
            "camera",
        ))
        .expect("session");
    let origin = actor.clock_origin.expect("session clock");
    let mut saved = Saved::default();
    for seq in 1..=20 {
        actor.camera_sample(frame(origin, seq, Seen::At(1.0)));
    }
    // The clock of frame 21 is 100 ms ahead.
    let mut ahead = frame(origin, 21, Seen::Nothing);
    ahead.at += Duration::from_millis(100);
    actor.camera_sample(ahead);
    commit_history(&mut actor, Some(&writer), &mut saved)
        .await
        .expect("full write");
    actor.camera_sample(frame(origin, 22, Seen::Nothing));
    for seq in 23..=40 {
        actor.camera_sample(frame(origin, seq, Seen::At(1.0)));
    }
    commit_history(&mut actor, Some(&writer), &mut saved)
        .await
        .expect("full write after the wrong time stamp");
    let id = actor.snapshot.session_id.clone().expect("session id");
    let connection = rusqlite::Connection::open(&path).expect("reader");
    let points = history::aim::read_points(&connection, &id, i64::MIN, i64::MAX)
        .expect("read")
        .expect("aim stream");
    assert_eq!(points.len(), 20 + 18, "each trace sample is stored");
    drop((connection, writer, store));
    let _ = std::fs::remove_dir_all(path.parent().expect("folder"));
}
