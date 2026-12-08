//! Session metadata through the session actor (FR-SES-008, docs/17 §3.7):
//! `session.new` and `session.update` change the snapshot, the session row
//! and the `state` message that every client gets.

use super::tests::spec;
use super::*;
use crate::session_api::default_target;

async fn update(commands: &mpsc::Sender<Command>, args: Value) -> Result<(), CommandError> {
    let (reply, result) = oneshot::channel();
    commands
        .send(Command::Action {
            name: "session.update".into(),
            args,
            reply,
        })
        .await
        .expect("action");
    result.await.expect("reply")
}

async fn current(commands: &mpsc::Sender<Command>) -> Snapshot {
    let (reply, result) = oneshot::channel();
    commands
        .send(Command::Snapshot(reply))
        .await
        .expect("snapshot");
    result.await.expect("reply")
}

/// The data of the next `state` message with `notes == expected`.
async fn state_with_notes(events: &mut broadcast::Receiver<ServerEvent>, expected: &str) -> Value {
    let deadline = tokio::time::Instant::now() + Duration::from_secs(5);
    loop {
        let event = tokio::time::timeout_at(deadline, events.recv())
            .await
            .expect("state in time")
            .expect("open channel");
        let data = event.value();
        if event.kind == "state" && data["notes"] == expected {
            return data;
        }
    }
}

#[tokio::test]
async fn fr_ses_008_session_update_changes_the_snapshot_and_the_row() {
    let path = std::env::temp_dir().join(format!("oosst-meta-{}.db", uuid::Uuid::now_v7()));
    let (store, writer) = history::HistoryStore::open(path).expect("database");
    let (commands, receiver) = mpsc::channel(64);
    let (events, _) = broadcast::channel(4096);
    let mut listener = events.subscribe();
    let actor = tokio::spawn(run_actor_with_history(receiver, events, Some(writer)));
    let mut new = spec("Metadata", &default_target(), "simulator");
    new.notes = "Before".into();
    new.tags = vec!["start".into()];
    new.conditions = BTreeMap::from([("location".into(), "Range 2".into())]);
    let (reply, result) = oneshot::channel();
    commands
        .send(Command::NewSession { spec: new, reply })
        .await
        .expect("new session");
    result.await.expect("reply").expect("created");
    let id = current(&commands).await.session_id.expect("id");
    let row = store.session_meta(&id).expect("read").expect("row");
    assert_eq!(row["notes"], "Before", "{row}");
    assert_eq!(row["tags"], json!(["start"]), "{row}");
    assert_eq!(row["conditions"], json!({"location": "Range 2"}), "{row}");

    update(
        &commands,
        json!({"notes": "Windy", "tags": ["wind", "morning"], "conditions": {"temperature": "18 C"}}),
    )
    .await
    .expect("update");
    let state = state_with_notes(&mut listener, "Windy").await;
    assert_eq!(state["tags"], json!(["wind", "morning"]), "{state}");
    assert_eq!(state["title"], "Metadata", "{state}");
    let snapshot = current(&commands).await;
    assert_eq!(snapshot.notes, "Windy");
    assert_eq!(snapshot.tags, ["wind", "morning"]);
    assert_eq!(
        snapshot.conditions,
        BTreeMap::from([("temperature".to_owned(), "18 C".to_owned())])
    );
    let row = store.session_meta(&id).expect("read").expect("row");
    assert_eq!(row["title"], "Metadata", "{row}");
    assert_eq!(row["notes"], "Windy", "{row}");
    assert_eq!(row["tags"], json!(["wind", "morning"]), "{row}");
    assert_eq!(row["conditions"], json!({"temperature": "18 C"}), "{row}");

    // A field that the command does not give keeps its value.
    update(&commands, json!({"title": "Renamed"}))
        .await
        .expect("title");
    let row = store.session_meta(&id).expect("read").expect("row");
    assert_eq!(
        (&row["title"], &row["notes"]),
        (&json!("Renamed"), &json!("Windy"))
    );

    // The core validator refuses an empty tag. Nothing changes.
    let refused = update(&commands, json!({"notes": "Lost", "tags": [""]}))
        .await
        .expect_err("empty tag");
    assert_eq!(
        (refused.code, refused.field),
        ("invalid_args", Some("tags"))
    );
    let refused = update(&commands, json!({"mood": "good"}))
        .await
        .expect_err("unknown field");
    assert_eq!(refused.code, "invalid_args");
    assert_eq!(current(&commands).await.notes, "Windy");

    // The ended session that the actor holds still takes the command.
    super::tests::send_action(&commands, "session.end")
        .await
        .expect("ended");
    update(&commands, json!({"notes": "After the end"}))
        .await
        .expect("ended update");
    let row = store.session_meta(&id).expect("read").expect("row");
    assert_eq!(row["notes"], "After the end", "{row}");
    drop(commands);
    actor.await.expect("actor stops");
}

#[tokio::test]
async fn fr_ses_008_session_update_without_a_session_is_refused() {
    let (commands, receiver) = mpsc::channel(8);
    let (events, _) = broadcast::channel(64);
    let actor = tokio::spawn(run_actor(receiver, events));
    let refused = update(&commands, json!({"notes": "x"}))
        .await
        .expect_err("no session");
    assert_eq!(refused.code, "invalid_state");
    drop(commands);
    actor.await.expect("actor stops");
}
