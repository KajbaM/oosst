//! The reads of the stored samples by time ranges (NFR-PERF-017): each range
//! has all its samples for each length and order of the chunks, and the work
//! for a session grows with its length, not with the square of it.

use super::{
    archive::{self, OnConflict},
    tests::{cleanup, legacy_shot, point, snapshot, temp_path},
    *,
};
use crate::ShotView;
use oosst_core::{
    settings::{Settings, StorageSettings},
    stream::{AimRecord, Timed, TimedCodec},
    vision::flags,
};
use rusqlite::params;
use std::sync::atomic::AtomicU64;

const ID: &str = "samples";

/// 100 Hz samples from `from_us` to before `to_us`. A trace break is before
/// each 150th sample.
fn samples(from_us: i64, to_us: i64, episode_start_us: i64) -> Vec<RecordedPoint> {
    (from_us / 10_000..to_us / 10_000)
        .map(|i| {
            let x_mm = (i % 97) as f64 * 0.125;
            point(i * 10_000, x_mm, i as u64, episode_start_us, i % 150 == 0)
        })
        .collect()
}

/// A camera frame without a target.
fn frame(t_us: i64, frame_seq: u64) -> RecordedFrame {
    RecordedFrame {
        t_us,
        aim_mm: None,
        raw: RawPixels {
            u_px: f32::NAN,
            v_px: f32::NAN,
            r_px: 0.0,
            conf: 0,
            methods: 0,
            flags: flags::REJ_NO_CANDIDATE,
            frame_seq,
        },
    }
}

/// Saves a session with the real writer and returns the number of its
/// samples. It has a pause of 5 s and two camera frames with a time stamp
/// that is 0.25 s and 40 s too late. The chunk after such a frame starts
/// before the end of the chunk of the frame.
async fn save(writer: &HistoryWriter, chunk_target_ms: u32) -> usize {
    let settings = Arc::new(Settings {
        storage: StorageSettings {
            chunk_target_ms,
            ..StorageSettings::default()
        },
        ..Settings::default()
    });
    let second = 1_000_000;
    let mut count = 0;
    for (status, points, frames) in [
        ("running", samples(0, 8 * second, 0), vec![]),
        ("paused", vec![], vec![]),
        (
            "running",
            samples(13 * second, 18_700_000, 13 * second),
            vec![frame(18_950_000, 1_869)],
        ),
        (
            "running",
            samples(18_700_000, 22 * second, 13 * second),
            vec![frame(62 * second, 2_199)],
        ),
        (
            "running",
            samples(22 * second, 37 * second, 13 * second),
            vec![],
        ),
        ("ended", vec![], vec![]),
    ] {
        count += points.len();
        let request = SaveRequest {
            points,
            frames,
            settings: Arc::clone(&settings),
            ..SaveRequest::new(snapshot(ID, status, Vec::new()))
        };
        writer.commit(request).await.expect("saved");
    }
    count
}

/// The start and the end time of the chunks of a library, in their order.
fn chunk_times(c: &Connection) -> Vec<(i64, i64)> {
    c.prepare("SELECT t0_us,t1_us FROM stream_chunk ORDER BY chunk_index")
        .expect("query")
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))
        .expect("rows")
        .collect::<Result<_, _>>()
        .expect("chunks")
}

/// Reads ranges that start and end at, 1 µs before and 1 µs after each limit
/// of a chunk. Each one has the samples of the complete stream in its time,
/// in the same order.
fn check_ranges(c: &Connection, count: usize) {
    // The stored number of a sample has 16 bits.
    let read = |from_us: i64, to_us: i64| -> Vec<(i64, f64, f64, u16, bool)> {
        aim::read_points(c, ID, from_us, to_us)
            .expect("read")
            .expect("stream")
            .iter()
            .map(|p| (p.t_us, p.x_mm, p.y_mm, p.seq as u16, p.break_before))
            .collect()
    };
    let all = read(i64::MIN, i64::MAX);
    assert_eq!(all.len(), count);
    let limits = chunk_times(c)
        .into_iter()
        .flat_map(|(t0, t1)| [t0, t1])
        .flat_map(|t| [t - 1, t, t + 1]);
    for limit in limits {
        for (from_us, to_us) in [
            (limit, limit),
            (limit, limit + 1),
            (limit, limit + 700_000),
            (limit, limit + 9_000_000),
            (limit, i64::MAX),
            (i64::MIN, limit),
        ] {
            let expected: Vec<_> = all
                .iter()
                .filter(|sample| (from_us..=to_us).contains(&sample.0))
                .copied()
                .collect();
            assert_eq!(read(from_us, to_us), expected, "{from_us}..{to_us}");
        }
    }
    // A range that ends before it starts, and a session without samples.
    assert!(read(5_000_000, 4_000_000).is_empty());
    let unknown = aim::read_points(c, "unknown", 0, 1_000_000).expect("read");
    assert!(unknown.is_none());
}

/// NFR-PERF-017 "Equal samples": the chunks of the real writer, with the
/// default and the longest `storage.chunk_target_ms`.
#[tokio::test]
async fn nfr_perf_017_a_range_has_all_its_samples() {
    for chunk_target_ms in [1_000, 10_000] {
        let path = temp_path("sample-ranges");
        let (store, writer) = HistoryStore::open(path.clone()).expect("library");
        let count = save(&writer, chunk_target_ms).await;
        let c = Connection::open(&path).expect("reader");
        let times = chunk_times(&c);
        assert!(times.len() > 5, "{times:?}");
        // The start times go back, and a chunk starts before the end of
        // the chunk before it.
        assert!(times.windows(2).any(|pair| pair[1].0 < pair[0].0));
        assert!(times
            .windows(2)
            .any(|pair| pair[1].0 > pair[0].0 && pair[1].0 < pair[0].1));
        check_ranges(&c, count);
        writer.close().await.expect("closed");
        drop((store, writer, c));
        cleanup(&path);
    }
}

/// NFR-PERF-017 "Imported session": a file of another program can have a
/// chunk that is longer than the setting permits, and chunk numbers that do
/// not follow the time.
#[tokio::test]
async fn nfr_perf_017_an_import_with_a_long_chunk_has_all_its_samples() {
    let path = temp_path("sample-import");
    let (store, writer) = HistoryStore::open(path.clone()).expect("library");
    let count = save(&writer, 1_000).await;
    writer.close().await.expect("closed");
    drop((store, writer));
    let file = path.with_file_name("session.oosst");
    std::fs::write(&file, archive::export(&path, ID, false).expect("export")).expect("file");
    {
        // Chunk 3 gets the samples of the chunks 3 to 18, and the first two
        // chunks change their places.
        let c = Connection::open(&file).expect("file");
        let mut records: Vec<Timed<AimRecord>> = Vec::new();
        let mut statement = c
            .prepare("SELECT data FROM stream_chunk WHERE chunk_index BETWEEN 3 AND 18")
            .expect("query");
        let chunks = statement
            .query_map([], |row| row.get::<_, Vec<u8>>(0))
            .expect("rows");
        for chunk in chunks {
            let data = aim::unpack(&chunk.expect("chunk")).expect("payload");
            records.extend(AimRecord::decode_chunk(&data).expect("records"));
        }
        records.sort_by_key(|timed| timed.t_us);
        let (t0_us, t1_us) = (records[0].t_us, records[records.len() - 1].t_us);
        let data = AimRecord::encode_chunk(t0_us, &records).expect("chunk");
        c.execute(
            "UPDATE stream_chunk SET t0_us=?1,t1_us=?2,n=?3,codec='raw',data=?4
            WHERE chunk_index=3",
            params![t0_us, t1_us, records.len() as i64, data],
        )
        .expect("long chunk");
        c.execute_batch(
            "DELETE FROM stream_chunk WHERE chunk_index BETWEEN 4 AND 18;
            UPDATE stream_chunk SET chunk_index=-1 WHERE chunk_index=0;
            UPDATE stream_chunk SET chunk_index=0 WHERE chunk_index=1;
            UPDATE stream_chunk SET chunk_index=1 WHERE chunk_index=-1;",
        )
        .expect("other order");
    }
    let library = path.with_file_name("other.db");
    let (store, writer) = HistoryStore::open(library.clone()).expect("library");
    let answer = writer
        .import_session(file, ID.into(), OnConflict::Ask)
        .await
        .expect("import");
    assert_eq!(answer["status"], "imported");
    let c = Connection::open(&library).expect("reader");
    let times = chunk_times(&c);
    assert!(times[0].0 > times[1].0, "{times:?}");
    let longest = times.iter().map(|(t0, t1)| t1 - t0).max();
    assert!(longest > Some(10_000_000), "{times:?}");
    check_ranges(&c, count);
    writer.close().await.expect("closed");
    drop((store, writer, c));
    cleanup(&path);
}

/// An ended session with `shots` audio shots in 7.2 s each and samples from
/// its start to its end. The library has only this session.
async fn long_session(shots: usize) -> (PathBuf, Connection) {
    let path = temp_path("sample-work");
    let (store, writer) = HistoryStore::open(path.clone()).expect("library");
    let pitch_us = 7_200_000;
    let mut points = Vec::new();
    let mut list = Vec::new();
    for index in 0..shots {
        let start = index as i64 * pitch_us;
        points.extend((0..72_i64).map(|i| {
            let seq = (index as i64 * 72 + i) as u64;
            point(start + i * 100_000, i as f64 * 0.05, seq, start, i == 0)
        }));
        list.push(ShotView {
            episode_start_us: start,
            source: Some("audio".into()),
            ..legacy_shot(index + 1, start + 5_000_000, 0.5, 100)
        });
    }
    let request = SaveRequest {
        points,
        ..SaveRequest::new(snapshot(ID, "ended", list))
    };
    writer.commit(request).await.expect("saved");
    writer.close().await.expect("closed");
    drop((store, writer));
    let c = Connection::open(&path).expect("connection");
    (path, c)
}

/// The number of operations of the SQLite machine for `read`. It does not
/// depend on the computer or its load.
fn operations<T>(c: &mut Connection, read: impl FnOnce(&mut Connection) -> T) -> u64 {
    let count = Arc::new(AtomicU64::new(0));
    let counter = Arc::clone(&count);
    c.progress_handler(
        1,
        Some(move || {
            counter.fetch_add(1, Ordering::Relaxed);
            false
        }),
    )
    .expect("counter");
    read(c);
    c.progress_handler(1, None::<fn() -> bool>)
        .expect("no counter");
    count.load(Ordering::Relaxed)
}

/// NFR-PERF-017 "Work of a long session": four times the shots need at most
/// five times the operations. Before, each shot read all chunks from the
/// start of the session, and the metrics needed 13 times the operations.
#[tokio::test]
async fn nfr_perf_017_the_work_grows_with_the_length_of_the_session() {
    let mut work = Vec::new();
    for shots in [20, 80] {
        let (path, mut c) = long_session(shots).await;
        let metrics = operations(&mut c, |c| {
            let answer = metrics_rows(c, ID, 1000, None).expect("metrics");
            let rows = answer.expect("session")["rows"].take();
            let rows = rows.as_array().expect("rows").clone();
            assert_eq!(rows.len(), shots);
            assert!(rows.iter().all(|row| row["metrics"]["l_mm"].is_number()));
        });
        let recompute = operations(&mut c, |c| {
            let answer = recompute::run(c, ID, Some(1000)).expect("recompute");
            assert_eq!(answer["shots"], shots);
        });
        let delay = operations(&mut c, |c| {
            let answer = delay::run(c, ID, 5_000, None).expect("delay");
            assert_eq!(answer["moved"].as_array().map(Vec::len), Some(shots));
        });
        work.push([metrics, recompute, delay]);
        drop(c);
        cleanup(&path);
    }
    for (name, (short, long)) in ["metrics", "recompute", "delay"]
        .into_iter()
        .zip(work[0].into_iter().zip(work[1]))
    {
        eprintln!("{name}: {short} operations for 20 shots, {long} for 80 shots");
        assert!(long <= short * 5, "{name}: {short} and {long} operations");
    }
}
