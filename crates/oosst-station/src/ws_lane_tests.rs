//! Lane name and number of the station (FR-PAR-019, docs/17 §3.2,
//! docs/16 §4.3): in `welcome.data.station` and in the session settings
//! snapshot.

use super::*;
use crate::{history::HistoryStore, session_actor::run_actor_with_history};
use oosst_core::settings::Settings;

async fn owner_station() -> Station {
    let camera = camera::CameraSettingsStore::with_audio_test_history(Instant::now());
    station_as(HubConfig::default(), None, Arc::new(camera), None).await
}

/// The station name without a lane name: the host name of the computer.
fn host_lane_name() -> String {
    crate::mdns::station_name(None, crate::network::host_name().as_deref())
}

#[tokio::test]
async fn fr_par_019_welcome_has_the_lane() {
    let station = owner_station().await;
    station
        .state
        .app_settings
        .patch(&json!({"station": {"lane_name": "Lane A", "lane_number": 3}}))
        .expect("lane settings");
    let client = Client::connect(&station, None).await;
    let lane = &client.welcome["data"]["station"];
    assert_eq!(lane["name"], "Lane A", "{lane}");
    assert_eq!(lane["lane_number"], 3, "{lane}");
    assert!(lane.get("id").is_some(), "{lane}");
    // `x-apply: live`: the next connection has the new lane.
    station
        .state
        .app_settings
        .patch(&json!({"station": {"lane_name": "Lane B", "lane_number": 4}}))
        .expect("lane settings");
    let client = Client::connect(&station, None).await;
    let lane = &client.welcome["data"]["station"];
    assert_eq!(
        (lane["name"].as_str(), lane["lane_number"].as_u64()),
        (Some("Lane B"), Some(4)),
        "{lane}"
    );
}

#[tokio::test]
async fn fr_par_019_default_lane_name_is_the_host_name() {
    let station = owner_station().await;
    assert!(station
        .state
        .app_settings
        .current()
        .station
        .lane_name
        .is_none());
    let client = Client::connect(&station, None).await;
    let lane = &client.welcome["data"]["station"];
    assert_eq!(lane["name"], host_lane_name(), "{lane}");
    assert_eq!(lane["lane_number"], 1, "{lane}");
    if crate::network::host_name().is_some() {
        assert_ne!(lane["name"], "OOSST station", "{lane}");
    }
    // An empty lane name also gives the host name.
    station
        .state
        .app_settings
        .patch(&json!({"station": {"lane_name": "  "}}))
        .expect("lane settings");
    let client = Client::connect(&station, None).await;
    assert_eq!(client.welcome["data"]["station"]["name"], host_lane_name());
}

fn lane_settings(name: Option<&str>, number: u16) -> Arc<Settings> {
    let mut settings = Settings::default();
    settings.station.lane_name = name.map(str::to_owned);
    settings.station.lane_number = number;
    Arc::new(settings)
}

async fn send(commands: &mpsc::Sender<Command>, command: Command) {
    commands.send(command).await.expect("actor");
}

async fn new_session(commands: &mpsc::Sender<Command>, title: &str) -> String {
    let (reply, result) = oneshot::channel();
    let spec = NewSessionSpec {
        title: title.into(),
        target_id: crate::session_api::default_target(),
        input_mode: "simulator".into(),
        ..NewSessionSpec::default()
    };
    send(commands, Command::NewSession { spec, reply }).await;
    result.await.expect("reply").expect("session");
    let (reply, result) = oneshot::channel();
    send(commands, Command::Snapshot(reply)).await;
    result
        .await
        .expect("snapshot")
        .session_id
        .expect("session id")
}

async fn end(commands: &mpsc::Sender<Command>) {
    let (reply, result) = oneshot::channel();
    let (name, args) = ("session.end".to_owned(), Value::Null);
    send(commands, Command::Action { name, args, reply }).await;
    result.await.expect("reply").expect("ended");
}

#[tokio::test]
async fn fr_par_019_session_keeps_the_lane_of_its_start() {
    let folder = std::env::temp_dir().join(format!("oosst-lane-{}", uuid::Uuid::now_v7()));
    std::fs::create_dir_all(&folder).expect("folder");
    let (store, writer) = HistoryStore::open(folder.join("oosst.db")).expect("library");
    let (commands, receiver) = mpsc::channel(16);
    let (events, _) = broadcast::channel(256);
    tokio::spawn(run_actor_with_history(receiver, events, Some(writer)));
    send(
        &commands,
        Command::AppSettings(lane_settings(Some("Lane A"), 3)),
    )
    .await;
    let first = new_session(&commands, "Lane A session").await;
    // A lane change during the session does not change its lane.
    send(
        &commands,
        Command::AppSettings(lane_settings(Some("Lane B"), 4)),
    )
    .await;
    end(&commands).await;
    // Without a lane name, the session stores the host name.
    send(&commands, Command::AppSettings(lane_settings(None, 5))).await;
    let second = new_session(&commands, "Host lane session").await;
    end(&commands).await;

    let detail = store.session(&first).expect("read").expect("first");
    assert_eq!(
        detail["lane"],
        json!({"name": "Lane A", "number": 3}),
        "{}",
        detail["lane"]
    );
    let detail = store.session(&second).expect("read").expect("second");
    assert_eq!(
        detail["lane"],
        json!({"name": host_lane_name(), "number": 5})
    );
    let sessions = store.sessions().expect("list");
    let lanes: BTreeMap<&str, &Value> = sessions
        .as_array()
        .expect("list")
        .iter()
        .map(|row| (row["id"].as_str().expect("id"), &row["lane"]))
        .collect();
    assert_eq!(
        lanes[first.as_str()],
        &json!({"name": "Lane A", "number": 3})
    );
    assert_eq!(lanes[second.as_str()]["number"], 5);
    let _ = std::fs::remove_dir_all(folder);
}

#[tokio::test]
async fn fr_par_019_connected_client_receives_the_new_lane() {
    let station = owner_station().await;
    let mut client = Client::connect(&station, None).await;
    // A change of other settings sends no lane message.
    let (status, body) = super::roles::http(
        &station,
        "PATCH",
        "/api/v1/settings/app",
        Some(json!({"metrics": {"control_time_ms": 1500}})),
    )
    .await;
    assert_eq!(status, 200, "{body}");
    let (status, body) = super::roles::http(
        &station,
        "PATCH",
        "/api/v1/settings/app",
        Some(json!({"station": {"lane_name": "Lane C", "lane_number": 7}})),
    )
    .await;
    assert_eq!(status, 200, "{body}");
    let message = tokio::time::timeout(Duration::from_secs(2), async {
        loop {
            let message = client.next_json().await.expect("message");
            if message["type"] == "station" {
                break message;
            }
        }
    })
    .await
    .expect("a station message");
    assert_eq!(message["ch"], "state", "{message}");
    let data = &message["data"];
    assert_eq!(
        (data["name"].as_str(), data["lane_number"].as_u64()),
        (Some("Lane C"), Some(7)),
        "{data}"
    );
    assert!(data.get("id").is_some(), "{data}");
    // The station sends the lane once for one change.
    let next = tokio::time::timeout(Duration::from_millis(300), async {
        loop {
            let message = client.next_json().await?;
            if message["type"] == "station" {
                return Some(message);
            }
        }
    })
    .await;
    assert!(!matches!(next, Ok(Some(_))), "{next:?}");
}
