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
    // FR-NET-001: only Windows gets the firewall hint, with the path of
    // the running program.
    if cfg!(windows) {
        let program = body["firewall"]["program"].as_str().expect("program");
        assert!(program.ends_with(".exe"), "{body}");
        assert_eq!(
            body["firewall"]["commands"].as_array().map(Vec::len),
            Some(2)
        );
    } else {
        assert_eq!(body["firewall"], Value::Null, "{body}");
    }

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
        "addresses": [], "qr_url": null, "qr_host": null, "qr_host_available": true,
        "mdns_state": {"state": "off", "reason": "lan_off"},
        "restart_required": false,
        // The firewall hint does not depend on LAN access (FR-NET-001).
        "firewall": crate::station_platform::firewall(
            std::env::consts::OS,
            &crate::station_platform::program_path(),
        )})
    );
}

fn qr_of(url: &str) -> String {
    qrcode::QrCode::new(url.as_bytes())
        .expect("qr")
        .render::<qrcode::render::svg::Color<'_>>()
        .min_dimensions(256, 256)
        .build()
}

#[tokio::test]
async fn fr_set_008_network_info_lists_addresses_and_qr_url() {
    let network = Arc::new(NetworkState::new(true, true, None));
    network.set_mdns(mdns::State::Advertising {
        instance: "Lane A".to_owned(),
        host: "range-pc.local.".to_owned(),
    });
    let rig = rig_with(network).await;
    let port = rig.owner.port();
    let lan_url = format!("http://192.168.1.10:{port}/");
    let mdns_url = format!("http://range-pc.local:{port}/");
    let (status, body, _) = request(rig.owner, "GET", NETWORK, "").await;
    assert_eq!(status, 200, "{body}");
    assert_eq!(
        body["addresses"],
        json!([
            {"url": lan_url, "host": "192.168.1.10", "interface": null, "kind": "lan"},
            {"url": mdns_url, "host": "range-pc.local", "interface": null, "kind": "mdns"},
        ]),
        "{body}"
    );
    assert_eq!(body["qr_url"], lan_url, "{body}");
    assert_eq!(body["qr_host"], Value::Null, "{body}");
    assert_eq!(body["qr_host_available"], true, "{body}");
    assert_eq!(body["qr_svg"], qr_of(&lan_url));
    let restart_required = body["restart_required"].clone();

    // The owner selects the mDNS URL: the QR code follows without a restart.
    let patch = json!({"network": {"qr_host": "range-pc.local"}}).to_string();
    let (status, text, _) = request(rig.owner, "PATCH", "/api/v1/settings/app", &patch).await;
    assert_eq!(status, 200, "{text}");
    let (_, body, _) = request(rig.owner, "GET", NETWORK, "").await;
    assert_eq!(body["qr_url"], mdns_url, "{body}");
    assert_eq!(body["qr_host"], "range-pc.local", "{body}");
    assert_eq!(body["qr_host_available"], true, "{body}");
    assert_eq!(body["qr_svg"], qr_of(&mdns_url));
    // `network.qr_host` applies live: it adds no restart notice.
    assert_eq!(body["restart_required"], restart_required, "{body}");

    // A host that the station does not have: the first URL, and a flag.
    let patch = json!({"network": {"qr_host": "10.0.0.5"}}).to_string();
    let (status, text, _) = request(rig.owner, "PATCH", "/api/v1/settings/app", &patch).await;
    assert_eq!(status, 200, "{text}");
    let (_, body, _) = request(rig.owner, "GET", NETWORK, "").await;
    assert_eq!(body["qr_url"], lan_url, "{body}");
    assert_eq!(body["qr_host"], "10.0.0.5", "{body}");
    assert_eq!(body["qr_host_available"], false, "{body}");
    assert_eq!(body["qr_svg"], qr_of(&lan_url));

    // A value with a port is refused, and the stored value stays.
    let patch = json!({"network": {"qr_host": "192.168.1.10:8080"}}).to_string();
    let (status, text, _) = request(rig.owner, "PATCH", "/api/v1/settings/app", &patch).await;
    assert_eq!(status, 400, "{text}");
    let (_, body, _) = request(rig.owner, "GET", NETWORK, "").await;
    assert_eq!(body["qr_host"], "10.0.0.5", "{body}");
}
