//! The reads of the History library (NFR-PERF-013, FR-NET-008).

use super::{
    query::SessionFilter,
    results::ResultRange,
    tests::{legacy_shot, snapshot},
    tests_backup::library,
};
use rusqlite::Connection;
use serde_json::json;

/// NFR-PERF-013 "No read of all rows": a delete of a session or a shot
/// finds the rows of each other table that go away with it by an index.
/// The library of an earlier version has the same indexes after its update.
#[tokio::test]
async fn nfr_perf_013_each_cascade_has_an_index() {
    let (path, store, writer) = library("cascade-index");
    let c = Connection::open(&path).expect("library");
    let names = |sql: &str| -> Vec<String> {
        c.prepare(sql)
            .expect("query")
            .query_map([], |row| row.get(0))
            .expect("rows")
            .collect::<Result<_, _>>()
            .expect("names")
    };
    let mut checked = 0;
    for table in names("SELECT name FROM sqlite_master WHERE type='table'") {
        let keys = names(&format!(
            "SELECT \"from\" FROM pragma_foreign_key_list('{table}') WHERE on_delete='CASCADE'"
        ));
        let indexed = names(&format!(
            "SELECT c.name FROM pragma_index_list('{table}') i, pragma_index_info(i.name) c
            WHERE c.seqno=0"
        ));
        for key in keys {
            assert!(indexed.contains(&key), "{table}.{key} has no index");
            checked += 1;
        }
    }
    assert!(checked >= 10, "{checked} foreign keys");
    writer.close().await.expect("closed");
    drop((store, writer, c));
    let _ = std::fs::remove_dir_all(path.parent().expect("folder"));
}

/// NFR-PERF-013 "Same values": the session list reads only a part of the
/// stored texts, and its totals are the ones of the session.
#[tokio::test]
async fn nfr_perf_013_the_list_has_the_values_of_the_session() {
    let (path, store, writer) = library("list-values");
    let mut shots = vec![
        legacy_shot(1, 1_000_000, 1.0, 95),
        legacy_shot(2, 2_000_000, 0.0, 109),
    ];
    shots[0].metrics = Some(json!({"control_ms": 1000, "hold_mm": 3.5}));
    let mut session = snapshot("one", "ended", shots);
    session.preset_name = Some("Match 60".into());
    session.notes = "Wind".into();
    writer.save(session, Vec::new()).await.expect("saved");
    let detail = store.session("one").expect("read").expect("session");
    let list = store.sessions().expect("list");
    assert_eq!(list[0]["analysis"], detail["analysis"]);
    assert_eq!(list[0]["analysis"]["total_tenths"], 204);
    assert_eq!(list[0]["preset_name"], "Match 60");
    assert_eq!(list[0]["notes"], "Wind");
    let progress = store.progress().expect("progress");
    assert_eq!(progress[0]["shots"], 2);
    // FR-HIST-006
    assert_eq!(progress[0]["input_mode"], "simulator");
    assert_eq!(progress[0]["metrics"]["hold_mm"], 3.5);
    writer.close().await.expect("closed");
    drop((store, writer));
    let _ = std::fs::remove_dir_all(path.parent().expect("folder"));
}

/// After a target swap, the shots on two targets do not make one group.
#[tokio::test]
async fn fr_met_004_the_progress_mean_radius_uses_one_target() {
    let (path, store, writer) = library("progress-two-targets");
    let mut shots = vec![
        legacy_shot(1, 1_000_000, 0.0, 95),
        legacy_shot(2, 2_000_000, 2.0, 95),
        legacy_shot(3, 3_000_000, 100.0, 95),
        legacy_shot(4, 4_000_000, 104.0, 95),
    ];
    for shot in &mut shots[2..] {
        shot.target_id = "issf_25m_rapid_fire_pistol".into();
    }
    let session = snapshot("one", "ended", shots);
    writer.save(session, Vec::new()).await.expect("saved");
    let progress = store.progress().expect("progress");
    assert_eq!(progress[0]["result_shots"], 4);
    assert_eq!(progress[0]["mean_radius_mm"], 2.0);
    writer.close().await.expect("closed");
    drop((store, writer));
    let _ = std::fs::remove_dir_all(path.parent().expect("folder"));
}

/// FR-REP-013: the list has the name of the stored target. A damaged copy of
/// the target gives no name, and the list keeps the session.
#[tokio::test]
async fn fr_rep_013_the_list_has_the_name_of_the_target() {
    let (path, store, writer) = library("list-target-name");
    writer
        .save(snapshot("one", "ended", Vec::new()), Vec::new())
        .await
        .expect("saved");
    let c = Connection::open(&path).expect("library");
    let name = || store.sessions().expect("list")[0]["target_name"].clone();
    assert_eq!(name(), "10 m Air Pistol (ISSF)");
    for (stored, expected) in [
        (r#"{"name":"Club Žiga 25 m"}"#, json!("Club Žiga 25 m")),
        (r#"{"name":5}"#, json!(null)),
        ("7", json!(null)),
        ("{damaged", json!(null)),
    ] {
        c.execute("UPDATE session SET target_json=?1", [stored])
            .expect("changed");
        assert_eq!(name(), expected, "{stored}");
        assert_eq!(store.sessions().expect("list")[0]["id"], "one", "{stored}");
    }
    writer.close().await.expect("closed");
    drop((store, writer, c));
    let _ = std::fs::remove_dir_all(path.parent().expect("folder"));
}

/// FR-HUB-011, FR-HUB-026: the results have the sessions that started in the
/// range (with `from`, without `to`), and each one has its input source.
#[tokio::test]
async fn fr_hub_026_the_results_have_the_input_source() {
    let (path, store, writer) = library("results-source");
    let c = Connection::open(&path).expect("library");
    for (id, input, started) in [
        ("before", "camera", "2026-12-28T22:59:59.999Z"),
        ("first", "camera", "2026-12-28T23:00:00.000Z"),
        ("last", "simulator", "2026-12-29T22:59:59.999Z"),
        ("after", "camera", "2026-12-29T23:00:00.000Z"),
    ] {
        let mut session = snapshot(id, "ended", vec![legacy_shot(1, 1_000_000, 1.0, 95)]);
        session.input_mode = input.into();
        writer.save(session, Vec::new()).await.expect("saved");
        c.execute(
            "UPDATE session SET started_utc=?1 WHERE id=?2",
            [started, id],
        )
        .expect("time");
    }
    let day = ResultRange {
        from: "2026-12-28T23:00:00.000Z".into(),
        to: "2026-12-29T23:00:00.000Z".into(),
    };
    let results = store.results(&day).expect("results");
    let sessions = results["sessions"].as_array().expect("sessions");
    let found: Vec<_> = sessions
        .iter()
        .map(|session| (&session["id"], &session["input_mode"]))
        .collect();
    assert_eq!(
        found,
        [
            (&json!("last"), &json!("simulator")),
            (&json!("first"), &json!("camera"))
        ]
    );
    assert_eq!(results["unreadable"], 0);
    writer.close().await.expect("closed");
    drop((store, writer, c));
    let _ = std::fs::remove_dir_all(path.parent().expect("folder"));
}

/// FR-NET-008 "Text filter": `%`, `_` and `\` in the filter `q` stand for
/// themselves.
#[tokio::test]
async fn fr_net_008_the_text_filter_finds_the_exact_text() {
    let (path, store, writer) = library("text-filter");
    for (id, title) in [("a", "100% dry"), ("b", "100 dry"), ("c", r"x_y\z")] {
        let mut session = snapshot(id, "ended", Vec::new());
        session.title = title.into();
        writer.save(session, Vec::new()).await.expect("saved");
    }
    let found = |text: &str| -> Vec<String> {
        let filter = SessionFilter {
            q: Some(text.into()),
            ..SessionFilter::default()
        };
        let page = store.list_sessions(&filter).expect("page");
        let mut ids: Vec<String> = page["sessions"]
            .as_array()
            .expect("sessions")
            .iter()
            .map(|session| session["id"].as_str().expect("id").to_owned())
            .collect();
        ids.sort();
        ids
    };
    assert_eq!(found("100"), ["a", "b"]);
    assert_eq!(found("0%"), ["a"]);
    assert_eq!(found("_"), ["c"]);
    assert_eq!(found(r"Y\Z"), ["c"]);
    assert_eq!(found("%"), ["a"]);
    writer.close().await.expect("closed");
    drop((store, writer));
    let _ = std::fs::remove_dir_all(path.parent().expect("folder"));
}
