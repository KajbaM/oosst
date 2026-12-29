//! The reads of a part of a stored session (FR-NET-008, docs/17 §4.5,
//! §4.6).

use super::ranges::{PartStatistics, Scope};
use super::tests::{cleanup, legacy_shot, point, snapshot, temp_path};
use super::*;
use crate::ShotView;
use oosst_core::session::ShotKind;
use oosst_core::vision::flags;

const RESULTS: [ShotKind; 3] = [ShotKind::Match, ShotKind::Sighter, ShotKind::Practice];

/// A shot of the engine run `run` in the series `series`.
fn shot(number: usize, run: usize, kind: ShotKind, series: u32, tenths: u16) -> ShotView {
    let mut shot = legacy_shot(number, number as i64 * 1_000_000, 1.0, tenths);
    shot.run = Some(run);
    shot.kind = kind;
    shot.series_index = series;
    shot
}

/// The numbers of shots and the total in tenths.
fn totals(store: &HistoryStore, scope: &Scope, kinds: &[ShotKind]) -> Option<(usize, u64)> {
    match store.part_statistics("parts", scope, kinds, 1000) {
        Ok(PartStatistics::Found(statistics)) => Some((statistics.shots, statistics.total_tenths)),
        Ok(PartStatistics::NoPart) => None,
        Ok(PartStatistics::NoSession) => panic!("no session"),
        Err(error) => panic!("{error}"),
    }
}

/// FR-NET-008, FR-MET-005: the statistics cover the shots of the scope and
/// of the kinds. An excluded shot and a calibration shot are not in them.
#[tokio::test]
async fn fr_net_008_statistics_of_a_series_and_of_shot_kinds() {
    let path = temp_path("parts");
    let (store, writer) = HistoryStore::open(path.clone()).expect("database");
    let mut excluded = shot(5, 1, ShotKind::Match, 1, 10);
    excluded.status = serde_json::from_value(json!("excluded")).expect("status");
    let shots = vec![
        shot(1, 0, ShotKind::Sighter, 1, 90),
        shot(2, 1, ShotKind::Match, 1, 100),
        shot(3, 1, ShotKind::Match, 1, 101),
        shot(4, 1, ShotKind::Match, 2, 105),
        excluded,
        shot(6, 1, ShotKind::Calibration, 2, 50),
    ];
    writer
        .save(snapshot("parts", "ended", shots), Vec::new())
        .await
        .expect("save");
    let session = totals(&store, &Scope::Session, &RESULTS);
    assert_eq!(session, Some((4, 396)));
    let only = |kind| totals(&store, &Scope::Session, &[kind]);
    assert_eq!(only(ShotKind::Match), Some((3, 306)));
    assert_eq!(only(ShotKind::Sighter), Some((1, 90)));
    // The number of a series follows the kinds of the request.
    let series = |number, kinds: &[ShotKind]| totals(&store, &Scope::Series(number), kinds);
    assert_eq!(series(1, &RESULTS), Some((1, 90)));
    assert_eq!(series(2, &RESULTS), Some((2, 201)));
    assert_eq!(series(1, &[ShotKind::Match]), Some((2, 201)));
    assert_eq!(series(2, &[ShotKind::Match]), Some((1, 105)));
    assert_eq!(series(4, &RESULTS), None);
    // The id of a phase is a phase of this session only.
    Connection::open(&path)
        .expect("library")
        .execute(
            "INSERT INTO phase(id,session_id,kind,\"index\",params_json)
            VALUES('sighting','parts','sighting',0,'{}'),('match','parts','match',1,'{}')
            ON CONFLICT(session_id,\"index\") DO UPDATE SET id=excluded.id",
            [],
        )
        .expect("phases");
    let phase = |id: &str| totals(&store, &Scope::Phase(id.to_owned()), &RESULTS);
    assert_eq!(phase("sighting"), Some((1, 90)));
    assert_eq!(phase("match"), Some((3, 306)));
    assert_eq!(phase("other"), None);
    assert!(matches!(
        store.part_statistics("unknown", &Scope::Session, &RESULTS, 1000),
        Ok(PartStatistics::NoSession)
    ));
    drop((writer, store));
    cleanup(&path);
}

/// FR-NET-008: the stored samples of a time range, over more than one
/// chunk. A trace break is a record without a position. A version-1 session
/// gives the same form.
#[tokio::test]
async fn fr_net_008_stored_samples_of_a_time_range() {
    let path = temp_path("range");
    let (store, writer) = HistoryStore::open(path.clone()).expect("database");
    let points = (0..300)
        .map(|i| point(i * 10_000, i as f64, i as u64, 0, i == 120))
        .collect();
    writer
        .save(snapshot("range", "running", Vec::new()), points)
        .await
        .expect("save");
    let read = |from, to| store.aim_records("range", from, to).expect("read");
    let all = read(i64::MIN, i64::MAX).expect("session");
    assert_eq!(all.len(), 301);
    let part = read(1_190_000, 1_210_000).expect("session");
    let form: Vec<(i64, bool, u16)> = part
        .iter()
        .map(|record| (record.t_us, record.x_mm.is_nan(), record.flags))
        .collect();
    assert_eq!(
        form,
        [
            (1_190_000, false, flags::VALID),
            (1_200_000, true, flags::REJECTED),
            (1_200_000, false, flags::VALID),
            (1_210_000, false, flags::VALID),
        ]
    );
    assert_eq!((part[3].x_mm, part[3].y_mm), (121.0, -121.0));
    assert_eq!(read(9_000_000, i64::MAX), Some(Vec::new()));
    assert_eq!(store.aim_records("unknown", 0, 1).expect("read"), None);

    // The same samples as version-1 rows.
    let connection = Connection::open(&path).expect("library");
    connection
        .execute_batch("DELETE FROM stream_chunk; DELETE FROM stream;")
        .expect("no stream");
    for index in 0..300_i64 {
        connection
            .execute(
                "INSERT INTO aim_sample(session_id,seq,t_us,episode_start_us,x_mm,y_mm,break_before)
                VALUES('range',?1,?2,0,?3,-?3,?4)",
                rusqlite::params![index, index * 10_000, index as f64, index == 120],
            )
            .expect("row");
    }
    let old = read(1_190_000, 1_210_000).expect("session");
    // NaN is not equal to NaN, so the test compares the text.
    assert_eq!(format!("{old:?}"), format!("{part:?}"));
    drop((writer, store));
    cleanup(&path);
}
