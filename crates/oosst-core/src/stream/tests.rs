//! Stream encoding tests: golden bytes per kind, container rejection, the
//! NFR-DATA-003 size budget and the docs/19 §2.2 stream properties.

use super::*;
use crate::settings::{Compression, StorageSettings};
use proptest::prelude::*;

fn hex(text: &str) -> Vec<u8> {
    let digits: Vec<u8> = text.bytes().filter(u8::is_ascii_hexdigit).collect();
    digits
        .chunks(2)
        .map(|pair| u8::from_str_radix(std::str::from_utf8(pair).unwrap(), 16).unwrap())
        .collect()
}

fn aim(x_mm: f32, flags: u16, frame_seq: u16) -> AimRecord {
    AimRecord {
        x_mm,
        y_mm: -x_mm,
        u_px: 320.0,
        v_px: 240.0,
        r_px_x32: AimRecord::quantize_radius_px(10.5),
        conf_x255: AimRecord::quantize_confidence(0.5),
        methods: 3,
        flags,
        frame_seq,
    }
}

fn at<R>(t_us: i64, record: R) -> Timed<R> {
    Timed { t_us, record }
}

type AimBits = (i64, [u32; 4], u16, u8, u8, u16, u16);

fn aim_bits(timed: &Timed<AimRecord>) -> AimBits {
    let r = &timed.record;
    (
        timed.t_us,
        [r.x_mm, r.y_mm, r.u_px, r.v_px].map(f32::to_bits),
        r.r_px_x32,
        r.conf_x255,
        r.methods,
        r.flags,
        r.frame_seq,
    )
}

const AIM_GOLDEN: &str = "
    4F534331 0100 1C00 02000000 00000000 40420F0000000000 0000000000000000
    A00F0000 0000C03F 000000C0 0000A043 00007043 5001 80 03 0100 3412
    401F0000 0000C07F 0000C07F 00000000 00000000 0000 00 00 0200 3512";

#[test]
fn fr_data_003_aim_v1_golden_bytes() {
    let records = [
        at(
            1_004_000,
            AimRecord {
                y_mm: -2.0,
                ..aim(1.5, 1, 0x1234)
            },
        ),
        at(
            1_008_000,
            AimRecord {
                x_mm: f32::NAN,
                y_mm: f32::NAN,
                u_px: 0.0,
                v_px: 0.0,
                r_px_x32: 0,
                conf_x255: 0,
                methods: 0,
                flags: 2,
                frame_seq: 0x1235,
            },
        ),
    ];
    let bytes = AimRecord::encode_chunk(1_000_000, &records).unwrap();
    assert_eq!(bytes, hex(AIM_GOLDEN));
    let decoded = AimRecord::decode_chunk(&hex(AIM_GOLDEN)).unwrap();
    assert_eq!(decoded.len(), 2);
    assert_eq!(decoded[0], records[0]);
    assert_eq!(aim_bits(&decoded[1]), aim_bits(&records[1]));
    assert_eq!(decoded[0].record.radius_px(), 10.5);
    assert_eq!(decoded[0].record.conf_x255, 128);
}

#[test]
fn fr_data_003_audio_env_v1_golden_bytes() {
    let golden = hex(
        "4F534331 0100 0200 03000000 00000000 D007000000000000 0000000000000000
                      0000 0100 FFFF",
    );
    let values = [0, 1, u16::MAX].map(|level| AudioEnvRecord { level });
    assert_eq!(encode_uniform_chunk(2_000, &values).unwrap(), golden);
    let rate = StreamKind::AudioEnv.nominal_rate_hz().unwrap();
    let decoded = decode_uniform_chunk::<AudioEnvRecord>(&golden, rate).unwrap();
    let times: Vec<i64> = decoded.iter().map(|s| s.t_us).collect();
    assert_eq!(times, [2_000, 4_000, 6_000]);
    assert_eq!(decoded.iter().map(|s| s.record).collect::<Vec<_>>(), values);
}

#[test]
fn fr_data_003_sys_perf_v1_golden_bytes() {
    let golden = hex(
        "4F534331 0100 0000 02000000 00000000 8096980000000000 0000000000000000
        82
        A7 6174 00
           67 6361705F667073 FA437A0000
           68 70726F635F667073 FA43798000
           64 64726F70 03
           63 637075 FA41480000
           6A 6C61745F6D735F703530 FA40800000
           6A 6C61745F6D735F703935 FA41000000
        A8 6174 1A000F4240
           67 6361705F667073 FA437A0000
           68 70726F635F667073 FA43798000
           64 64726F70 19012C
           63 637075 FA41480000
           6A 6C61745F6D735F703530 FA40800000
           6A 6C61745F6D735F703935 FA41000000
           64 74656D70 FA42240000",
    );
    let first = SysPerfRecord {
        cap_fps: 250.0,
        proc_fps: 249.5,
        drop: 3,
        cpu: 12.5,
        lat_ms_p50: 4.0,
        lat_ms_p95: 8.0,
        temp: None,
    };
    let records = [
        at(10_000_000, first),
        at(
            11_000_000,
            SysPerfRecord {
                drop: 300,
                temp: Some(41.0),
                ..first
            },
        ),
    ];
    assert_eq!(
        SysPerfRecord::encode_chunk(10_000_000, &records).unwrap(),
        golden
    );
    assert_eq!(SysPerfRecord::decode_chunk(&golden).unwrap(), records);
}

#[test]
fn fr_data_003_sys_perf_reader_accepts_other_encoders() {
    // Reordered keys, an unknown nested key, float16/float64/integer numbers
    // and `temp: null`, as a generic CBOR library might write them.
    let chunk = hex(
        "4F534331 0100 0000 01000000 00000000 0000000000000000 0000000000000000
        81 A9
           64 74656D70 F6
           63 637075 F93E00
           6A 6C61745F6D735F703935 FB4020000000000000
           65 6578747261 A1 61 61 82 01 02
           6A 6C61745F6D735F703530 04
           64 64726F70 00
           68 70726F635F667073 18FA
           67 6361705F667073 39 0000
           6174 0A",
    );
    let decoded = SysPerfRecord::decode_chunk(&chunk).unwrap();
    let expected = SysPerfRecord {
        cap_fps: -1.0,
        proc_fps: 250.0,
        drop: 0,
        cpu: 1.5,
        lat_ms_p50: 4.0,
        lat_ms_p95: 8.0,
        temp: None,
    };
    assert_eq!(decoded, [at(10, expected)]);
}

#[test]
fn fr_ext_001_sensor_kinds_golden_bytes() {
    let header = |size: &str, t0: &str| {
        format!("4F534331 0100 {size} 01000000 00000000 {t0} 0000000000000000")
    };
    let zero = "0000000000000000";
    let bpm = hex(&(header("0800", "404B4C0000000000") + "90D00300 4800 0100"));
    let bpm_records = [at(5_250_000, HrBpmRecord { bpm: 72, flags: 1 })];
    assert_eq!(
        HrBpmRecord::encode_chunk(5_000_000, &bpm_records).unwrap(),
        bpm
    );
    assert_eq!(HrBpmRecord::decode_chunk(&bpm).unwrap(), bpm_records);

    let rr = hex(&(header("0800", zero) + "00000000 00204B44"));
    let rr_records = [at(0, HrRrRecord { rr_ms: 812.5 })];
    assert_eq!(HrRrRecord::encode_chunk(0, &rr_records).unwrap(), rr);
    assert_eq!(HrRrRecord::decode_chunk(&rr).unwrap(), rr_records);

    // 250 000 µs after the chunk start, 14.5 breaths/min, flags 1, zero.
    let resp_rate = hex(&(header("0C00", zero) + "90D00300 00006841 0100 0000"));
    let rate_records = [at(
        250_000,
        RespRateRecord {
            per_min: 14.5,
            flags: 1,
        },
    )];
    assert_eq!(
        RespRateRecord::encode_chunk(0, &rate_records).unwrap(),
        resp_rate
    );
    assert_eq!(
        RespRateRecord::decode_chunk(&resp_rate).unwrap(),
        rate_records
    );
    // The last two bytes have no meaning in this version (A12).
    let mut newer = resp_rate;
    newer[43] = 1;
    assert_eq!(
        RespRateRecord::decode_chunk(&newer),
        Err(StreamError::ReservedNotZero)
    );

    fn uniform<R: UniformRecord + PartialEq + std::fmt::Debug + Copy>(value: R, golden: &[u8]) {
        assert_eq!(
            encode_uniform_chunk(0, &[value]).unwrap(),
            golden,
            "{}",
            R::KIND.id()
        );
        let decoded = decode_uniform_chunk::<R>(golden, 100.0).unwrap();
        assert_eq!(decoded, [at(0, value)]);
    }
    let imu = ImuRecord {
        acc: [1, -1, 256],
        gyro: [-256, i16::MAX, i16::MIN],
    };
    uniform(
        imu,
        &hex(&(header("0C00", zero) + "0100 FFFF 0001 00FF FF7F 0080")),
    );
    uniform(
        RespRecord { value: 1.0 },
        &hex(&(header("0400", zero) + "0000803F")),
    );
    uniform(
        TriggerForceRecord { force_n: 2.0 },
        &hex(&(header("0400", zero) + "00000040")),
    );
    uniform(
        EcgRecord { microvolts: -1000 },
        &hex(&(header("0200", zero) + "18FC")),
    );
}

#[test]
fn fr_ext_001_registry_lists_every_v1_kind() {
    let ids: Vec<&str> = StreamKind::ALL.iter().map(|kind| kind.id()).collect();
    assert_eq!(
        ids,
        [
            "aim.v1",
            "audio.env.v1",
            "sys.perf.v1",
            "hr.bpm.v1",
            "hr.rr.v1",
            "imu.v1",
            "resp.v1",
            "trigger.force.v1",
            "ecg.v1",
            "resp.rate.v1"
        ]
    );
    for kind in StreamKind::ALL {
        assert_eq!(StreamKind::from_id(kind.id()), Ok(kind));
        assert_eq!(kind.record_size() == 0, kind.layout() == Layout::Cbor);
    }
    assert_eq!(StreamKind::Aim.layout().as_str(), "irregular");
    let unknown = StreamKind::from_id("gps.v1").unwrap_err();
    assert_eq!(unknown.to_string(), "unknown stream kind \"gps.v1\"");
}

#[test]
fn nfr_data_002_rejects_corrupt_and_newer_chunks_with_clear_errors() {
    let good = hex(AIM_GOLDEN);
    let patched = |offset: usize, bytes: &[u8]| {
        let mut chunk = good.clone();
        chunk[offset..offset + bytes.len()].copy_from_slice(bytes);
        AimRecord::decode_chunk(&chunk).unwrap_err()
    };
    assert_eq!(patched(0, b"OSC2"), StreamError::BadMagic(*b"OSC2"));
    let newer = patched(4, &[2, 0]);
    assert_eq!(newer, StreamError::UnsupportedVersion(2));
    assert!(newer.to_string().contains("update OOSST"));
    assert_eq!(patched(12, &[4, 0, 0, 0]), StreamError::UnknownFlags(4));
    assert_eq!(patched(31, &[1]), StreamError::ReservedNotZero);
    assert_eq!(patched(12, &[1]), StreamError::CompressedPayload);
    assert_eq!(
        patched(8, &[3]),
        StreamError::PayloadLength {
            expected: 84,
            found: 56
        }
    );
    assert!(matches!(
        patched(6, &[8]),
        StreamError::RecordSizeMismatch { found: 8, .. }
    ));
    assert_eq!(
        AimRecord::decode_chunk(&good[..20]).unwrap_err(),
        StreamError::Truncated {
            offset: 16,
            needed: 8
        }
    );
    assert!(matches!(
        AimRecord::decode_chunk(&good[..good.len() - 1]).unwrap_err(),
        StreamError::PayloadLength { .. }
    ));
    // A chunk of another kind is rejected, not misread.
    assert!(matches!(
        HrBpmRecord::decode_chunk(&good),
        Err(StreamError::RecordSizeMismatch { .. })
    ));
    assert!(decode_uniform_chunk::<EcgRecord>(&good, 0.0).is_err());
}

#[test]
fn fr_data_003_compressed_chunks_expose_header_for_the_station_adapter() {
    let mut chunk = hex(AIM_GOLDEN);
    chunk[12] = 1;
    let (header, payload) = ChunkHeader::parse(&chunk).unwrap();
    assert_eq!(header.compression(), Compression::Zstd);
    assert_eq!((header.n, header.t0_us, payload.len()), (2, 1_000_000, 56));
    // The adapter decompresses, clears the flag and re-assembles.
    let plain = ChunkHeader {
        flags: header.flags & !FLAG_PAYLOAD_ZSTD,
        ..header
    };
    let rebuilt = [plain.to_bytes().as_slice(), payload].concat();
    assert_eq!(rebuilt, hex(AIM_GOLDEN));
}

#[test]
fn fr_data_003_writer_closes_at_target_and_record_cap_and_rejects_time_reversal() {
    let mut writer = ChunkWriter::<AimRecord>::new(StorageSettings::default().chunk_target_ms);
    let target_us = i64::from(StorageSettings::default().chunk_target_ms) * 1000;
    assert!(writer.push(at(0, aim(0.0, 1, 0))).unwrap().is_none());
    assert!(writer
        .push(at(target_us - 1, aim(0.0, 1, 1)))
        .unwrap()
        .is_none());
    let closed = writer.push(at(target_us, aim(0.0, 1, 2))).unwrap().unwrap();
    assert_eq!(
        (closed.t0_us, closed.t1_us, closed.n),
        (0, target_us - 1, 2)
    );
    let reversed = writer.push(at(target_us - 1, aim(0.0, 1, 3)));
    assert!(matches!(
        reversed,
        Err(StreamError::NonMonotonicTime { .. })
    ));
    assert_eq!(writer.pending(), 1);

    let mut dense = ChunkWriter::<AimRecord>::new(StorageSettings::default().chunk_target_ms);
    let closed: Vec<EncodedChunk> = (0..=MAX_IRREGULAR_RECORDS as i64)
        .filter_map(|t_us| {
            dense
                .push(Timed {
                    t_us,
                    record: aim(0.0, 1, 0),
                })
                .unwrap()
        })
        .collect();
    assert_eq!(closed.len(), 1);
    assert_eq!(closed[0].n as usize, MAX_IRREGULAR_RECORDS);
}

#[test]
fn nfr_data_003_default_90_minute_session_fits_50_mb_before_compression() {
    // NFR-PERF-001 reference camera rate; one minute is simulated and scaled
    // (chunks are periodic, so the scaling is exact).
    const FPS: i64 = 250;
    const MINUTES: usize = 90;
    let target_ms = StorageSettings::default().chunk_target_ms;
    let mut total = 0usize;
    let mut aim_writer = ChunkWriter::<AimRecord>::new(target_ms);
    for frame in 0..FPS * 60 {
        let timed = at(frame * 1_000_000 / FPS, aim(1.0, 1, frame as u16));
        total += aim_writer.push(timed).unwrap().map_or(0, |c| c.data.len());
    }
    total += aim_writer.flush().unwrap().map_or(0, |c| c.data.len());
    let aim_per_minute = total;
    assert_eq!(aim_per_minute, 60 * (HEADER_SIZE + 28 * FPS as usize));

    let rate = StreamKind::AudioEnv.nominal_rate_hz().unwrap();
    let mut env = UniformChunkWriter::<AudioEnvRecord>::new(0, rate, target_ms).unwrap();
    for level in 0..(rate as u16) * 60 {
        total += env
            .push(AudioEnvRecord { level })
            .unwrap()
            .map_or(0, |c| c.data.len());
    }
    total += env.flush().unwrap().map_or(0, |c| c.data.len());

    let mut perf = ChunkWriter::<SysPerfRecord>::new(target_ms);
    let record = SysPerfRecord {
        cap_fps: 250.0,
        proc_fps: 250.0,
        drop: 1_000_000,
        cpu: 50.0,
        lat_ms_p50: 4.0,
        lat_ms_p95: 9.0,
        temp: Some(60.0),
    };
    for second in 0..60 {
        total += perf
            .push(Timed {
                t_us: second * 1_000_000,
                record,
            })
            .unwrap()
            .map_or(0, |c| c.data.len());
    }
    total += perf.flush().unwrap().map_or(0, |c| c.data.len());

    // ≈ 38.0 MB aim + 5.6 MB envelope + 0.6 MB diagnostics ≈ 44 MB.
    let session = total * MINUTES;
    assert!(
        session <= 50_000_000,
        "{session} bytes per 90-minute session"
    );
}

fn arb_f32() -> impl Strategy<Value = f32> {
    any::<u32>().prop_map(f32::from_bits)
}

prop_compose! {
    fn arb_aim()(x in arb_f32(), y in arb_f32(), u in arb_f32(), v in arb_f32(), r in any::<u16>(),
                 conf in any::<u8>(), methods in any::<u8>(), flags in any::<u16>(), seq in any::<u16>()) -> AimRecord {
        AimRecord { x_mm: x, y_mm: y, u_px: u, v_px: v, r_px_x32: r, conf_x255: conf, methods, flags, frame_seq: seq }
    }
}

prop_compose! {
    fn arb_sys_perf()(floats in prop::array::uniform5(arb_f32()), drop in any::<u64>(),
                      temp in prop::option::of(arb_f32())) -> SysPerfRecord {
        let [cap_fps, proc_fps, cpu, lat_ms_p50, lat_ms_p95] = floats;
        SysPerfRecord { cap_fps, proc_fps, drop, cpu, lat_ms_p50, lat_ms_p95, temp }
    }
}

/// Monotonic times from a start and per-record deltas, with flush markers.
fn timeline<R: Clone + std::fmt::Debug>(
    records: impl Strategy<Value = R>,
    max_delta: i64,
) -> impl Strategy<Value = Vec<(Timed<R>, bool)>> {
    (
        -1_000_000_000_000i64..1_000_000_000_000,
        prop::collection::vec(
            (0..=max_delta, records, prop::bool::weighted(0.02)),
            0..1200,
        ),
    )
        .prop_map(|(start, items)| {
            let mut t_us = start;
            items
                .into_iter()
                .map(|(delta, record, flush)| {
                    t_us += delta;
                    (Timed { t_us, record }, flush)
                })
                .collect()
        })
}

fn write_all<R: TimedCodec + Clone>(
    items: &[(Timed<R>, bool)],
    target_ms: u32,
) -> Vec<EncodedChunk> {
    let mut writer = ChunkWriter::new(target_ms);
    let mut chunks = Vec::new();
    for (timed, flush) in items {
        if *flush {
            chunks.extend(writer.flush().unwrap());
        }
        chunks.extend(writer.push(timed.clone()).unwrap());
    }
    chunks.extend(writer.flush().unwrap());
    chunks
}

fn sys_perf_bits(timed: &Timed<SysPerfRecord>) -> (i64, [u32; 5], u64, Option<u32>) {
    let r = &timed.record;
    let floats = [r.cap_fps, r.proc_fps, r.cpu, r.lat_ms_p50, r.lat_ms_p95].map(f32::to_bits);
    (timed.t_us, floats, r.drop, r.temp.map(f32::to_bits))
}

proptest! {
    #[test]
    fn fr_data_003_aim_round_trips_bitwise_across_any_chunk_boundaries(
        items in timeline(arb_aim(), 20_000), target_ms in 100u32..=10_000,
    ) {
        let chunks = write_all(&items, target_ms);
        let expected: Vec<AimBits> = items.iter().map(|(timed, _)| aim_bits(timed)).collect();
        for chunk in &chunks {
            prop_assert!(chunk.n as usize <= MAX_IRREGULAR_RECORDS);
            prop_assert!(chunk.t1_us - chunk.t0_us < i64::from(target_ms) * 1000);
        }
        let decoded = decode_chunks::<AimRecord>(chunks.iter().map(|c| c.data.as_slice())).unwrap();
        prop_assert_eq!(decoded.iter().map(aim_bits).collect::<Vec<_>>(), expected.clone());
        // One chunk per record and a different target decode identically.
        let single: Vec<(Timed<AimRecord>, bool)> = items.iter().map(|(t, _)| (*t, true)).collect();
        let again = write_all(&single, 10_000);
        let decoded = decode_chunks::<AimRecord>(again.iter().map(|c| c.data.as_slice())).unwrap();
        prop_assert_eq!(decoded.iter().map(aim_bits).collect::<Vec<_>>(), expected);
    }

    #[test]
    fn fr_data_003_sys_perf_round_trips_bitwise_across_chunk_boundaries(
        items in timeline(arb_sys_perf(), 3_000_000), target_ms in 100u32..=10_000,
    ) {
        let chunks = write_all(&items, target_ms);
        let decoded = decode_chunks::<SysPerfRecord>(chunks.iter().map(|c| c.data.as_slice())).unwrap();
        let expected: Vec<_> = items.iter().map(|(timed, _)| sys_perf_bits(timed)).collect();
        prop_assert_eq!(decoded.iter().map(sys_perf_bits).collect::<Vec<_>>(), expected);
    }

    #[test]
    fn fr_ext_001_irregular_sensor_kinds_round_trip(
        items in timeline((any::<u16>(), any::<u16>(), arb_f32()), 4_000_000), target_ms in 100u32..=10_000,
    ) {
        let bpm: Vec<_> = items.iter().map(|(t, f)| (at(t.t_us, HrBpmRecord { bpm: t.record.0, flags: t.record.1 }), *f)).collect();
        let chunks = write_all(&bpm, target_ms);
        let decoded = decode_chunks::<HrBpmRecord>(chunks.iter().map(|c| c.data.as_slice())).unwrap();
        prop_assert_eq!(decoded, bpm.iter().map(|(t, _)| *t).collect::<Vec<_>>());
        let rr: Vec<_> = items.iter().map(|(t, f)| (at(t.t_us, HrRrRecord { rr_ms: t.record.2 }), *f)).collect();
        let chunks = write_all(&rr, target_ms);
        let decoded = decode_chunks::<HrRrRecord>(chunks.iter().map(|c| c.data.as_slice())).unwrap();
        let bits = |v: &[Timed<HrRrRecord>]| v.iter().map(|t| (t.t_us, t.record.rr_ms.to_bits())).collect::<Vec<_>>();
        prop_assert_eq!(bits(&decoded), bits(&rr.iter().map(|(t, _)| *t).collect::<Vec<_>>()));
        let rate: Vec<_> = items.iter().map(|(t, f)| (at(t.t_us, RespRateRecord { per_min: t.record.2, flags: t.record.1 }), *f)).collect();
        let chunks = write_all(&rate, target_ms);
        let decoded = decode_chunks::<RespRateRecord>(chunks.iter().map(|c| c.data.as_slice())).unwrap();
        let bits = |v: &[Timed<RespRateRecord>]| v.iter().map(|t| (t.t_us, t.record.per_min.to_bits(), t.record.flags)).collect::<Vec<_>>();
        prop_assert_eq!(bits(&decoded), bits(&rate.iter().map(|(t, _)| *t).collect::<Vec<_>>()));
    }

    #[test]
    fn fr_data_003_uniform_chunk_boundaries_do_not_change_decoded_samples(
        samples in prop::collection::vec((any::<u16>(), any::<[i16; 6]>(), prop::bool::weighted(0.01)), 0..3000),
        rate_hz in prop::sample::select(vec![125.0, 250.0, 500.0, 1000.0, 2000.0]),
        start in -1_000_000_000i64..1_000_000_000, target_ms in 100u32..=10_000,
    ) {
        let period = (1e6 / rate_hz) as i64;
        let mut env = UniformChunkWriter::<AudioEnvRecord>::new(start, rate_hz, target_ms).unwrap();
        let mut imu = UniformChunkWriter::<ImuRecord>::new(start, rate_hz, target_ms).unwrap();
        let (mut env_chunks, mut imu_chunks) = (Vec::new(), Vec::new());
        for (level, axes, flush) in &samples {
            if *flush {
                env_chunks.extend(env.flush().unwrap());
            }
            env_chunks.extend(env.push(AudioEnvRecord { level: *level }).unwrap());
            let imu_record = ImuRecord { acc: [axes[0], axes[1], axes[2]], gyro: [axes[3], axes[4], axes[5]] };
            imu_chunks.extend(imu.push(imu_record).unwrap());
        }
        env_chunks.extend(env.flush().unwrap());
        imu_chunks.extend(imu.flush().unwrap());
        let env_decoded = decode_uniform_chunks::<AudioEnvRecord>(env_chunks.iter().map(|c| c.data.as_slice()), rate_hz).unwrap();
        let imu_decoded = decode_uniform_chunks::<ImuRecord>(imu_chunks.iter().map(|c| c.data.as_slice()), rate_hz).unwrap();
        prop_assert_eq!(env_decoded.len(), samples.len());
        prop_assert_eq!(imu_decoded.len(), samples.len());
        for (index, ((level, axes, _), (e, m))) in samples.iter().zip(env_decoded.iter().zip(&imu_decoded)).enumerate() {
            let t_us = start + index as i64 * period;
            prop_assert_eq!((e.t_us, e.record.level), (t_us, *level));
            prop_assert_eq!((m.t_us, m.record.acc, m.record.gyro), (t_us, [axes[0], axes[1], axes[2]], [axes[3], axes[4], axes[5]]));
        }
    }

    #[test]
    fn fr_data_003_arbitrary_bytes_never_panic_the_decoders(
        bytes in prop::collection::vec(any::<u8>(), 0..300),
        size in prop::sample::select(vec![0u16, 2, 4, 8, 12, 28, 0xFFFF]),
        n in prop::sample::select(vec![0u32, 1, 2, 3, 7, u32::MAX]),
        t0 in prop::sample::select(vec![0i64, -1, i64::MAX, i64::MIN]),
        rate in prop::sample::select(vec![500.0, 1e-300, f64::NAN, -1.0]),
    ) {
        // Raw bytes, then the same bytes behind a valid header so the payload
        // decoders are exercised too.
        let header = ChunkHeader { record_size: size, n, flags: 0, t0_us: t0 }.to_bytes();
        for chunk in [bytes.clone(), [header.as_slice(), &bytes].concat()] {
            let _ = ChunkHeader::parse(&chunk);
            let _ = AimRecord::decode_chunk(&chunk);
            let _ = HrBpmRecord::decode_chunk(&chunk);
            let _ = HrRrRecord::decode_chunk(&chunk);
            let _ = RespRateRecord::decode_chunk(&chunk);
            let _ = SysPerfRecord::decode_chunk(&chunk);
            let _ = decode_uniform_chunk::<AudioEnvRecord>(&chunk, rate);
            let _ = decode_uniform_chunk::<ImuRecord>(&chunk, rate);
            let _ = decode_uniform_chunk::<RespRecord>(&chunk, rate);
            let _ = decode_uniform_chunk::<TriggerForceRecord>(&chunk, rate);
            let _ = decode_uniform_chunk::<EcgRecord>(&chunk, rate);
        }
    }

    #[test]
    fn fr_data_003_mutated_sys_perf_chunks_never_panic(
        record in arb_sys_perf(), index in any::<prop::sample::Index>(), byte in any::<u8>(), cut in any::<prop::sample::Index>(),
    ) {
        let mut chunk = SysPerfRecord::encode_chunk(0, &[Timed { t_us: 0, record }]).unwrap();
        let at = index.index(chunk.len());
        chunk[at] = byte;
        let _ = SysPerfRecord::decode_chunk(&chunk);
        let _ = SysPerfRecord::decode_chunk(&chunk[..cut.index(chunk.len())]);
    }
}

#[test]
fn nfr_sec_006_physiology_kinds_are_marked() {
    let marked: Vec<&str> = StreamKind::ALL
        .into_iter()
        .filter(|kind| kind.is_physiology())
        .map(StreamKind::id)
        .collect();
    assert_eq!(
        marked,
        ["hr.bpm.v1", "hr.rr.v1", "resp.v1", "ecg.v1", "resp.rate.v1"]
    );
}

/// Only the kinds with a fixed rate have a rate without a stream row.
#[test]
fn fr_data_003_kinds_with_a_fixed_rate() {
    assert_eq!(StreamKind::AudioEnv.nominal_rate_hz(), Some(500.0));
    assert_eq!(StreamKind::SysPerf.nominal_rate_hz(), Some(1.0));
    assert_eq!(StreamKind::Aim.nominal_rate_hz(), None);
}
