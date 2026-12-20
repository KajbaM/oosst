//! The station list of the hub over real sockets (FR-HUB-002,
//! NFR-SEC-002, docs/17 §4.9).

use super::roles::http;
use super::*;
use crate::{hub_discovery::Discovery, hub_mode::StationMode};

/// A station in `mode` on its own port. A hub gets a station list.
async fn serve(mode: StationMode) -> Station {
    let camera = camera::CameraSettingsStore::with_audio_test_history(Instant::now());
    let base = station_with(HubConfig::default(), None, Arc::new(camera)).await;
    let stations =
        (mode == StationMode::Hub).then(|| Arc::new(Discovery::new(Arc::clone(&base.stats))));
    let state = AppState {
        mode,
        stations,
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

#[tokio::test]
async fn fr_hub_002_hub_lists_its_stations() {
    let hub = serve(StationMode::Hub).await;
    let (status, body) = http(&hub, "GET", "/api/v1/hub/stations", None).await;
    assert_eq!(status, 200, "{body}");
    let list: Value = serde_json::from_str(&body).expect("json");
    assert_eq!(list["stations"], json!([]), "{list}");
    assert_eq!(list["discovery"]["state"], "off", "{list}");
}

#[tokio::test]
async fn nfr_sec_002_station_mode_refuses_the_hub_routes() {
    let station = serve(StationMode::Station).await;
    let (status, body) = http(&station, "GET", "/api/v1/hub/stations", None).await;
    assert_eq!(status, 409, "{body}");
    let error: Value = serde_json::from_str(&body).expect("json");
    assert_eq!(error["error"]["code"], "not_supported_in_station_mode");
    assert_eq!(
        crate::diagnostics::build_security(&station.stats)["rejected_hub_mode"],
        1
    );
}
