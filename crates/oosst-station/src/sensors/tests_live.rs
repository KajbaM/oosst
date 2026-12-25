//! FR-SEN-005: the bytes and the reduced view of the live frames.

use super::{
    live::{LiveFrame, LiveStream},
    tests::{clock, force, stream},
    *,
};
use oosst_core::stream::{HrBpmRecord, ImuRecord, Timed};

fn frames(stream: &SensorStream, samples: Samples, lost: u64, live_max_hz: u32) -> Vec<LiveFrame> {
    let mut live = LiveStream::default();
    let mut frames = Vec::new();
    let batch = SensorBatch {
        first: 0,
        samples: Arc::new(samples),
        clock: clock(),
    };
    live.add(stream, &batch, (1_000, lost), live_max_hz, |f| {
        frames.push(f);
    });
    frames.extend(live.take(stream));
    frames
}

/// The header and the records (time, values) of a frame.
fn decode(frame: &LiveFrame, values: usize) -> (Vec<u8>, Vec<(i64, Vec<f32>)>) {
    let (head, body) = frame.bytes.split_at(20);
    let row = |row: &[u8]| {
        let (t_us, rest) = row.split_first_chunk::<8>().expect("time");
        let (values, _) = rest.as_chunks::<4>();
        (
            i64::from_le_bytes(*t_us),
            values.iter().copied().map(f32::from_le_bytes).collect(),
        )
    };
    let rows: Vec<_> = body.chunks_exact(8 + 4 * values).map(row).collect();
    let count = u16::from_le_bytes([head[2], head[3]]);
    assert_eq!(rows.len(), usize::from(count));
    assert_eq!(body.len(), rows.len() * (8 + 4 * values));
    (head.to_vec(), rows)
}

/// FR-SEN-005: a slow kind has all records, with the units of the channel
/// table. Golden bytes of docs/17 §3.5.4.
#[test]
fn fr_sen_005_a_slow_stream_sends_each_record() {
    let heart = stream(StreamKind::HrBpm);
    let row = Timed {
        t_us: 3_000,
        record: HrBpmRecord { bpm: 72, flags: 1 },
    };
    let frames = frames(&heart, Samples::HrBpm(vec![row]), 3, 100);
    assert_eq!(frames.len(), 1);
    assert_eq!(frames[0].channel, "sensor.hr.bpm.v1");
    assert_eq!(frames[0].t_us, 2_000);
    let golden = [
        0x10, 1, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 0, 0, 3, 0, 0, 0, // header
        0xD0, 0x07, 0, 0, 0, 0, 0, 0, // 2000 µs
        0, 0, 0x90, 0x42, 0, 0, 0x80, 0x3F, // 72.0, 1.0
    ];
    assert_eq!(frames[0].bytes, golden);
}

/// FR-SEN-005 "Reduced view": one sample of 9 N between samples of 2 N
/// stays visible at 100 Hz.
#[test]
fn fr_sen_005_a_fast_stream_sends_the_smallest_and_the_largest_value() {
    let trigger = stream(StreamKind::TriggerForce);
    let mut samples = force((0..100).map(|k| 1_000 + k * 1_000), 2.0);
    if let Samples::TriggerForce(rows) = &mut samples {
        rows[37].record.force_n = 9.0;
    }
    let frames = frames(&trigger, samples, 0, 100);
    let (head, rows) = decode(&frames[0], 2);
    assert_eq!((head[0], head[12]), (0x15, 1));
    // The interval that is not complete waits for the next batch.
    assert_eq!(rows.len(), 9);
    for (k, (t_us, values)) in rows.iter().enumerate() {
        assert_eq!(*t_us, k as i64 * 10_000);
        let max = if k == 3 { 9.0 } else { 2.0 };
        assert_eq!(*values, [2.0, max]);
    }
}

/// FR-SEN-005, FR-EXT-001: the scales of the device give g and deg/s, and a
/// large batch goes in frames of 512 records.
#[test]
fn fr_sen_005_the_values_have_their_units() {
    let gun = stream(StreamKind::Imu);
    let record = ImuRecord {
        acc: [2_048, -1_024, 0],
        gyro: [16, 0, -160],
    };
    let rows = (0..700).map(|k| Timed {
        t_us: 1_000 + k * 1_000,
        record,
    });
    let mut slow = Arc::into_inner(gun).expect("one owner");
    slow.spec.rate_hz = Some(100.0);
    let frames = frames(&slow, Samples::Imu(rows.collect()), 0, 100);
    let counts: Vec<usize> = frames.iter().map(|f| decode(f, 6).1.len()).collect();
    assert_eq!(counts, [512, 188]);
    let (head, rows) = decode(&frames[0], 6);
    assert_eq!((head[0], head[12]), (0x12, 0));
    assert_eq!(rows[0].1, [1.0, -0.5, 0.0, 1.0, 0.0, -10.0]);
}
