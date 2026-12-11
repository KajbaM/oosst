//! Shared shot rows (NFR-REL-002, FR-DATA-002, OpenSpec change
//! `shot-work-flat` design D5 and D6): a copy of the snapshot copies
//! pointers, its JSON does not change, and a full write formats only the
//! changed shot rows, with the same stored rows as a full rewrite.

use super::tests_flush::{camera_actor, library, row_dump};
use super::tests_patch::session;
use super::*;

#[test]
fn nfr_rel_002_shared_shot_rows_keep_the_snapshot_json() {
    let (mut actor, origin) = camera_actor();
    session(&mut actor, origin, 5);
    let snapshot = actor.snapshot.clone();
    let plain: Vec<ShotView> = snapshot.shots.iter().map(|shot| (**shot).clone()).collect();
    let json = serde_json::to_value(&snapshot).expect("json");
    assert_eq!(
        json["shots"],
        serde_json::to_value(&plain).expect("plain json")
    );
    let back: Snapshot = serde_json::from_value(json.clone()).expect("read back");
    assert_eq!(serde_json::to_value(&back).expect("json again"), json);
    // A copy shares each shot; a change makes a new record for one shot.
    let mut copy = snapshot.clone();
    Arc::make_mut(&mut copy.shots[2]).x_mm += 1.0;
    for (index, (old, new)) in snapshot.shots.iter().zip(&copy.shots).enumerate() {
        assert_eq!(Arc::ptr_eq(old, new), index != 2, "shot {index}");
    }
    assert_eq!(snapshot.shots[2].x_mm + 1.0, copy.shots[2].x_mm);
}

#[tokio::test]
async fn fr_data_002_full_write_stores_only_changed_rows_with_the_same_result() {
    let path = library("rows");
    let (store, writer) = history::HistoryStore::open(path.clone()).expect("database");
    let (mut actor, origin) = camera_actor();
    session(&mut actor, origin, 12);
    let mut saved = Saved::default();
    commit_history(&mut actor, Some(&writer), &mut saved)
        .await
        .expect("full write");
    let first = actor.snapshot.clone();
    let mut second = first.clone();
    Arc::make_mut(&mut second.shots[5]).x_mm += 0.5;
    let extra = actor.storage_extra();
    let count = first.shots.len();
    assert_eq!(
        history::shot_formats(&path, &[&first, &first, &second], &extra),
        vec![count, 0, 1]
    );
    let stored = row_dump(&path);
    history::full_row_rewrite(&path, &second, &extra);
    assert_eq!(row_dump(&path), stored);
    drop((writer, store));
    let _ = std::fs::remove_dir_all(path.parent().expect("folder"));
}
