//! The station list of the hub over real sockets (FR-HUB-002,
//! NFR-SEC-002, ADR-023, docs/17 §4.9). Each station runs on loopback.

use super::roles::{http, http_wait};
use super::*;
use crate::{
    hub_client::Limits,
    hub_discovery::{self, Discovery, Presence, Source},
    hub_mode::StationMode,
    hub_stations_api,
};

/// A station in `mode` on its own port. A station gets the station id
/// `id`; a hub gets a station list with the file `file`.
async fn serve(
    mode: StationMode,
    id: Option<&str>,
    file: Option<std::path::PathBuf>,
    limits: Limits,
) -> Station {
    let camera = camera::CameraSettingsStore::with_audio_test_history(Instant::now());
    let base = station_with(HubConfig::default(), None, Arc::new(camera)).await;
    let stations = (mode == StationMode::Hub).then(|| {
        let mut discovery = Discovery::new(Arc::clone(&base.stats)).with_file(file);
        discovery.limits = limits;
        Arc::new(discovery)
    });
    let state = AppState {
        sensors: Arc::default(),
        mode,
        stations,
        network: Arc::new(crate::network_api::NetworkState::new(
            false,
            false,
            id.map(str::to_owned),
        )),
        ..base.state.clone()
    };
    let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
    let addr = listener.local_addr().expect("address");
    let policy = security::shared(security::Policy::new(addr.port(), &[]));
    let app = crate::router(state.clone(), Arc::clone(&policy))
        .into_make_service_with_connect_info::<SocketAddr>();
    tokio::spawn(async move { axum::serve(listener, app).await });
    Station {
        addr,
        state,
        policy,
        ..base
    }
}

fn temp_file() -> std::path::PathBuf {
    std::env::temp_dir()
        .join(format!("oosst-hub-test-{}", uuid::Uuid::now_v7()))
        .join(hub_stations_api::FILE_NAME)
}

fn json_of(body: &str) -> Value {
    serde_json::from_str(body).expect("json")
}

/// Adds the station at `url`. The hub writes its list to the disk before it
/// answers, so a slow disk needs a long wait. No test measures this time.
async fn add(hub: &Station, url: &str) -> (u16, Value) {
    add_wait(hub, url, Duration::from_secs(20)).await
}

/// [`add`] that waits up to `wait` for the answer of the hub.
async fn add_wait(hub: &Station, url: &str, wait: Duration) -> (u16, Value) {
    let (status, body) = http_wait(
        hub,
        "POST",
        "/api/v1/hub/stations",
        Some(json!({"url": url})),
        wait,
    )
    .await;
    (status, json_of(&body))
}

fn refused_addresses(station: &Station) -> Value {
    crate::diagnostics::build_security(&station.stats)["rejected_hub_address"].clone()
}

/// A server on loopback that answers each request with `response`, or
/// never answers with `None`.
async fn fake(response: Option<String>) -> SocketAddr {
    let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
    let addr = listener.local_addr().expect("address");
    tokio::spawn(async move {
        while let Ok((mut socket, _)) = listener.accept().await {
            let response = response.clone();
            tokio::spawn(async move {
                let mut buffer = [0_u8; 4096];
                let _ = socket.read(&mut buffer).await;
                match response {
                    Some(response) => {
                        let _ = socket.write_all(response.as_bytes()).await;
                    }
                    None => tokio::time::sleep(Duration::from_secs(30)).await,
                }
            });
        }
    });
    addr
}

#[tokio::test]
async fn fr_hub_002_hub_lists_its_stations() {
    let hub = serve(StationMode::Hub, None, None, Limits::default()).await;
    let (status, body) = http(&hub, "GET", "/api/v1/hub/stations", None).await;
    assert_eq!(status, 200, "{body}");
    let list = json_of(&body);
    assert_eq!(list["stations"], json!([]), "{list}");
    assert_eq!(list["discovery"]["state"], "off", "{list}");
    // The page compares it with its own version (FR-HUB-004).
    assert_eq!(list["core_version"], oosst_core::VERSION, "{list}");
}

#[tokio::test]
async fn fr_hub_002_info_gives_the_station_id_name_and_lane() {
    let station = serve(StationMode::Station, Some("s-1"), None, Limits::default()).await;
    let (status, body) = http(&station, "GET", "/api/v1/info", None).await;
    assert_eq!(status, 200, "{body}");
    let info = json_of(&body);
    assert_eq!(info["station_id"], "s-1", "{info}");
    assert_eq!(info["lane_number"], 1, "{info}");
    assert!(info["station_name"].is_string(), "{info}");
}

#[tokio::test]
async fn fr_hub_002_station_added_by_address() {
    let file = temp_file();
    let lane = serve(
        StationMode::Station,
        Some("lane-station-1"),
        None,
        Limits::default(),
    )
    .await;
    let hub = serve(
        StationMode::Hub,
        None,
        Some(file.clone()),
        Limits::default(),
    )
    .await;
    let url = format!("http://127.0.0.1:{}/", lane.addr.port());
    let (status, entry) = add(&hub, &url).await;
    assert_eq!(status, 200, "{entry}");
    assert_eq!(entry["station_id"], "lane-station-1", "{entry}");
    assert_eq!(entry["address"], "127.0.0.1", "{entry}");
    assert_eq!(entry["port"], lane.addr.port(), "{entry}");
    assert_eq!(entry["source"], "manual", "{entry}");
    assert_eq!(entry["state"], "online", "{entry}");
    // The list has the station.
    let (status, body) = http(&hub, "GET", "/api/v1/hub/stations", None).await;
    assert_eq!(status, 200, "{body}");
    let list = json_of(&body);
    assert_eq!(list["stations"].as_array().map(Vec::len), Some(1), "{list}");
    assert_eq!(list["stations"][0], entry, "{list}");
    assert_eq!(list["discovery"]["state"], "off", "{list}");
    // A second add of the same station keeps one entry.
    let (status, _) = add(&hub, &url).await;
    assert_eq!(status, 200);
    let (_, body) = http(&hub, "GET", "/api/v1/hub/stations", None).await;
    assert_eq!(json_of(&body)["stations"].as_array().map(Vec::len), Some(1));
    // The file has the station, and a new hub restores it.
    let stored = json_of(&std::fs::read_to_string(&file).expect("file"));
    assert_eq!(stored["schema"], hub_stations_api::FILE_SCHEMA);
    assert_eq!(stored["stations"][0]["url"], url, "{stored}");
    let restarted = Arc::new(Discovery::new(Arc::clone(&hub.stats)).with_file(Some(file.clone())));
    hub_stations_api::restore(&restarted);
    crate::hub_identity::check_all(&restarted).await;
    // The check compares the clocks too (FR-HUB-004): one computer.
    let clock = hub_discovery::lock(&restarted.clocks)
        .get("lane-station-1")
        .copied();
    assert_eq!(clock, Some(0));
    let first = restarted.stations();
    assert_eq!(first.len(), 1);
    assert_eq!(first[0].source, Source::Manual);
    // The restore reads the station again: online.
    let online = tokio::time::timeout(Duration::from_secs(5), async {
        loop {
            if restarted.stations()[0].state == Presence::Online {
                break;
            }
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    })
    .await;
    assert!(online.is_ok(), "{:?}", restarted.stations());

    // The stored address is old, and the lane number changed. The check
    // finds the station again at the URL and shows the new number.
    let old = TcpListener::bind("127.0.0.1:0").await.expect("bind");
    let mut stale = stored.clone();
    stale["stations"][0]["port"] = json!(old.local_addr().expect("address").port());
    drop(old);
    std::fs::write(&file, stale.to_string()).expect("file");
    lane.state
        .app_settings
        .patch(&json!({"station": {"lane_number": 7}}))
        .expect("lane number");
    let moved = Arc::new(Discovery::new(Arc::clone(&hub.stats)).with_file(Some(file.clone())));
    hub_stations_api::restore(&moved);
    crate::hub_identity::check_all(&moved).await;
    let found = &moved.stations()[0];
    assert_eq!(found.state, Presence::Online, "{found:?}");
    assert_eq!((found.port, found.lane), (lane.addr.port(), 7), "{found:?}");
    if let Some(folder) = file.parent() {
        let _ = std::fs::remove_dir_all(folder);
    }
}

/// FR-HUB-002: the user removes a station that does not exist any more. A
/// restart of the hub does not bring it back.
#[tokio::test]
async fn fr_hub_002_a_removed_station_does_not_come_back() {
    let file = temp_file();
    let hub = serve(
        StationMode::Hub,
        None,
        Some(file.clone()),
        Limits::default(),
    )
    .await;
    for id in ["old", "kept"] {
        let lane = serve(StationMode::Station, Some(id), None, Limits::default()).await;
        let url = format!("http://127.0.0.1:{}/", lane.addr.port());
        let (status, entry) = add(&hub, &url).await;
        assert_eq!(status, 200, "{entry}");
        let discovery = hub.state.stations.as_ref().expect("hub");
        discovery.tokens.insert_for_test(id, "token");
    }
    let path = "/api/v1/hub/stations/old";
    let (status, body) = http(&hub, "DELETE", path, None).await;
    assert_eq!(status, 200, "{body}");
    assert_eq!(
        json_of(&body),
        json!({"station_id": "old", "removed": true})
    );
    let (status, _) = http(&hub, "DELETE", path, None).await;
    assert_eq!(status, 404);

    let (_, body) = http(&hub, "GET", "/api/v1/hub/stations", None).await;
    let list = json_of(&body);
    assert_eq!(list["stations"].as_array().map(Vec::len), Some(1), "{list}");
    assert_eq!(list["stations"][0]["station_id"], "kept", "{list}");
    assert_eq!(list["stations"][0]["paired"], true, "{list}");
    let restarted = Discovery::new(Arc::clone(&hub.stats)).with_file(Some(file.clone()));
    hub_stations_api::restore(&restarted);
    assert_eq!(restarted.stations().len(), 1);
    assert_eq!(restarted.tokens.paired_ids(), ["kept"]);
    if let Some(folder) = file.parent() {
        let _ = std::fs::remove_dir_all(folder);
    }
}

/// FR-HUB-002: the disk refuses a file while the user removes a station.
/// The station stays in the list, so the user can remove it again.
#[tokio::test]
async fn fr_hub_002_a_station_that_the_disk_keeps_stays_in_the_list() {
    let file = temp_file();
    let tokens = file.with_file_name(crate::hub_pairing::TOKENS_FILE);
    let hub = serve(
        StationMode::Hub,
        None,
        Some(file.clone()),
        Limits::default(),
    )
    .await;
    let lane = serve(StationMode::Station, Some("old"), None, Limits::default()).await;
    let url = format!("http://127.0.0.1:{}/", lane.addr.port());
    let (status, entry) = add(&hub, &url).await;
    assert_eq!(status, 200, "{entry}");
    let discovery = hub.state.stations.as_ref().expect("hub");
    discovery.tokens.insert_for_test("old", "token");

    let path = "/api/v1/hub/stations/old";
    for (broken, paired) in [(&tokens, true), (&file, false)] {
        // No file can replace a folder.
        let kept = broken.with_extension("kept");
        std::fs::rename(broken, &kept).expect("move the file");
        std::fs::create_dir(broken).expect("folder");
        let (status, body) = http(&hub, "DELETE", path, None).await;
        assert_eq!(status, 500, "{body}");
        std::fs::remove_dir(broken).expect("folder");
        std::fs::rename(&kept, broken).expect("move the file");
        let listed = discovery.stations();
        assert_eq!(listed.len(), 1, "{broken:?}");
        assert_eq!(discovery.tokens.is_paired("old"), paired, "{broken:?}");
    }
    let (status, body) = http(&hub, "DELETE", path, None).await;
    assert_eq!(status, 200, "{body}");
    assert!(discovery.stations().is_empty());
    let restarted = Discovery::new(Arc::clone(&hub.stats)).with_file(Some(file.clone()));
    hub_stations_api::restore(&restarted);
    assert!(restarted.stations().is_empty());
    assert!(restarted.tokens.paired_ids().is_empty());
    if let Some(folder) = file.parent() {
        let _ = std::fs::remove_dir_all(folder);
    }
}

/// FR-HUB-002: a copied library gives two stations with one station id.
/// The second one does not replace the first one without a message.
#[tokio::test]
async fn fr_hub_002_two_stations_with_one_id_are_refused() {
    let lane = || {
        serve(
            StationMode::Station,
            Some("copied"),
            None,
            Limits::default(),
        )
    };
    let (first, second) = (lane().await, lane().await);
    let hub = serve(StationMode::Hub, None, None, Limits::default()).await;
    let url = |station: &Station| format!("http://127.0.0.1:{}/", station.addr.port());
    let (status, entry) = add(&hub, &url(&first)).await;
    assert_eq!(status, 200, "{entry}");
    let (status, error) = add(&hub, &url(&second)).await;
    assert_eq!(status, 409, "{error}");
    assert_eq!(error["error"]["code"], "duplicate_station_id", "{error}");
    assert_eq!(
        error["error"]["details"]["address"],
        first.addr.to_string(),
        "{error}"
    );
    let (_, body) = http(&hub, "GET", "/api/v1/hub/stations", None).await;
    assert_eq!(json_of(&body)["stations"][0]["port"], first.addr.port());
}

#[tokio::test]
async fn nfr_sec_002_hub_refuses_a_public_address() {
    let hub = serve(StationMode::Hub, None, None, Limits::default()).await;
    let (status, error) = add(&hub, "http://203.0.113.5:8080/").await;
    assert_eq!(status, 400, "{error}");
    assert_eq!(error["error"]["code"], "invalid_args", "{error}");
    assert_eq!(
        error["error"]["details"]["address"], "203.0.113.5",
        "{error}"
    );
    assert_eq!(refused_addresses(&hub), 1);
    let (_, body) = http(&hub, "GET", "/api/v1/hub/stations", None).await;
    assert_eq!(json_of(&body)["stations"], json!([]));
}

#[tokio::test]
async fn fr_hub_002_wrong_station_urls_give_invalid_args() {
    let hub = serve(StationMode::Hub, None, None, Limits::default()).await;
    for url in [
        "https://127.0.0.1:8080/",
        "ftp://127.0.0.1/",
        "http://127.0.0.1:8080/api/v1/info",
        "http://user@127.0.0.1:8080/",
    ] {
        let (status, error) = add(&hub, url).await;
        assert_eq!(status, 400, "{url}: {error}");
        assert_eq!(error["error"]["code"], "invalid_args", "{url}: {error}");
    }
    // An unknown field is refused too.
    let (status, _) = http(
        &hub,
        "POST",
        "/api/v1/hub/stations",
        Some(json!({"url": "http://127.0.0.1:1/", "role": "coach"})),
    )
    .await;
    assert_eq!(status, 400);
    assert_eq!(refused_addresses(&hub), 0);
}

#[tokio::test]
async fn fr_hub_002_hub_refuses_a_redirect_a_hub_and_a_large_answer() {
    let hub = serve(StationMode::Hub, None, None, Limits::default()).await;
    let redirect = fake(Some(
        "HTTP/1.1 302 Found\r\nLocation: http://203.0.113.5/\r\nContent-Length: 0\r\n\r\n"
            .to_owned(),
    ))
    .await;
    let large = fake(Some(format!(
        "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n\"{}\"",
        70 * 1024 + 2,
        "a".repeat(70 * 1024)
    )))
    .await;
    let other_hub = serve(StationMode::Hub, None, None, Limits::default()).await;
    for (addr, reason) in [
        (redirect, "redirect"),
        (large, "too_large"),
        (other_hub.addr, "not_a_station"),
    ] {
        let (status, error) = add(&hub, &format!("http://127.0.0.1:{}/", addr.port())).await;
        assert_eq!(status, 502, "{reason}: {error}");
        assert_eq!(error["error"]["code"], "station_invalid_answer", "{error}");
        assert_eq!(error["error"]["details"]["reason"], reason, "{error}");
    }
    // A station without a station id is refused too.
    let no_id = serve(StationMode::Station, None, None, Limits::default()).await;
    let (status, error) = add(&hub, &format!("http://127.0.0.1:{}/", no_id.addr.port())).await;
    assert_eq!(status, 502, "{error}");
    assert_eq!(
        error["error"]["details"]["reason"], "no_station_id",
        "{error}"
    );
    let (_, body) = http(&hub, "GET", "/api/v1/hub/stations", None).await;
    assert_eq!(json_of(&body)["stations"], json!([]));
}

#[tokio::test]
async fn fr_hub_002_unreachable_and_silent_stations_give_502_and_504() {
    // A closed port: the connection is refused. Windows refuses a
    // connection to a closed loopback port only after about 2 s of SYN
    // retries, so this hub uses the default limits (3 s and 5 s), and the
    // test waits up to 10 s for the answer of the hub.
    let hub = serve(StationMode::Hub, None, None, Limits::default()).await;
    let closed = TcpListener::bind("127.0.0.1:0").await.expect("bind");
    let port = closed.local_addr().expect("address").port();
    drop(closed);
    let url = format!("http://127.0.0.1:{port}/");
    let (status, error) = add_wait(&hub, &url, Duration::from_secs(10)).await;
    assert_eq!(status, 502, "{error}");
    assert_eq!(error["error"]["code"], "station_unreachable", "{error}");
    // A server that never answers.
    let limits = Limits {
        connect: Duration::from_millis(500),
        total: Duration::from_millis(300),
        body_bytes: 64 * 1024,
    };
    let hub = serve(StationMode::Hub, None, None, limits).await;
    let silent = fake(None).await;
    let (status, error) = add(&hub, &format!("http://127.0.0.1:{}/", silent.port())).await;
    assert_eq!(status, 504, "{error}");
    assert_eq!(error["error"]["code"], "station_timeout", "{error}");
}

#[tokio::test]
async fn nfr_sec_002_station_mode_refuses_the_hub_routes() {
    let station = serve(StationMode::Station, Some("s-1"), None, Limits::default()).await;
    let (status, body) = http(&station, "GET", "/api/v1/hub/stations", None).await;
    assert_eq!(status, 409, "{body}");
    assert_eq!(
        json_of(&body)["error"]["code"],
        "not_supported_in_station_mode"
    );
    let (status, body) = http(
        &station,
        "POST",
        "/api/v1/hub/stations",
        Some(json!({"url": "http://127.0.0.1:1/"})),
    )
    .await;
    assert_eq!(status, 409, "{body}");
    assert_eq!(
        crate::diagnostics::build_security(&station.stats)["rejected_hub_mode"],
        2
    );
}
