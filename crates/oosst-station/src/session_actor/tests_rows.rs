//! Shared shot rows (NFR-REL-002, FR-DATA-002, OpenSpec change
//! `shot-work-flat` design D5 and D6): a copy of the snapshot copies
//! pointers, its JSON does not change, and a full write formats only the
//! changed shot rows, with the same stored rows as a full rewrite.

use super::tests_flush::{camera_actor, feed, library, row_dump};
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

/// `shot-work-flat` task 4.1 and `session-shots-from-rows` design D4: the
/// `snapshot_json` text of a full write is `serde_json::to_string` of the
/// snapshot with an empty shot list (A12, ADR-024), or with its shot list
/// when the shots are not in time order, for a sequence of full
/// writes with unchanged, changed, removed and added shots, a title with
/// the text of an empty shot list, and a snapshot without shots.
#[test]
fn nfr_rel_002_snapshot_json_from_kept_shot_texts_is_unchanged() {
    let (mut actor, origin) = camera_actor();
    session(&mut actor, origin, 6);
    let mut first = actor.snapshot.clone();
    first.title = r#"Title "shots":[] {"shots":[1]}"#.to_owned();
    let mut changed = first.clone();
    Arc::make_mut(&mut changed.shots[3]).x_mm += 0.25;
    let mut removed = changed.clone();
    removed.shots.remove(1);
    let mut added = removed.clone();
    let mut extra_shot = (*added.shots[0]).clone();
    extra_shot.number = 99;
    added.shots.push(Arc::new(extra_shot));
    let empty = Snapshot {
        shots: Vec::new(),
        ..first.clone()
    };
    let snapshots = [&first, &first, &changed, &removed, &added, &empty, &first];
    let texts = history::snapshot_texts(&snapshots);
    for (index, (text, snapshot)) in texts.iter().zip(snapshots).enumerate() {
        // `added` has shot 99 at the time of shot 1, after the last shot:
        // the read cannot give this order, so the text keeps the list.
        let stored = if index == 4 {
            snapshot.clone()
        } else {
            Snapshot {
                shots: Vec::new(),
                ..snapshot.clone()
            }
        };
        assert_eq!(
            *text,
            serde_json::to_string(&stored).expect("json"),
            "snapshot {index}"
        );
    }
}

/// `shot-work-flat` task 4.1: the link of the shot rows to their episodes
/// checks only the shot rows that wait for a link. The episodes of the
/// last shots come one write later than the shots (the post-shot window),
/// and the shot rows of the later writes are the same records, so only the
/// list of waiting rows can link them. The stored rows equal the rows of a
/// full rewrite, which checks all shot rows.
#[tokio::test]
async fn fr_data_002_link_checks_only_waiting_shot_rows_with_the_same_result() {
    let path = library("links");
    let (store, writer) = history::HistoryStore::open(path.clone()).expect("database");
    let (mut actor, origin) = camera_actor();
    let mut t_us = session(&mut actor, origin, 1);
    let mut saved = Saved::default();
    commit_history(&mut actor, Some(&writer), &mut saved)
        .await
        .expect("first write");
    for number in 0..8 {
        t_us = super::tests_patch::shot(&mut actor, origin, t_us, f64::from(number % 3));
        actor.run_patch_now();
    }
    // The post-shot window of the last shot ends.
    feed(&mut actor, origin, t_us, t_us + 3_000_000);
    let last = actor.snapshot.clone();
    let shots_with_episode = |snapshot: &Snapshot| {
        snapshot
            .shots
            .iter()
            .filter(|shot| shot.episode_id.is_some())
            .count()
    };
    assert!(shots_with_episode(&last) >= 4, "the session has episodes");
    // The same shot records, without the episodes of the last 3 shots.
    let mut early = last.clone();
    let late: Vec<u64> = last
        .shots
        .iter()
        .rev()
        .filter_map(|shot| shot.episode_id)
        .take(3)
        .collect();
    early.episodes.retain(|episode| !late.contains(&episode.id));
    let extra = actor.storage_extra();
    // The first sync of a writer checks all shot rows.
    assert_eq!(
        history::link_waits(&path, &[&early, &early, &last, &last], &extra),
        vec![3, 3, 0, 0]
    );
    let stored = row_dump(&path);
    history::full_row_rewrite(&path, &last, &extra);
    assert_eq!(row_dump(&path), stored);
    let connection = rusqlite::Connection::open(&path).expect("reader");
    let unlinked: i64 = connection
        .query_row(
            "SELECT count(*) FROM shot WHERE episode_id IS NULL
                AND json_extract(snapshot_json,'$.episode_id') IS NOT NULL",
            [],
            |row| row.get(0),
        )
        .expect("count");
    assert_eq!(unlinked, 0);
    drop((writer, store));
    let _ = std::fs::remove_dir_all(path.parent().expect("folder"));
}

/// `session-shots-from-rows` task 1.1 (NFR-REL-002, design D2 and D6): a
/// read of a stored session gives the snapshot of the last full write, in
/// the old form (the session row has the shot list) and in the new form
/// (the session row has an empty shot list, and the shots come from the
/// shot rows). The session has an undone, a deleted and an excluded shot,
/// episodes, and a light write after the last full write.
#[tokio::test]
async fn nfr_rel_002_read_snapshot_equals_the_saved_snapshot() {
    let path = library("read-snapshot");
    let (store, writer) = history::HistoryStore::open(path.clone()).expect("database");
    let (mut actor, origin) = camera_actor();
    let t_us = session(&mut actor, origin, 8);
    actor.action("shot.undo", &json!({})).expect("undo");
    for (name, shot) in [("shot.delete", 2), ("shot.exclude", 4)] {
        let id = actor.snapshot.shots[shot].id;
        actor.action(name, &json!({"shot_id": id})).expect(name);
    }
    let mut saved = Saved::default();
    commit_history(&mut actor, Some(&writer), &mut saved)
        .await
        .expect("full write");
    feed(&mut actor, origin, t_us, t_us + 1_000_000);
    periodic_write(&mut actor, Some(&writer), &mut saved)
        .await
        .expect("light write");
    assert!(
        !saved.snapshot.episodes.is_empty(),
        "the session has episodes"
    );
    let id = saved.snapshot.session_id.clone().expect("session id");
    let expected = serde_json::to_string(&*saved.snapshot).expect("json");
    let list = store.sessions().expect("list")[0]["analysis"].clone();
    let read = |label: &'static str| {
        let writer = writer.clone();
        let id = id.clone();
        async move {
            let snapshot = writer
                .stored_snapshot(id)
                .await
                .expect("read")
                .expect("stored");
            (label, serde_json::to_string(&snapshot).expect("json"))
        }
    };
    let (label, text) = read("old form").await;
    assert_eq!(text, expected, "{label}");
    // The new form: the session row without the shot list.
    let rest = serde_json::to_string(&Snapshot {
        shots: Vec::new(),
        ..(*saved.snapshot).clone()
    })
    .expect("rest");
    rusqlite::Connection::open(&path)
        .expect("library")
        .execute(
            "UPDATE session SET snapshot_json=?1 WHERE id=?2",
            rusqlite::params![rest, id],
        )
        .expect("new form");
    let (label, text) = read("new form").await;
    assert_eq!(text, expected, "{label}");
    let detail = store.session(&id).expect("detail").expect("stored");
    assert_eq!(
        detail["snapshot"],
        serde_json::from_str::<Value>(&expected).expect("value")
    );
    assert_eq!(store.sessions().expect("list")[0]["analysis"], list);
    drop((writer, store));
    let _ = std::fs::remove_dir_all(path.parent().expect("folder"));
}
