//! FR-SEN-007: vectors and property tests of `oosst.sensor.v1`. Another
//! program made the golden bytes (Python `struct` and `zlib.crc32`).

use super::framing::{cobs_decode, cobs_encode};
use super::*;
use crate::stream::{HrRrRecord, ImuRecord, RespRateRecord, StreamKind, TriggerForceRecord};
use proptest::prelude::*;
use rand_chacha::ChaCha8Rng;
use rand_core::{Rng, SeedableRng};
use serde_json::json;

fn hex(text: &str) -> Vec<u8> {
    (0..text.len() / 2)
        .map(|k| u8::from_str_radix(&text[2 * k..2 * k + 2], 16).unwrap())
        .collect()
}

fn data(seq: u32, payload: &[u8]) -> Frame<'_> {
    Frame {
        kind: FrameType::Data,
        stream: 1,
        flags: FLAG_LOST_BEFORE,
        seq,
        t_dev_us: 1_000_000,
        payload,
    }
}

/// The frame numbers that a reader takes from `bytes`.
fn read(bytes: &[u8]) -> (Vec<u32>, WireCounters) {
    let mut reader = FrameReader::new();
    let mut seqs = Vec::new();
    reader.push(bytes, |frame| seqs.push(frame.seq));
    (seqs, reader.counters())
}

#[test]
fn fr_sen_007_frame_golden_bytes() {
    let payload = [2.0_f32.to_le_bytes(), 2.5_f32.to_le_bytes()].concat();
    let frame = data(7, &payload);
    let plain = hex("020101020700000040420f0000000000080000000040000020403b722603");
    let serial = hex("06020101020701010440420f0101010102080101010240010720403b72260300");
    assert_eq!(frame.to_bytes().unwrap(), plain);
    assert_eq!(frame.to_serial().unwrap(), serial);
    assert_eq!(Frame::parse(&plain), Ok(frame));
    let records: Vec<TriggerForceRecord> = uniform_records(frame.payload).unwrap();
    assert_eq!(
        records.iter().map(|r| r.force_n).collect::<Vec<_>>(),
        [2.0, 2.5]
    );
    assert_eq!(
        Command::Sync { id: 5 }.to_serial(1).unwrap(),
        hex("0303010102010101010101010101010102040205010105fb9b964d00")
    );
    // The check value of CRC-32 (IEEE 802.3).
    assert_eq!(crc32(b"123456789"), 0xCBF4_3926);
}

#[test]
fn fr_sen_007_cobs_vectors() {
    let long: Vec<u8> = (1..=255).collect();
    for (plain, encoded) in [
        (vec![], vec![1]),
        (vec![0], vec![1, 1]),
        (vec![0, 0], vec![1, 1, 1]),
        (vec![0x11, 0x22, 0, 0x33], vec![3, 0x11, 0x22, 2, 0x33]),
        (long[..254].to_vec(), [&[255], &long[..254]].concat()),
        (long.clone(), [&[255], &long[..254], &[2, 255]].concat()),
        (
            [&long[..254], &[0]].concat(),
            [&[255], &long[..254], &[1, 1]].concat(),
        ),
    ] {
        assert_eq!(cobs_encode(&plain), encoded);
        let mut bytes = encoded;
        let length = cobs_decode(&mut bytes).unwrap();
        assert_eq!(bytes[..length], plain);
    }
    assert_eq!(cobs_decode(&mut [3, 1]), None);
    assert_eq!(cobs_decode(&mut [2, 1, 0]), None);
}

#[test]
fn fr_sen_007_one_damaged_byte_loses_one_frame() {
    let payload = [1_u8; 40];
    let mut bytes = Vec::new();
    let mut fifth = 0;
    for seq in 0..10 {
        if seq == 4 {
            fifth = bytes.len();
        }
        bytes.extend(data(seq, &payload).to_serial().unwrap());
    }
    bytes[fifth + 35] ^= 0x40;
    let (seqs, counters) = read(&bytes);
    assert_eq!(seqs, [0, 1, 2, 3, 5, 6, 7, 8, 9]);
    assert_eq!(
        counters,
        WireCounters {
            frames: 9,
            refused: 1,
            refused_checksum: 1,
            refused_unknown: 0,
            gaps: 1,
            lost_frames: 1,
        }
    );
}

#[test]
fn fr_sen_007_wrong_length_version_and_type_are_refused() {
    let good = data(0, &[1, 2, 3, 4]).to_bytes().unwrap();
    let patched = |at: usize, value: u8| {
        let mut bytes = good.clone();
        bytes[at] = value;
        let end = bytes.len() - 4;
        let crc = crc32(&bytes[..end]);
        bytes[end..].copy_from_slice(&crc.to_le_bytes());
        Frame::parse(&bytes).map(|_| ())
    };
    assert_eq!(patched(3, 0), Ok(()));
    assert_eq!(patched(0, 9), Err(WireError::Type(9)));
    assert_eq!(patched(1, 2), Err(WireError::Version(2)));
    assert_eq!(patched(16, 5), Err(WireError::Length));
    assert_eq!(Frame::parse(&good[..10]), Err(WireError::Length));
    assert_eq!(Frame::parse(&good[..good.len() - 1]), Err(WireError::Crc));
    let large = [0; MAX_PAYLOAD + 1];
    assert_eq!(data(0, &large).to_bytes(), Err(WireError::Length));
    let mut unknown = cobs_encode(&{
        let mut bytes = good.clone();
        bytes[0] = 9;
        let end = bytes.len() - 4;
        let crc = crc32(&bytes[..end]);
        bytes[end..].copy_from_slice(&crc.to_le_bytes());
        bytes
    });
    unknown.push(0);
    assert_eq!(read(&unknown).1.refused_unknown, 1);
}

#[test]
fn fr_sen_007_frame_numbers_wrap_and_start_again() {
    let bytes: Vec<u8> = [u32::MAX - 1, u32::MAX, 0, 1, 5, 0, 1]
        .iter()
        .flat_map(|seq| data(*seq, &[]).to_serial().unwrap())
        .collect();
    let (seqs, counters) = read(&bytes);
    assert_eq!(seqs.len(), 7);
    // Frames 2, 3 and 4 are lost. The number 0 is a new start.
    assert_eq!((counters.gaps, counters.lost_frames), (1, 3));
}

#[test]
fn fr_sen_007_random_data_gives_no_data_frame() {
    let mut rng = ChaCha8Rng::seed_from_u64(42);
    let mut bytes = vec![0; 1_000_000];
    rng.fill_bytes(&mut bytes);
    let mut reader = FrameReader::new();
    let mut frames = 0;
    for part in bytes.chunks(777) {
        reader.push(part, |_| frames += 1);
        assert!(reader.buffer_size() <= 64 * 1024);
    }
    // Without a zero byte, the buffer does not grow.
    for _ in 0..1_000 {
        reader.push(&[1; 1_000], |_| frames += 1);
        assert!(reader.buffer_size() <= 64 * 1024);
    }
    assert_eq!(frames, 0);
    assert!(reader.counters().refused > 3_000);
    // A correct frame after the random data is accepted.
    reader.push(&[0], |_| frames += 1);
    reader.push(&data(3, &[1]).to_serial().unwrap(), |_| frames += 1);
    assert_eq!(frames, 1);
}

fn hello(streams: serde_json::Value) -> Result<Hello, WireError> {
    let text = json!({"proto": "oosst.sensor.v1", "device_id": "board-1", "name": "Gun sensor",
        "firmware": "1.0", "streams": streams, "later": 1});
    Hello::parse(text.to_string().as_bytes())
}

#[test]
fn fr_sen_007_hello_gives_the_streams() {
    let hello = hello(json!([
        {"kind": "imu.v1", "rate_hz": 1000, "rates_hz": [500, 1000],
         "range": {"acc_g": 16}, "scale": {"acc_lsb_per_g": 2048, "gyro_lsb_per_dps": 16.4}},
        {"kind": "gps.v1", "rate_hz": 1},
        {"kind": "trigger.force.v1", "rate_hz": 1000, "raw": "i32"},
        {"kind": "resp.rate.v1"},
    ]))
    .unwrap();
    assert_eq!(
        (hello.device_id.as_str(), hello.name.as_str()),
        ("board-1", "Gun sensor")
    );
    let imu = hello.streams[0].as_ref().unwrap();
    assert_eq!((imu.kind, imu.rate_hz), (StreamKind::Imu, Some(1000.0)));
    assert_eq!(imu.scale["gyro_lsb_per_dps"], 16.4);
    // The unknown kind does not stop the other streams, and the index of
    // the next stream does not change.
    assert_eq!(
        hello.streams[1].as_ref().unwrap_err(),
        "unknown stream kind \"gps.v1\""
    );
    assert!(hello.streams[2].as_ref().unwrap().raw_i32);
    assert_eq!(hello.streams[3].as_ref().unwrap().rate_hz, None);
}

#[test]
fn fr_sen_007_hello_with_wrong_values_is_refused() {
    let scale = json!({"acc_lsb_per_g": 2048, "gyro_lsb_per_dps": 16.4});
    for wrong in [
        json!({"kind": "imu.v1", "rate_hz": 1000}),
        json!({"kind": "imu.v1", "rate_hz": 1000, "scale": {"acc_lsb_per_g": 0, "gyro_lsb_per_dps": 1}}),
        json!({"kind": "imu.v1", "scale": scale}),
        json!({"kind": "imu.v1", "rate_hz": 0, "scale": scale}),
        json!({"kind": "imu.v1", "rate_hz": 1e9, "scale": scale}),
        json!({"kind": "imu.v1", "rate_hz": 100, "raw": "i32", "scale": scale}),
        json!({"kind": "hr.bpm.v1", "rate_hz": 1}),
        json!({"kind": "aim.v1"}),
        json!({"rate_hz": 1}),
        json!(5),
    ] {
        let hello = hello(json!([wrong])).unwrap();
        assert!(hello.streams[0].is_err(), "{wrong}");
    }
    let twice = hello(json!([{"kind": "hr.bpm.v1"}, {"kind": "hr.bpm.v1"}])).unwrap();
    assert_eq!(
        twice.streams[1].as_ref().unwrap_err(),
        "the sensor has hr.bpm.v1 twice"
    );
    assert!(hello(json!([])).is_err());
    for wrong in [
        &b"{"[..],
        br#"{"proto":"oosst.sensor.v2","device_id":"a","streams":[{"kind":"hr.bpm.v1"}]}"#,
        br#"{"proto":"oosst.sensor.v1","device_id":"","streams":[{"kind":"hr.bpm.v1"}]}"#,
        br#"{"proto":"oosst.sensor.v1","device_id":"a\nb","streams":[{"kind":"hr.bpm.v1"}]}"#,
        b"\xff\xfe",
    ] {
        assert!(Hello::parse(wrong).is_err());
    }
}

#[test]
fn fr_sen_007_data_frames_give_records_and_the_last_device_time() {
    let hello = hello(json!([
        {"kind": "imu.v1", "rate_hz": 1000, "scale": {"acc_lsb_per_g": 2048, "gyro_lsb_per_dps": 16}},
        {"kind": "hr.rr.v1"},
        {"kind": "trigger.force.v1", "rate_hz": 500, "raw": "i32"},
    ]))
    .unwrap();
    let stream = |k: usize| hello.streams[k].as_ref().unwrap();
    let payload = [1_i16, -2, 3, -4, 5, -6, 7, 8, 9, 10, 11, 12]
        .map(i16::to_le_bytes)
        .concat();
    let frame = data(0, &payload);
    assert_eq!(stream(0).samples(&frame), Ok(2));
    assert_eq!(stream(0).last_dev_us(&frame), Ok(1_001_000));
    let records: Vec<ImuRecord> = uniform_records(&payload).unwrap();
    assert_eq!(
        (records[0].acc, records[1].gyro),
        ([1, -2, 3], [10, 11, 12])
    );
    assert!(uniform_records::<ImuRecord>(&payload[1..]).is_err());

    let payload = [
        5_000_u32.to_le_bytes(),
        800.0_f32.to_le_bytes(),
        805_000_u32.to_le_bytes(),
        812.5_f32.to_le_bytes(),
    ]
    .concat();
    let frame = data(0, &payload);
    assert_eq!(stream(1).last_dev_us(&frame), Ok(1_805_000));
    assert_eq!(
        irregular_records::<HrRrRecord>(&frame).unwrap()[1],
        (1_805_000, HrRrRecord { rr_ms: 812.5 })
    );
    // The two last bytes of this record must be zero.
    let wrong = [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 0];
    assert!(irregular_records::<RespRateRecord>(&data(0, &wrong)).is_err());

    let payload = [8_388_607_i32, -8_388_608].map(i32::to_le_bytes).concat();
    assert_eq!(stream(2).last_dev_us(&data(0, &payload)), Ok(1_002_000));
    assert_eq!(counts(&payload), Ok(vec![8_388_607, -8_388_608]));
    for payload in [&payload[..0], &payload[..7]] {
        assert!(stream(2).last_dev_us(&data(0, payload)).is_err());
    }
    assert!(counts(&payload[..7]).is_err());
}

#[test]
fn fr_sen_007_status_and_answers() {
    assert_eq!(
        DeviceStatus::parse(&[81, 0xE7, 0, 3, 0, 0, 0]),
        Ok(DeviceStatus {
            battery_pct: Some(81),
            temperature_c: Some(23.1),
            lost_samples: 3
        })
    );
    let none = DeviceStatus::parse(&[255, 0, 0x80, 0, 0, 0, 0]).unwrap();
    assert_eq!((none.battery_pct, none.temperature_c), (None, None));
    assert!(DeviceStatus::parse(&[101, 0, 0, 0, 0, 0, 0]).is_err());
    assert!(DeviceStatus::parse(&[1; 8]).is_err());

    let payload = [
        &5_u32.to_le_bytes()[..],
        &70_u64.to_le_bytes(),
        &90_u64.to_le_bytes(),
    ]
    .concat();
    assert_eq!(
        SyncAnswer::parse(&payload),
        Ok(SyncAnswer {
            id: 5,
            dev_received_us: 70,
            dev_sent_us: 90
        })
    );
    assert!(SyncAnswer::parse(&payload[1..]).is_err());
    let answer = CommandAnswer::parse(br#"{"ok":false,"error":"rate"}"#).unwrap();
    assert_eq!((answer.ok, answer.error.as_str()), (false, "rate"));
}

#[test]
fn fr_sen_007_the_station_sends_only_time_requests_and_stream_settings() {
    let mut reader = FrameReader::new();
    let mut sent = Vec::new();
    for (seq, command) in [
        Command::Sync { id: 9 },
        Command::Start,
        Command::Stop,
        Command::Rate {
            stream: 1,
            rate_hz: 500.0,
        },
    ]
    .into_iter()
    .enumerate()
    {
        reader.push(&command.to_serial(seq as u32).unwrap(), |frame| {
            sent.push((
                frame.kind,
                String::from_utf8_lossy(frame.payload).into_owned(),
            ));
        });
    }
    assert_eq!(sent[0].0, FrameType::SyncRequest);
    assert!(sent[1..].iter().all(|(kind, _)| *kind == FrameType::Config));
    assert_eq!(
        sent[1..]
            .iter()
            .map(|(_, text)| text.as_str())
            .collect::<Vec<_>>(),
        [
            r#"{"start":true}"#,
            r#"{"stop":true}"#,
            r#"{"rate_hz":500.0,"stream":1}"#
        ]
    );
}

proptest! {
    #[test]
    fn fr_sen_007_frames_round_trip_in_parts_of_any_size(
        frames in prop::collection::vec(
            (any::<u8>(), any::<u8>(), any::<u64>(), prop::collection::vec(prop_oneof![Just(0_u8), any::<u8>()], 0..=MAX_PAYLOAD)),
            1..6,
        ),
        part in 1_usize..500,
    ) {
        let frame = |k: usize| {
            let (stream, flags, t_dev_us, payload) = &frames[k];
            Frame { kind: FrameType::Data, stream: *stream, flags: *flags, seq: k as u32, t_dev_us: *t_dev_us, payload }
        };
        let bytes: Vec<u8> = (0..frames.len()).flat_map(|k| frame(k).to_serial().unwrap()).collect();
        let mut reader = FrameReader::new();
        let mut next = 0;
        for bytes in bytes.chunks(part) {
            reader.push(bytes, |found| {
                assert_eq!(found, frame(next));
                next += 1;
            });
        }
        prop_assert_eq!(next, frames.len());
        prop_assert_eq!(reader.counters(), WireCounters { frames: next as u64, ..WireCounters::default() });
    }

    #[test]
    fn fr_sen_007_any_bytes_never_panic(
        bytes in prop::collection::vec(prop_oneof![Just(0_u8), any::<u8>()], 0..3_000),
        kind in 0_u8..9,
    ) {
        let mut reader = FrameReader::new();
        reader.push(&bytes, |_| {});
        // The same bytes as the payload of a correct frame.
        let payload = &bytes[..bytes.len().min(MAX_PAYLOAD)];
        let frame = Frame { kind: FrameType::from_code(kind).unwrap_or(FrameType::Data), stream: 0, flags: 0, seq: 0, t_dev_us: u64::MAX, payload };
        let plain = frame.to_bytes().unwrap();
        prop_assert_eq!(Frame::parse(&plain), Ok(frame));
        let _ = Hello::parse(payload);
        let _ = SyncAnswer::parse(payload);
        let _ = DeviceStatus::parse(payload);
        let _ = CommandAnswer::parse(payload);
        let _ = counts(payload);
        let _ = uniform_records::<ImuRecord>(payload);
        let _ = irregular_records::<HrRrRecord>(&frame);
    }

    /// One changed byte never gives a frame with other content.
    #[test]
    fn fr_sen_007_a_changed_byte_is_always_found(
        payload in prop::collection::vec(any::<u8>(), 0..200),
        at in any::<prop::sample::Index>(), change in 1_u8..=255,
    ) {
        let good = data(1, &payload);
        let mut bytes = good.to_serial().unwrap();
        let at = at.index(bytes.len());
        bytes[at] ^= change;
        bytes.push(0);
        let mut reader = FrameReader::new();
        reader.push(&bytes, |found| assert_eq!(found, good));
        prop_assert!(reader.counters().frames == 0);
    }
}
