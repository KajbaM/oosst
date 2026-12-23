//! Unit tests of the hub discovery (FR-HUB-002, NFR-SEC-002, ADR-023).
//! No test here uses the network, except the ignored mDNS test.

use super::*;
use std::net::{IpAddr, Ipv4Addr};

fn ip(text: &str) -> IpAddr {
    text.parse().expect("address")
}

fn sighting(id: &str, lane: u16, addresses: &[&str]) -> Sighting {
    Sighting {
        station_id: id.to_owned(),
        name: format!("Lane {lane}"),
        lane,
        addresses: addresses.iter().map(|text| ip(text)).collect(),
        port: 8080,
        instance: Some(format!("Lane {lane}._oosst._tcp.local.")),
        url: None,
        source: Source::Mdns,
    }
}

#[test]
fn nfr_sec_002_adr_023_local_address_table() {
    for (address, local) in [
        ("127.0.0.1", true),
        ("127.200.1.1", true),
        ("10.0.0.5", true),
        ("172.16.0.1", true),
        ("172.31.255.254", true),
        ("172.32.0.1", false),
        ("192.168.1.21", true),
        ("192.169.0.1", false),
        ("169.254.10.20", true),
        ("203.0.113.5", false),
        ("8.8.8.8", false),
        ("100.64.0.1", false),
        ("0.0.0.0", false),
        ("255.255.255.255", false),
        ("224.0.0.251", false),
        ("::1", true),
        ("fc00::1", true),
        ("fd12:3456::1", true),
        ("fe80::1", true),
        ("febf::1", true),
        ("fec0::1", false),
        ("2001:db8::1", false),
        ("::", false),
        ("ff02::fb", false),
        ("::ffff:192.168.1.21", true),
        ("::ffff:127.0.0.1", true),
        ("::ffff:169.254.1.1", true),
        ("::ffff:203.0.113.5", false),
    ] {
        assert_eq!(is_local_address(ip(address)), local, "{address}");
    }
}

#[test]
fn fr_hub_002_two_stations_on_the_network_sorted_by_lane() {
    let mut registry = Registry::default();
    let lane_2 = sighting("b-station", 2, &["192.168.1.22"]);
    let lane_1 = sighting("z-station", 1, &["192.168.1.21"]);
    assert!(registry.apply(Event::Resolved(lane_2), 1_000).changed);
    assert!(registry.apply(Event::Resolved(lane_1), 2_000).changed);
    let listed: Vec<(String, String, u16, IpAddr, Presence, i64)> = registry
        .entries()
        .into_iter()
        .map(|entry| {
            (
                entry.station_id,
                entry.name,
                entry.lane,
                entry.address,
                entry.state,
                entry.last_seen_unix_ms,
            )
        })
        .collect();
    assert_eq!(
        listed,
        [
            (
                "z-station".to_owned(),
                "Lane 1".to_owned(),
                1,
                ip("192.168.1.21"),
                Presence::Online,
                2_000
            ),
            (
                "b-station".to_owned(),
                "Lane 2".to_owned(),
                2,
                ip("192.168.1.22"),
                Presence::Online,
                1_000
            ),
        ]
    );
    // The same lane sorts by the station id.
    registry.apply(
        Event::Resolved(sighting("a-station", 2, &["10.0.0.3"])),
        3_000,
    );
    let ids: Vec<String> = registry
        .entries()
        .into_iter()
        .map(|entry| entry.station_id)
        .collect();
    assert_eq!(ids, ["z-station", "a-station", "b-station"]);
}

#[test]
fn fr_hub_002_station_with_a_new_address_has_one_entry() {
    let mut registry = Registry::default();
    registry.apply(
        Event::Resolved(sighting("s-1", 3, &["192.168.1.21"])),
        1_000,
    );
    registry.apply(
        Event::Resolved(sighting("s-1", 3, &["192.168.1.40"])),
        5_000,
    );
    let entries = registry.entries();
    assert_eq!(entries.len(), 1, "{entries:?}");
    assert_eq!(entries[0].address, ip("192.168.1.40"));
    assert_eq!(entries[0].last_seen_unix_ms, 5_000);
}

#[test]
fn fr_hub_002_removed_station_is_offline_with_the_last_time() {
    let mut registry = Registry::default();
    registry.apply(Event::Resolved(sighting("s-1", 1, &["10.1.1.1"])), 7_000);
    let removed = registry.apply(
        Event::Removed {
            instance: "Lane 1._oosst._tcp.local.".to_owned(),
        },
        9_000,
    );
    assert!(removed.changed);
    let entry = &registry.entries()[0];
    assert_eq!(entry.state, Presence::Offline);
    assert_eq!(entry.last_seen_unix_ms, 7_000);
    // An unknown instance changes nothing.
    let unknown = registry.apply(
        Event::Removed {
            instance: "Other._oosst._tcp.local.".to_owned(),
        },
        9_500,
    );
    assert!(!unknown.changed);
    // The station advertises again: online.
    registry.apply(Event::Resolved(sighting("s-1", 1, &["10.1.1.1"])), 10_000);
    assert_eq!(registry.entries()[0].state, Presence::Online);
    assert!(
        registry
            .apply(
                Event::Unreachable {
                    station_id: "s-1".to_owned()
                },
                11_000
            )
            .changed
    );
    assert_eq!(registry.entries()[0].state, Presence::Offline);
}

#[test]
fn nfr_sec_002_adr_023_public_addresses_are_refused() {
    let mut registry = Registry::default();
    // Only a public address: no entry.
    let applied = registry.apply(Event::Resolved(sighting("s-1", 1, &["203.0.113.5"])), 1_000);
    assert_eq!(applied.refused, [ip("203.0.113.5")]);
    assert!(!applied.changed);
    assert!(registry.entries().is_empty());
    // A public and a private address: the private one is used, and the
    // public one is refused.
    let applied = registry.apply(
        Event::Resolved(sighting("s-1", 1, &["203.0.113.5", "192.168.1.21"])),
        2_000,
    );
    assert_eq!(applied.refused, [ip("203.0.113.5")]);
    assert_eq!(registry.entries()[0].address, ip("192.168.1.21"));
    // IPv4 before IPv6, whatever the order of the answer.
    registry.apply(
        Event::Resolved(sighting("s-2", 2, &["fe80::1", "10.0.0.9", "10.0.0.2"])),
        3_000,
    );
    assert_eq!(registry.entries()[1].address, ip("10.0.0.2"));
}

#[test]
fn fr_hub_002_manual_station_stays_manual() {
    let mut registry = Registry::default();
    registry.restore(Entry::manual(
        "s-1".to_owned(),
        "Lane 1".to_owned(),
        1,
        ip("192.168.1.21"),
        8080,
        "http://192.168.1.21:8080/".to_owned(),
    ));
    let entry = &registry.entries()[0];
    assert_eq!(
        (entry.state, entry.source, entry.last_seen_unix_ms),
        (Presence::Offline, Source::Manual, 0)
    );
    registry.apply(
        Event::Resolved(sighting("s-1", 1, &["192.168.1.30"])),
        4_000,
    );
    let entry = &registry.entries()[0];
    assert_eq!(entry.source, Source::Manual);
    assert_eq!(entry.state, Presence::Online);
    assert_eq!(entry.address, ip("192.168.1.30"));
    // A restore does not replace a known entry.
    registry.restore(Entry::manual(
        "s-1".to_owned(),
        "Old".to_owned(),
        1,
        ip("192.168.1.21"),
        8080,
        "http://192.168.1.21:8080/".to_owned(),
    ));
    assert_eq!(registry.entries()[0].state, Presence::Online);
    let json = serde_json::to_value(&registry.entries()[0]).expect("json");
    assert_eq!(
        json,
        json!({"station_id": "s-1", "name": "Lane 1", "lane": 1,
            "address": "192.168.1.30", "port": 8080, "state": "online",
            "last_seen_unix_ms": 4_000, "source": "manual"})
    );
}

fn service(txt: &[(&str, &str)], addresses: &[IpAddr]) -> mdns_sd::ResolvedService {
    mdns_sd::ServiceInfo::new(
        mdns::SERVICE_TYPE,
        "Lane A",
        "range-pc.local.",
        addresses,
        8081,
        txt,
    )
    .expect("service")
    .as_resolved_service()
}

#[test]
fn fr_hub_002_mdns_record_gives_id_name_lane_and_addresses() {
    let addresses = [
        IpAddr::V4(Ipv4Addr::new(192, 168, 1, 21)),
        IpAddr::V4(Ipv4Addr::new(10, 0, 0, 1)),
    ];
    let found = sighting_of(&service(
        &[
            ("id", "station-1"),
            ("lane_number", "4"),
            ("lane", "Lane A"),
        ],
        &addresses,
    ));
    assert_eq!(
        found,
        Ok(Sighting {
            station_id: "station-1".to_owned(),
            name: "Lane A".to_owned(),
            lane: 4,
            addresses: vec![ip("10.0.0.1"), ip("192.168.1.21")],
            port: 8081,
            instance: Some("Lane A._oosst._tcp.local.".to_owned()),
            url: None,
            source: Source::Mdns,
        })
    );
    // A record without the id or the lane number is ignored.
    assert_eq!(
        sighting_of(&service(&[("lane_number", "4")], &addresses)),
        Err("no_station_id")
    );
    assert_eq!(
        sighting_of(&service(&[("id", "s"), ("lane_number", "x")], &addresses)),
        Err("no_lane_number")
    );
}

fn sighting_of(service: &mdns_sd::ResolvedService) -> Result<Sighting, &'static str> {
    super::sighting(service)
}

#[test]
fn nfr_sec_002_fr_hub_002_discovery_only_in_hub_mode() {
    let stats = Arc::new(StationStats::new());
    let mut opened = 0;
    // A station starts no discovery and no browse, also with mDNS on.
    let station = start(
        StationMode::Station,
        Arc::clone(&stats),
        (true, true),
        None,
        |_| {
            opened += 1;
            Ok(())
        },
    );
    assert!(station.is_none());
    assert_eq!(opened, 0);
    // The hub browses only while LAN access and mDNS are on.
    for (lan, mdns, state) in [
        (
            false,
            true,
            json!({"state": "off", "reason": "lan_off", "identity_mismatches": 0, "ignored_records": 0, "duplicate_stations": []}),
        ),
        (
            true,
            false,
            json!({"state": "off", "reason": "mdns_off", "identity_mismatches": 0, "ignored_records": 0, "duplicate_stations": []}),
        ),
    ] {
        let hub = start(
            StationMode::Hub,
            Arc::clone(&stats),
            (lan, mdns),
            None,
            |_| {
                opened += 1;
                Ok(())
            },
        )
        .expect("hub");
        assert_eq!(hub.state_json(), state);
    }
    assert_eq!(opened, 0);
    let hub = start(
        StationMode::Hub,
        Arc::clone(&stats),
        (true, true),
        None,
        |_| {
            opened += 1;
            Ok(())
        },
    )
    .expect("hub");
    assert_eq!(opened, 1);
    assert_eq!(hub.state_json()["state"], "browsing");
    let failed = start(
        StationMode::Hub,
        Arc::clone(&stats),
        (true, true),
        None,
        |_| Err("no multicast".to_owned()),
    )
    .expect("hub");
    assert_eq!(
        failed.state_json(),
        json!({"state": "failed", "error": "no multicast", "identity_mismatches": 0, "ignored_records": 0, "duplicate_stations": []})
    );
    // The hub does not advertise `_oosst._tcp` (docs/17 §1).
    assert!(!StationMode::Hub.advertises());
    assert!(StationMode::Station.advertises());
}

#[test]
fn nfr_sec_002_refused_mdns_address_is_counted() {
    let stats = Arc::new(StationStats::new());
    let discovery = Discovery::new(Arc::clone(&stats));
    discovery.apply(Event::Resolved(sighting("s-1", 1, &["203.0.113.5"])));
    assert!(discovery.stations().is_empty());
    assert_eq!(
        crate::diagnostics::build_security(&stats)["rejected_hub_address"],
        1
    );
    discovery.ignore("no_station_id", "x._oosst._tcp.local.");
    assert_eq!(discovery.state_json()["ignored_records"], 1);
}

/// FR-HUB-002 "Two stations on the network" with real mDNS. Multicast
/// on the test computer can be blocked, so it runs only by hand:
/// `cargo test -p oosst-station fr_hub_002_two_stations_with_real_mdns -- --ignored`.
/// The computer needs a LAN interface with a private IPv4 address.
#[test]
#[ignore = "needs IPv4 multicast on a LAN interface; run by hand"]
fn fr_hub_002_two_stations_with_real_mdns() {
    let stats = Arc::new(StationStats::new());
    let hub = start(StationMode::Hub, stats, (true, true), None, browse_mdns).expect("hub");
    assert_eq!(hub.state_json()["state"], "browsing");
    let suffix = uuid::Uuid::now_v7().simple().to_string();
    let mut responders = Vec::new();
    for (lane, port) in [(2_u16, 18_082_u16), (1, 18_081)] {
        let id = format!("test-{lane}-{suffix}");
        let name = format!("Hub test lane {lane} {}", &suffix[..8]);
        let station = mdns::Station {
            id: Some(&id),
            lane_name: Some(&name),
            lane_number: lane,
            host_name: Some("oosst-hub-test"),
        };
        let record = mdns::service_record(&station, port).expect("record");
        let mut responder = mdns::open_daemon().expect("responder");
        responder.register(&record).expect("register");
        responders.push(responder);
    }
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(15);
    let listed = loop {
        let listed: Vec<Entry> = hub
            .stations()
            .into_iter()
            .filter(|entry| entry.station_id.ends_with(&suffix))
            .collect();
        if listed.len() == 2 || std::time::Instant::now() > deadline {
            break listed;
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    };
    for responder in responders {
        responder.stop();
    }
    assert_eq!(listed.len(), 2, "{listed:?}");
    assert_eq!((listed[0].lane, listed[1].lane), (1, 2));
    assert_eq!((listed[0].port, listed[1].port), (18_081, 18_082));
    for entry in &listed {
        assert!(is_local_address(entry.address), "{entry:?}");
        assert_eq!(entry.state, Presence::Online);
    }
}

/// Two stations with one station id, for example from a copied SD card. The
/// list keeps the first one, and the hub names the second one (A10).
#[test]
fn fr_hub_002_a_second_station_with_the_same_id_is_reported() {
    let mut registry = Registry::default();
    let resolved = |lane: u16, address: &str| Event::Resolved(sighting("copied", lane, &[address]));
    let shown = |registry: &Registry| {
        let entry = registry.get("copied").expect("entry");
        (entry.lane, entry.address, entry.state)
    };
    registry.apply(resolved(1, "192.168.1.21"), 1_000);
    assert!(registry.apply(resolved(2, "192.168.1.22"), 2_000).changed);
    assert!(!registry.apply(resolved(2, "192.168.1.22"), 3_000).changed);
    let first = (1, ip("192.168.1.21"), Presence::Online);
    assert_eq!(shown(&registry), first);
    let names: Vec<String> = registry.duplicates().into_iter().map(|s| s.name).collect();
    assert_eq!(names, ["Lane 2"]);

    // The first station refreshes its record or gets a new address.
    registry.apply(resolved(1, "192.168.1.31"), 4_000);
    assert_eq!(shown(&registry).1, ip("192.168.1.31"));
    assert_eq!(registry.duplicates().len(), 1);

    // The first station goes away: the list shows the second one.
    registry.apply(
        Event::Unreachable {
            station_id: "copied".to_owned(),
        },
        5_000,
    );
    assert_eq!(shown(&registry), (2, ip("192.168.1.22"), Presence::Online));
    assert!(registry.duplicates().is_empty());
}

/// A station with a new name at the same address is one station.
#[test]
fn fr_hub_002_a_renamed_station_is_not_a_duplicate() {
    let mut registry = Registry::default();
    registry.apply(Event::Resolved(sighting("a", 1, &["192.168.1.21"])), 1_000);
    registry.apply(Event::Resolved(sighting("a", 5, &["192.168.1.21"])), 2_000);
    assert_eq!(registry.get("a").map(|entry| entry.lane), Some(5));
    assert!(registry.duplicates().is_empty());
}
