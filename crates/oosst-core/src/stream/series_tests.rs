//! Tests of the lane values of a stored stream (FR-SEN-010, FR-EXT-004).

use super::*;
use serde_json::json;

const ALL: (i64, i64) = (i64::MIN, i64::MAX);

fn force(t0_us: i64, values: impl Iterator<Item = f32>) -> Vec<u8> {
    let records: Vec<_> = values
        .map(|force_n| TriggerForceRecord { force_n })
        .collect();
    encode_uniform_chunk(t0_us, &records).unwrap()
}

/// All samples of the range, and a gap where the stream has none.
#[test]
fn fr_sen_010_a_lane_has_the_samples_of_its_range() {
    let chunks = [
        force(0, (0..10).map(|k| k as f32)),
        force(50_000, (0..10).map(|k| 100.0 + k as f32)),
    ];
    let read = |range| {
        let chunks = chunks.iter().map(Vec::as_slice);
        series(
            StreamKind::TriggerForce,
            Some(1000.0),
            &json!({}),
            chunks,
            range,
            1000,
        )
        .unwrap()
    };
    let lane = read((8_000, 51_000));
    assert!(!lane.reduced);
    assert_eq!(lane.t_us, [8_000, 9_000, 50_000, 50_000, 51_000]);
    assert_eq!(lane.channels.len(), 1);
    assert_eq!(
        (lane.channels[0].name, lane.channels[0].unit),
        ("force", "N")
    );
    assert_eq!(
        lane.channels[0].values,
        [Some(8.0), Some(9.0), None, Some(100.0), Some(101.0)]
    );
    assert_eq!(read((20_000, 30_000)).t_us, [0_i64; 0]);
}

/// A new chunk moves the time by half of a period: this is not a gap.
#[test]
fn fr_sen_010_a_corrected_time_is_not_a_gap() {
    let chunks = [
        force(0, (0..10).map(|_| 1.0)),
        force(10_500, (0..10).map(|_| 1.0)),
    ];
    let chunks = chunks.iter().map(Vec::as_slice);
    let lane = series(
        StreamKind::TriggerForce,
        Some(1000.0),
        &json!({}),
        chunks,
        ALL,
        1000,
    )
    .unwrap();
    assert!(lane.channels[0].values.iter().all(Option::is_some));
}

/// A peak of one sample stays in the lane when the plot has less points.
#[test]
fn fr_sen_010_a_reduced_lane_keeps_a_short_peak() {
    let values = (0..10_000).map(|k| if k == 4_321 { 50.0 } else { (k % 2) as f32 });
    let chunk = force(0, values);
    let lane = series(
        StreamKind::TriggerForce,
        Some(1000.0),
        &json!({}),
        [chunk.as_slice()],
        ALL,
        400,
    )
    .unwrap();
    assert!(lane.reduced);
    assert!(lane.t_us.len() <= 402, "{}", lane.t_us.len());
    assert!(lane.t_us.windows(2).all(|pair| pair[0] <= pair[1]));
    let values: Vec<f32> = lane.channels[0].values.iter().map(|v| v.unwrap()).collect();
    assert_eq!(values.iter().copied().fold(0.0, f32::max), 50.0);
    assert_eq!(values[0], 0.0);
}

/// The scale comes from the metadata of the stream, and each unit is there.
#[test]
fn fr_sen_010_an_imu_lane_uses_the_scale_of_the_stream() {
    let record = ImuRecord {
        acc: [0, -8192, 8192],
        gyro: [131, 0, -262],
    };
    let chunk = encode_uniform_chunk(0, &[record]).unwrap();
    let read = |meta| {
        let chunks = [chunk.as_slice()];
        series(StreamKind::Imu, Some(1000.0), &meta, chunks, ALL, 100)
    };
    let lane = read(json!({"acc_lsb_per_g": 8192.0, "gyro_lsb_per_dps": 131.0})).unwrap();
    let values: Vec<_> = lane.channels.iter().map(|c| c.values[0].unwrap()).collect();
    assert_eq!(values, [0.0, -1.0, 1.0, 1.0, 0.0, -2.0]);
    let units: Vec<_> = lane.channels.iter().map(|c| c.unit).collect();
    assert_eq!(units, ["g", "g", "g", "deg/s", "deg/s", "deg/s"]);
    assert_eq!(
        read(json!({"acc_lsb_per_g": 8192.0})),
        Err(StreamError::MissingScale("gyro_lsb_per_dps"))
    );
}

/// An irregular stream has its times in the records. The bit field is not a
/// value of the lane, and a long pause is a gap.
#[test]
fn fr_sen_010_a_heart_rate_lane_has_the_times_of_the_records() {
    let at = |t_us, bpm| Timed {
        t_us,
        record: HrBpmRecord { bpm, flags: 7 },
    };
    let rows = [at(1_000_000, 70), at(2_000_000, 72), at(9_000_000, 80)];
    let chunk = HrBpmRecord::encode_chunk(1_000_000, &rows).unwrap();
    let chunks = [chunk.as_slice()];
    let lane = series(StreamKind::HrBpm, None, &json!({}), chunks, ALL, 100).unwrap();
    assert_eq!(lane.t_us, [1_000_000, 2_000_000, 9_000_000, 9_000_000]);
    assert_eq!(lane.channels.len(), 1);
    assert_eq!(
        lane.channels[0].values,
        [Some(70.0), Some(72.0), None, Some(80.0)]
    );
}

#[test]
fn fr_sen_010_wrong_data_is_an_error() {
    let chunk = force(0, [1.0].into_iter());
    let read = |kind, rate, chunk: &[u8]| {
        series(kind, rate, &json!({}), [chunk], ALL, 100).map(|lane| lane.t_us.len())
    };
    assert_eq!(read(StreamKind::TriggerForce, Some(10.0), &chunk), Ok(1));
    assert_eq!(
        read(StreamKind::TriggerForce, None, &chunk),
        Err(StreamError::InvalidRate)
    );
    assert!(read(StreamKind::TriggerForce, Some(10.0), &chunk[..34]).is_err());
    assert_eq!(
        read(StreamKind::SysPerf, Some(1.0), &chunk),
        Err(StreamError::NoSeries("sys.perf.v1"))
    );
}

/// Each chunk of the answer has its length before it (docs/17 §4.6).
#[test]
fn fr_sen_010_the_answer_splits_into_its_chunks() {
    let mut data = Vec::new();
    for chunk in [&b"abc"[..], b"", b"de"] {
        data.extend_from_slice(&(chunk.len() as u32).to_le_bytes());
        data.extend_from_slice(chunk);
    }
    assert_eq!(split_chunks(&data).unwrap(), [&b"abc"[..], b"", b"de"]);
    assert!(split_chunks(&data[..data.len() - 1]).is_err());
    assert!(split_chunks(&data[..2]).is_err());
}
