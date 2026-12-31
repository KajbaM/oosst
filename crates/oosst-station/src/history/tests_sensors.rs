//! FR-SEN-004, FR-SEN-040: the stored sensor streams.

use super::{
    query::Rows, tests::snapshot, tests_backup::library, HistoryStore, HistoryWriter, Op,
    SaveRequest, SensorRecords,
};
use crate::sensors::{
    tests::{clock, force, stream},
    SensorBatch, SensorStream,
};
use oosst_core::stream::{decode_uniform_chunk, StreamKind, Timed, TriggerForceRecord};
use serde_json::{json, Value};
use std::sync::Arc;

/// Session time 0 on the sensor clock.
const OFFSET_US: i64 = 7_000_000;

/// A batch of 20 samples at 1000 Hz from session time `t_us`.
fn batch(stream: &Arc<SensorStream>, t_us: i64, lost_before: u64) -> SensorRecords {
    let mut clock = clock();
    clock.segment.t_us = OFFSET_US;
    let times = (0..20).map(|k| OFFSET_US + t_us + k * 1_000);
    SensorRecords {
        stream: Arc::clone(stream),
        batch: SensorBatch {
            first: 0,
            samples: Arc::new(force(times, 2.0)),
            clock,
        },
        offset_us: OFFSET_US,
        lost_before,
    }
}

async fn save(writer: &HistoryWriter, id: &str, status: &str, sensors: Vec<SensorRecords>) {
    let mut request = SaveRequest::new(snapshot(id, status, Vec::new()));
    request.streams.sensors = sensors;
    writer.commit(request).await.expect("saved");
}

fn streams(store: &HistoryStore, id: &str) -> Vec<Value> {
    let rows = store.session_rows(id, Rows::Streams).expect("rows");
    let rows = rows.expect("session").as_array().cloned();
    rows.expect("list")
}

/// The records of each stored chunk.
fn chunks(store: &HistoryStore, id: &str, stream: &Value) -> Vec<Vec<Timed<TriggerForceRecord>>> {
    let stream_id = stream["id"].as_str().expect("id");
    let bytes = store.stream_chunks(id, stream_id, (None, None), true);
    let bytes = bytes.expect("read").expect("stream");
    let (mut rest, mut chunks) = (bytes.as_slice(), Vec::new());
    while let Some((length, tail)) = rest.split_first_chunk::<4>() {
        let (chunk, tail) = tail.split_at(u32::from_le_bytes(*length) as usize);
        chunks.push(decode_uniform_chunk(chunk, 1_000.0).expect("chunk"));
        rest = tail;
    }
    chunks
}

/// FR-SEN-004: the samples, the device, the clock and the loss of a stream.
/// Samples from before the session start are not a part of it.
#[tokio::test]
async fn fr_sen_004_a_session_stores_the_samples_the_clock_and_the_loss() {
    let (path, store, writer) = library("sensor-streams");
    let force = stream(StreamKind::TriggerForce);
    let rows = |times: &[i64]| times.iter().map(|t| batch(&force, *t, 0)).collect();
    save(&writer, "s", "created", rows(&[-10_000, 10_000])).await;
    // The queue dropped 3 batches between the two saves.
    save(&writer, "s", "running", vec![batch(&force, 90_000, 60)]).await;
    // The open chunk is in the library before the end of the session.
    let list = streams(&store, "s");
    assert_eq!(list.len(), 1, "{list:?}");
    let times: Vec<Vec<i64>> = chunks(&store, "s", &list[0])
        .iter()
        .map(|chunk| chunk.iter().map(|row| row.t_us).collect())
        .collect();
    assert_eq!(times.len(), 2);
    assert_eq!(times[0], (0..30).map(|k| k * 1_000).collect::<Vec<_>>());
    assert_eq!(times[1][0], 90_000);
    save(&writer, "s", "paused", rows(&[110_000])).await;
    save(&writer, "s", "running", rows(&[500_000])).await;
    save(&writer, "s", "ended", rows(&[520_000])).await;
    let list = streams(&store, "s");
    assert_eq!(list.len(), 1, "{list:?}");
    let stored = chunks(&store, "s", &list[0]);
    let counts: Vec<usize> = stored.iter().map(Vec::len).collect();
    assert_eq!(counts, [30, 40, 40]);
    assert_eq!(list[0]["kind"], "trigger.force.v1");
    assert_eq!(list[0]["rate_hz"], 1_000.0);
    let source = &list[0]["source"];
    assert_eq!(
        (&source["adapter"], &source["device_id"]),
        (&json!("fake"), &json!("a"))
    );
    assert_eq!(list[0]["meta"]["lost_samples"], 60);
    let clock = &list[0]["clock"];
    assert_eq!(clock["segments"].as_array().map(Vec::len), Some(1));
    // The device time 0 is the session time 0.
    assert_eq!(clock["segments"][0]["t_us"], 0);
    assert_eq!(clock["offset_us"], -OFFSET_US);

    // A delete of the session deletes its sensor rows.
    writer.delete("s".into()).await.expect("deleted");
    let left: i64 = rusqlite::Connection::open(&path)
        .and_then(|c| {
            c.query_row(
                "SELECT (SELECT count(*) FROM stream)+(SELECT count(*) FROM stream_chunk)",
                [],
                |row| row.get(0),
            )
        })
        .expect("count");
    assert_eq!(left, 0);
    writer.close().await.expect("closed");
    drop((store, writer));
    let _ = std::fs::remove_dir_all(path.parent().expect("folder"));
}

/// FR-SEN-004, NFR-REL-017: after a panic of another operation, the session
/// goes on in the same stream row, and the row keeps its clock and its loss.
#[tokio::test]
async fn fr_sen_004_a_panic_of_the_writer_keeps_one_stream() {
    let (path, store, writer) = library("sensor-panic");
    let force = stream(StreamKind::TriggerForce);
    save(&writer, "s", "running", vec![batch(&force, 0, 5)]).await;
    writer.send(Op::Panic).await.expect_err("panic");
    save(&writer, "s", "ended", vec![batch(&force, 20_000, 2)]).await;
    let list = streams(&store, "s");
    assert_eq!(list.len(), 1, "{list:?}");
    let samples: usize = chunks(&store, "s", &list[0]).iter().map(Vec::len).sum();
    assert_eq!(samples, 40);
    assert_eq!(list[0]["meta"]["lost_samples"], 7);
    let clock = &list[0]["clock"];
    assert_eq!(clock["segments"].as_array().map(Vec::len), Some(2));
    writer.close().await.expect("closed");
    drop((store, writer));
    let _ = std::fs::remove_dir_all(path.parent().expect("folder"));
}

/// One batch of 20 samples of each kind, in the order of the kinds.
fn each_kind() -> Vec<SensorRecords> {
    use crate::sensors::Samples;
    use oosst_core::stream::{
        EcgRecord, HrBpmRecord, HrRrRecord, ImuRecord, RespRateRecord, RespRecord,
    };
    fn rows<R: Copy>(record: impl Fn(i16) -> R) -> Vec<Timed<R>> {
        let row = |k: i16| Timed {
            t_us: OFFSET_US + i64::from(k) * 1_000,
            record: record(k),
        };
        (0..20).map(row).collect()
    }
    let value = |k: i16| f32::from(k) * 0.25;
    [
        Samples::HrBpm(rows(|k| HrBpmRecord {
            bpm: 60 + k as u16,
            flags: 0,
        })),
        Samples::HrRr(rows(|k| HrRrRecord { rr_ms: value(k) })),
        Samples::Imu(rows(|k| ImuRecord {
            acc: [k, -k, 2048],
            gyro: [k, 0, -k],
        })),
        Samples::Resp(rows(|k| RespRecord { value: value(k) })),
        Samples::RespRate(rows(|k| RespRateRecord {
            per_min: value(k),
            flags: 0,
        })),
        Samples::TriggerForce(rows(|k| TriggerForceRecord { force_n: value(k) })),
        Samples::Ecg(rows(|k| EcgRecord { microvolts: k })),
    ]
    .into_iter()
    .map(|samples| {
        let mut records = batch(&stream(samples.kind()), 0, 0);
        records.batch.samples = Arc::new(samples);
        records
    })
    .collect()
}

/// Saves an ended session with a stream of each sensor kind.
pub(crate) async fn save_each_kind(writer: &HistoryWriter, id: &str) {
    save(writer, id, "ended", each_kind()).await;
}

/// The kind, the metadata and the chunks of each stream.
fn content(store: &HistoryStore, id: &str) -> Vec<(Value, Value, Value, Vec<u8>)> {
    let row = |stream: &Value| {
        let stream_id = stream["id"].as_str().expect("id");
        let bytes = store.stream_chunks(id, stream_id, (None, None), true);
        (
            stream["kind"].clone(),
            stream["source"].clone(),
            stream["clock"].clone(),
            bytes.expect("read").expect("stream"),
        )
    };
    streams(store, id).iter().map(row).collect()
}

/// FR-SEN-004, FR-DATA-004, FR-DATA-005: a session file keeps the streams of
/// each kind. Without the opt-in it has no physiological one.
#[tokio::test]
async fn fr_sen_004_a_session_file_has_the_stream_of_each_kind() {
    use super::archive::{export, OnConflict};
    let (path, store, writer) = library("sensor-export");
    save_each_kind(&writer, "s").await;
    let stored = content(&store, "s");
    assert_eq!(stored.len(), 7);
    assert!(stored.iter().all(|row| row.3.len() > 40), "{stored:?}");
    for (opt_in, count) in [(true, 7), (false, 2)] {
        let (other, other_store, other_writer) = library("sensor-import");
        let file = other.with_file_name("s.oosst");
        std::fs::write(&file, export(&path, "s", opt_in).expect("export")).expect("file");
        other_writer
            .import_session(file, "s".into(), OnConflict::Ask)
            .await
            .expect("import");
        let read = content(&other_store, "s");
        assert_eq!(read.len(), count);
        assert!(read.iter().all(|row| stored.contains(row)));
        other_writer.close().await.expect("closed");
        drop((other_store, other_writer));
        let _ = std::fs::remove_dir_all(other.parent().expect("folder"));
    }
    writer.close().await.expect("closed");
    drop((store, writer));
    let _ = std::fs::remove_dir_all(path.parent().expect("folder"));
}

/// FR-DATA-005, NFR-SEC-006: a normal session file has no heart rate. An
/// import of it into the library of the session keeps the stored one.
#[tokio::test]
async fn fr_data_005_an_import_keeps_the_stored_physiology_streams() {
    use super::archive::{export, OnConflict};
    let (path, store, writer) = library("sensor-replace");
    save_each_kind(&writer, "s").await;
    let stored = content(&store, "s");
    let file = path.with_file_name("s.oosst");
    let write = |change: &str| {
        std::fs::write(&file, export(&path, "s", false).expect("export")).expect("file");
        rusqlite::Connection::open(&file)
            .and_then(|connection| connection.execute_batch(change))
            .expect("change");
    };
    for (change, choice, status) in [
        ("", OnConflict::Ask, "identical"),
        ("UPDATE session SET title='x'", OnConflict::Ask, "conflict"),
        (
            "UPDATE session SET title='x'",
            OnConflict::Replace,
            "replaced",
        ),
    ] {
        write(change);
        let result = writer.import_session(file.clone(), "s".into(), choice);
        assert_eq!(result.await.expect("import")["status"], status, "{change}");
        // "Replace" can change the order of the streams.
        let read = content(&store, "s");
        assert_eq!(read.len(), stored.len(), "{status}");
        assert!(read.iter().all(|row| stored.contains(row)), "{status}");
    }
    writer.close().await.expect("closed");
    drop((store, writer));
    let _ = std::fs::remove_dir_all(path.parent().expect("folder"));
}
