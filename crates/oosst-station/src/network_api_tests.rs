//! `GET /api/v1/network` over real sockets (FR-NET-004, FR-SET-008,
//! docs/17 §4.8).

use super::{
    tokens::{bearer, call, hello, pair, socket},
    *,
};
use crate::{mdns, network_api::NetworkState};

const NETWORK: &str = "/api/v1/network";
const STATION_ID: &str = "01a1e0a4-9453-758c-8afc-d361847364ce";

#[tokio::test]
async fn fr_net_004_network_info_lists_urls_and_qr() {
    let network = Arc::new(NetworkState::new(true, true, Some(STATION_ID.to_owned())));
    network.set_mdns(mdns::State::Advertising {
        instance: "Lane A".to_owned(),
        host: "range-pc.local.".to_owned(),
    });
    let rig = rig_with(network).await;
    let port = rig.owner.port();
    let (status, body, head) = request(rig.owner, "GET", NETWORK, "").await;
    assert_eq!(status, 200, "{body}");
    assert!(head.contains("cache-control: no-store"), "{head}");
    let lan_url = format!("http://192.168.1.10:{port}/");
    assert_eq!(body["lan_enabled"], true, "{body}");
    assert_eq!(body["mdns"], true, "{body}");
    assert_eq!(body["port"], port, "{body}");
    assert_eq!(body["station_id"], STATION_ID, "{body}");
    // Each interface address, then the mDNS name. The plain host name
    // is not an mDNS URL.
    assert_eq!(
        body["urls"],
        json!([lan_url, format!("http://range-pc.local:{port}/")]),
        "{body}"
    );
    assert_eq!(
        body["mdns_state"],
        json!({"state": "advertising", "service_type": "_oosst._tcp",
            "instance": "Lane A", "host": "range-pc.local"})
    );
    // The QR code is an SVG image of the first LAN URL.
    let svg = body["qr_svg"].as_str().expect("qr_svg");
    assert!(svg.contains("<svg") && svg.ends_with("</svg>"), "{svg}");
    let expected = qrcode::QrCode::new(lan_url.as_bytes())
        .expect("qr")
        .render::<qrcode::render::svg::Color<'_>>()
        .min_dimensions(256, 256)
        .build();
    assert_eq!(svg, expected);
    // The stored settings are the settings of the start.
    assert_eq!(body["restart_required"], true, "{body}");

    // The welcome has the same station id.
    let mut ws = socket(rig.owner, &[]).await.expect("upgrade");
    let welcome = hello(&mut ws, None, &["state"]).await.expect("welcome");
    assert_eq!(welcome["data"]["station"]["id"], STATION_ID, "{welcome}");

    // Only the owner reads the network state.
    let coach = pair(&rig, "coach", "c-network").await;
    let (status, text) = call(rig.remote, "GET", NETWORK, &bearer(&coach), "").await;
    assert_eq!((status, error_code(&text)), (403, "not_allowed"), "{text}");
    let (status, text) = call(rig.neighbour, "GET", NETWORK, "", "").await;
    assert_eq!((status, error_code(&text)), (401, "unauthorized"), "{text}");
}

#[tokio::test]
async fn fr_net_004_network_info_while_local_only() {
    let rig = rig().await;
    let (status, body, _) = request(rig.owner, "GET", NETWORK, "").await;
    assert_eq!(status, 200, "{body}");
    assert_eq!(
        body,
        json!({"lan_enabled": false, "mdns": false, "port": rig.owner.port(),
            "station_id": null, "urls": [], "qr_svg": null,
            "mdns_state": {"state": "off", "reason": "lan_off"},
            "restart_required": false})
    );
}
