//! FR-COACH-005: the `annotation.add`, `annotation.edit` and
//! `annotation.delete` commands over real sockets (docs/17 §3.7, §3.9).
//! The session actor stores each change and sends it on the `notes`
//! channel to every client.

use super::*;
use crate::access::Role;
use crate::history::{query::Rows, HistoryStore};

/// A coach station with a library and a running simulator session.
async fn coach_station(folder: &std::path::Path) -> Station {
    let history = HistoryStore::open(folder.join("oosst.db")).expect("library");
    let camera = camera::CameraSettingsStore::with_audio_test_history(Instant::now());
    let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
    station_build(
        HubConfig::default(),
        Some("simulator"),
        Arc::new(camera),
        Some(Role::Coach),
        listener,
        None,
        Some(history),
    )
    .await
}

fn cmd(id: &str, name: &str, args: Value) -> Value {
    json!({"type": "cmd", "id": id, "data": {"name": name, "args": args}})
}

/// Reads until a `notes` message arrives.
async fn next_note(client: &mut Client) -> Value {
    let deadline = tokio::time::Instant::now() + Duration::from_secs(2);
    loop {
        let message = tokio::time::timeout_at(deadline, client.next_json())
            .await
            .expect("notes message in time")
            .expect("open socket");
        if message["ch"] == "notes" {
            return message;
        }
    }
}

#[tokio::test]
async fn fr_coach_005_annotation_add_edit_delete_on_the_notes_channel() {
    let folder = std::env::temp_dir().join(format!("oosst-ws-notes-{}", uuid::Uuid::now_v7()));
    let station = coach_station(&folder).await;
    let mut writer = Client::connect(&station, None).await;
    let mut other = Client::connect(&station, None).await;
    // `sim.*` is for the owner only: the test sends it to the actor.
    let (reply, shot) = oneshot::channel();
    let name = "sim.shot".to_owned();
    let args = json!({});
    station
        .commands
        .send(Command::Action { name, args, reply })
        .await
        .expect("shot");
    shot.await.expect("reply").expect("simulated shot");

    // A quick tag on shot 1: the ack and every client get the row.
    let ack = writer
        .request(cmd(
            "a",
            "annotation.add",
            json!({"shot_id": 0, "text": "flinch"}),
        ))
        .await;
    assert_eq!(ack["data"]["ok"], true, "{ack}");
    let tag = ack["data"]["result"].clone();
    assert_eq!(tag["text"], "flinch", "{tag}");
    assert_eq!(tag["shot_number"], 1, "{tag}");
    assert!(tag["shot_id"].is_string(), "{tag}");
    assert_eq!(tag["author_role"], "coach", "{tag}");
    assert_eq!(tag["client_name"], "Protocol test", "{tag}");
    let note = next_note(&mut other).await;
    assert_eq!(note["type"], "annotation.created", "{note}");
    assert_eq!(note["data"], tag, "{note}");
    let tag_id = tag["id"].as_str().expect("id").to_owned();

    // A note without a shot gets the current session time.
    let ack = writer
        .request(cmd("b", "annotation.add", json!({"text": "Breathing"})))
        .await;
    assert_eq!(ack["data"]["ok"], true, "{ack}");
    let free = ack["data"]["result"].clone();
    assert!(free["shot_id"].is_null(), "{free}");
    assert!(
        free["t_us"].as_i64().is_some_and(|t_us| t_us >= 0),
        "{free}"
    );
    assert_eq!(next_note(&mut other).await["data"], free);

    // Edit and delete go to every client.
    let ack = writer
        .request(cmd(
            "e",
            "annotation.edit",
            json!({"id": tag_id, "text": "late"}),
        ))
        .await;
    assert_eq!(ack["data"]["ok"], true, "{ack}");
    let note = next_note(&mut other).await;
    assert_eq!(note["type"], "annotation.updated", "{note}");
    assert_eq!(note["data"]["text"], "late", "{note}");
    assert_eq!(note["data"]["shot_number"], 1, "{note}");
    let ack = writer
        .request(cmd("d", "annotation.delete", json!({ "id": tag_id })))
        .await;
    assert_eq!(ack["data"]["ok"], true, "{ack}");
    let note = next_note(&mut other).await;
    assert_eq!(note["type"], "annotation.deleted", "{note}");
    assert_eq!(note["data"]["id"], tag_id.as_str(), "{note}");

    // Refused commands change nothing.
    for (args, code) in [
        (json!({"text": ""}), "invalid_args"),
        (json!({"text": "n".repeat(2001)}), "invalid_args"),
        (json!({"shot_id": 99, "text": "x"}), "not_found"),
    ] {
        let ack = writer.request(cmd("r", "annotation.add", args)).await;
        assert_eq!(ack["data"]["error"]["code"], code, "{ack}");
    }
    let ack = writer
        .request(cmd(
            "r",
            "annotation.edit",
            json!({"id": tag_id, "text": "x"}),
        ))
        .await;
    assert_eq!(ack["data"]["error"]["code"], "not_found", "{ack}");

    // The library holds the one note that is left.
    let (reply, result) = oneshot::channel();
    station
        .commands
        .send(Command::Snapshot(reply))
        .await
        .expect("snapshot");
    let session_id = result.await.expect("reply").session_id.expect("session");
    let store = station.state.history.clone().expect("library");
    let rows = store
        .session_rows(&session_id, Rows::Annotations)
        .expect("rows")
        .expect("session");
    assert_eq!(rows, json!([free]));
    drop(station);
    let _ = std::fs::remove_dir_all(folder);
}

#[tokio::test]
async fn fr_coach_005_viewer_cannot_write_an_annotation() {
    let camera = camera::CameraSettingsStore::with_audio_test_history(Instant::now());
    let station = station_as(
        HubConfig::default(),
        Some("simulator"),
        Arc::new(camera),
        Some(Role::Viewer),
    )
    .await;
    let mut viewer = Client::connect(&station, None).await;
    for name in ["annotation.add", "annotation.edit", "annotation.delete"] {
        let ack = viewer
            .request(cmd("v", name, json!({"id": "x", "text": "x"})))
            .await;
        assert_eq!(ack["data"]["error"]["code"], "not_allowed", "{ack}");
    }
}
