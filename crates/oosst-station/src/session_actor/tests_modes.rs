//! Mode tests of the session actor: the snapshot keeps the elimination
//! points (FR-MOD-006), and the stored summary keeps the ISSF-conformity
//! reasons (FR-MOD-007). Both use short custom presets (design decision 8).

use super::tests::{act, spec, with_preset};
use super::tests_runtime::camera_shot;
use super::*;
use crate::presets;
use crate::session_api::default_target;

/// An actor that runs the custom preset `document` on a manual clock.
fn custom_actor(document: Value) -> Actor {
    let id = presets::custom_id();
    let (preset, _) = presets::checked(document, &id).expect("valid preset");
    let (events, _) = broadcast::channel(1 << 16);
    let mut actor = Actor::new(events);
    let mut session = with_preset(spec("modes", &default_target(), "simulator"), &id);
    session.preset = Some(Box::new(preset));
    actor.new_session(session).expect("session");
    actor.set_manual_clock(0);
    actor
}

/// One `final_stage` phase with three single-shot windows and an
/// elimination point after match shot 2.
fn short_final() -> Value {
    json!({
        "schema": "oosst.preset.v1",
        "id": "short_final",
        "name": "Short final",
        "discipline": "*",
        "scoring_totals": "decimal",
        "start": "auto",
        "pause_stops_timer": true,
        "auto_end": true,
        "phases": [{
            "kind": "final_stage",
            "label": "Elimination stage",
            "shot_kind": "match",
            "duration_s": null,
            "max_shots": null,
            "series_size": 1,
            "accept_shots": true,
            "windows": {
                "type": "final_series",
                "load_to_start_s": 1,
                "between_s": 1,
                "stages": [
                    {"shots": 1, "time_s": 5},
                    {"shots": 1, "time_s": 5},
                    {"shots": 1, "time_s": 5}
                ],
                "elimination_after_shots": [2]
            },
            "end_when": ["shots"],
            "out_of_window_policy": "flag",
            "signals": []
        }]
    })
}

/// One timed match phase of 60 s with a quota of 5 shots.
fn short_match() -> Value {
    json!({
        "schema": "oosst.preset.v1",
        "id": "short_match",
        "name": "Short match",
        "discipline": "*",
        "scoring_totals": "integer",
        "start": "auto",
        "pause_stops_timer": true,
        "auto_end": true,
        "phases": [{
            "kind": "match",
            "label": "Match",
            "shot_kind": "match",
            "duration_s": 60,
            "max_shots": 5,
            "series_size": 5,
            "accept_shots": true,
            "windows": null,
            "end_when": ["time", "shots", "manual"],
            "out_of_window_policy": "flag",
            "signals": []
        }]
    })
}

/// FR-MOD-006: the snapshot keeps the elimination points, so a client that
/// connects late or reloads gets them (design decision 9). The stored
/// snapshot keeps them too.
#[test]
fn fr_mod_006_snapshot_keeps_elimination_points() {
    let mut actor = custom_actor(short_final());
    camera_shot(&mut actor, 3_000_000, 1.0).expect("shot 1");
    actor.sync_snapshot();
    assert!(actor.snapshot.elimination_points.is_empty());
    camera_shot(&mut actor, 10_000_000, 1.0).expect("shot 2");
    camera_shot(&mut actor, 17_000_000, 1.0).expect("shot 3");
    actor.sync_snapshot();
    assert_eq!(actor.snapshot.elimination_points, vec![2]);
    let stored = serde_json::to_value(&actor.snapshot).expect("snapshot JSON");
    assert_eq!(stored["elimination_points"], json!([2]));
    let reloaded: Snapshot = serde_json::from_value(stored).expect("stored snapshot");
    assert_eq!(reloaded.elimination_points, vec![2]);
    // A snapshot stored before the field existed reads an empty list (A12).
    let mut older = serde_json::to_value(Snapshot::default()).expect("JSON");
    older
        .as_object_mut()
        .expect("object")
        .remove("elimination_points");
    let older: Snapshot = serde_json::from_value(older).expect("older snapshot");
    assert!(older.elimination_points.is_empty());
}

/// FR-MOD-007: a pause and a time extension in a timed match phase make the
/// session not ISSF-conform. The stored summary, which the History reads,
/// keeps each reason.
#[tokio::test]
async fn fr_mod_007_history_summary_keeps_the_conformity_reasons() {
    let folder = std::env::temp_dir().join(format!("oosst-conformity-{}", uuid::Uuid::now_v7()));
    let path = folder.join("oosst.db");
    let (store, writer) = history::HistoryStore::open(path).expect("database");
    let mut actor = custom_actor(short_match());
    camera_shot(&mut actor, 2_000_000, 1.0).expect("match shot");
    act(&mut actor, "session.pause").expect("pause");
    actor.set_manual_clock(4_000_000);
    act(&mut actor, "session.resume").expect("resume");
    actor
        .action("timer.extend", &json!({"seconds": 10}))
        .expect("extend");
    act(&mut actor, "session.end").expect("end");
    let mut saved = Saved {
        snapshot: Snapshot::default(),
        engine: None,
    };
    commit_history(&mut actor, Some(&writer), &mut saved)
        .await
        .expect("saved");
    let id = actor.snapshot.session_id.clone().expect("session id");
    let session = store.session_meta(&id).expect("read").expect("session row");
    let summary = &session["summary"];
    assert_eq!(summary["issf_conform"], false, "{summary}");
    assert_eq!(
        summary["nonconformities"],
        json!([
            {"paused_timed_match": {"step": 0}},
            {"time_extended": {"step": 0}}
        ]),
        "{summary}"
    );
    drop((writer, store));
    let _ = std::fs::remove_dir_all(&folder);
}
