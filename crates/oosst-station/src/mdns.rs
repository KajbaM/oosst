//! mDNS/DNS-SD advertisement of the station (FR-NET-004, docs/17 §1,
//! ADR-013).
//!
//! The station advertises `_oosst._tcp` only while LAN access is on
//! (`network.lan_enabled` at start) and `network.mdns` is true. Both
//! settings apply at start (`x-apply: restart`). In each other case the
//! station opens no mDNS socket and sends no mDNS packet.
//!
//! - [`service_record`] makes the record. It is a pure function, so the
//!   tests need no multicast.
//! - [`start`] decides and registers the record through a [`Responder`].
//!   The station uses [`open_daemon`] (`mdns-sd`). Tests use a fake.
//! - The responder updates the addresses itself when an interface
//!   changes (`enable_addr_auto`). It announces IPv4 addresses only,
//!   because the station binds IPv4 only (docs/14 §9).
//! - A failure is logged and shown in `GET /api/v1/network`. It never
//!   stops the station (A10).

use crate::{network, protocol::PROTOCOL};
use serde_json::{json, Value};
use std::{collections::BTreeMap, time::Duration};

/// The DNS-SD service type with its domain (docs/17 §1).
pub const SERVICE_TYPE: &str = "_oosst._tcp.local.";
/// The longest DNS label, in bytes (RFC 6763 §4.1.1).
const MAX_LABEL: usize = 63;
/// The longest TXT value that the station sends, in bytes. A key and its
/// value must be shorter than 255 bytes (RFC 6763 §6.1).
const MAX_TXT_VALUE: usize = 200;
/// The interval of the interface check of the responder. It is the same
/// as the LAN host refresh (ADR-013).
const IP_CHECK_S: u32 = 10;
/// The longest wait for the goodbye packets and for the stop.
const STOP_TIMEOUT: Duration = Duration::from_secs(2);

/// The service record of the station.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ServiceRecord {
    /// The instance name: the station name (docs/17 §3.2).
    pub instance: String,
    /// The host name with the final dot, for example `range-pc.local.`.
    pub host: String,
    pub port: u16,
    /// The TXT record, sorted by key.
    pub txt: BTreeMap<String, String>,
}

/// The values of the station that go in the record.
pub struct Station<'a> {
    /// The persistent station id. `None` when the library has none.
    pub id: Option<&'a str>,
    /// `station.lane_name`.
    pub lane_name: Option<&'a str>,
    /// `station.lane_number`.
    pub lane_number: u16,
    /// The host name of the computer.
    pub host_name: Option<&'a str>,
}

/// The station name (docs/17 §3.2): `station.lane_name`, else the host
/// name, else `OOSST station`.
pub fn station_name(lane_name: Option<&str>, host_name: Option<&str>) -> String {
    [lane_name, host_name]
        .into_iter()
        .flatten()
        .map(str::trim)
        .find(|name| !name.is_empty())
        .unwrap_or("OOSST station")
        .to_owned()
}

/// The first characters of `text` that fit in `max` bytes.
fn cut(text: &str, max: usize) -> String {
    let mut end = 0;
    for (index, character) in text.char_indices() {
        if index + character.len_utf8() > max {
            break;
        }
        end = index + character.len_utf8();
    }
    text[..end].to_owned()
}

/// The service record of the station on `port`. An error when the host
/// name is not valid for mDNS.
pub fn service_record(station: &Station<'_>, port: u16) -> Result<ServiceRecord, String> {
    let host_name = station
        .host_name
        .and_then(network::valid_host_name)
        .ok_or("the host name of this computer is not valid for mDNS")?;
    let instance = cut(
        &station_name(station.lane_name, Some(&host_name)),
        MAX_LABEL,
    );
    let mut txt = BTreeMap::new();
    if let Some(id) = station.id {
        txt.insert("id".to_owned(), id.to_owned());
    }
    if let Some(lane) = station
        .lane_name
        .map(str::trim)
        .filter(|lane| !lane.is_empty())
    {
        txt.insert("lane".to_owned(), cut(lane, MAX_TXT_VALUE));
    }
    txt.insert("lane_number".to_owned(), station.lane_number.to_string());
    txt.insert("path".to_owned(), "/".to_owned());
    txt.insert("protocol".to_owned(), PROTOCOL.to_owned());
    txt.insert("version".to_owned(), env!("CARGO_PKG_VERSION").to_owned());
    Ok(ServiceRecord {
        instance,
        host: format!("{}.", network::mdns_host(&host_name)),
        port,
        txt,
    })
}

/// The state of the advertisement.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum State {
    /// No advertisement. The reason is `lan_off`, `mdns_off`,
    /// `not_started` (the station starts the advertisement after the
    /// bind) or `hub_mode` (the hub does not advertise, FR-HUB-002).
    Off(&'static str),
    /// The responder announces the record.
    Advertising { instance: String, host: String },
    /// The advertisement failed. The station runs without it.
    Failed(String),
}

impl State {
    /// The `mdns_state` object of `GET /api/v1/network`.
    pub fn to_json(&self) -> Value {
        match self {
            Self::Off(reason) => json!({"state": "off", "reason": reason}),
            Self::Advertising { instance, host } => json!({"state": "advertising",
                "service_type": "_oosst._tcp", "instance": instance,
                "host": host.trim_end_matches('.')}),
            Self::Failed(error) => json!({"state": "failed", "error": error}),
        }
    }
}

/// An mDNS responder.
pub trait Responder: Send {
    /// Announces the record. It replaces the record of an earlier call.
    fn register(&mut self, record: &ServiceRecord) -> Result<(), String>;
    /// Withdraws the record (goodbye packets) and stops the responder.
    fn stop(self: Box<Self>);
}

/// The advertisement of a running station.
pub struct Advertisement {
    state: State,
    responder: Option<Box<dyn Responder>>,
}

impl Advertisement {
    pub fn state(&self) -> &State {
        &self.state
    }

    /// Announces a new record, for example after a lane change
    /// (FR-PAR-019). It does nothing when the station does not advertise.
    /// A failure keeps the old record. It can block; call it on a blocking
    /// thread.
    pub fn update(&mut self, record: &ServiceRecord) -> Result<(), String> {
        let Some(responder) = self.responder.as_mut() else {
            return Ok(());
        };
        responder.register(record)?;
        tracing::info!(instance = %record.instance, "mDNS record updated");
        self.state = State::Advertising {
            instance: record.instance.clone(),
            host: record.host.clone(),
        };
        Ok(())
    }

    /// Stops the advertisement. It can block for some seconds; call it
    /// on a blocking thread.
    pub fn stop(self) {
        if let Some(responder) = self.responder {
            responder.stop();
        }
    }
}

/// Starts the advertisement when `lan_enabled` (the bound state) and
/// `mdns` (the setting) are both true. Else it calls neither `record`
/// nor `open`.
pub fn start(
    lan_enabled: bool,
    mdns: bool,
    record: impl FnOnce() -> Result<ServiceRecord, String>,
    open: impl FnOnce() -> Result<Box<dyn Responder>, String>,
) -> Advertisement {
    let off = |reason| Advertisement {
        state: State::Off(reason),
        responder: None,
    };
    if !lan_enabled {
        return off("lan_off");
    }
    if !mdns {
        return off("mdns_off");
    }
    let failed = |error: String| {
        tracing::warn!(%error, "mDNS advertisement failed; the station runs without it");
        Advertisement {
            state: State::Failed(error),
            responder: None,
        }
    };
    let record = match record() {
        Ok(record) => record,
        Err(error) => return failed(error),
    };
    let mut responder = match open() {
        Ok(responder) => responder,
        Err(error) => return failed(error),
    };
    if let Err(error) = responder.register(&record) {
        responder.stop();
        return failed(error);
    }
    tracing::info!(instance = %record.instance, host = %record.host, port = record.port,
        "mDNS advertisement of {SERVICE_TYPE} started");
    Advertisement {
        state: State::Advertising {
            instance: record.instance,
            host: record.host,
        },
        responder: Some(responder),
    }
}

/// The `mdns-sd` service of `record`. The responder adds the IPv4
/// addresses of the interfaces and updates them on a change.
fn service_info(record: &ServiceRecord) -> Result<mdns_sd::ServiceInfo, String> {
    let txt: Vec<(&str, &str)> = record
        .txt
        .iter()
        .map(|(key, value)| (key.as_str(), value.as_str()))
        .collect();
    let no_address: &[std::net::IpAddr] = &[];
    mdns_sd::ServiceInfo::new(
        SERVICE_TYPE,
        &record.instance,
        &record.host,
        no_address,
        record.port,
        txt.as_slice(),
    )
    .map(mdns_sd::ServiceInfo::enable_addr_auto)
    .map_err(|error| format!("mDNS record not made: {error}"))
}

/// The responder of the `mdns-sd` crate. It runs in its own thread.
struct Daemon {
    daemon: mdns_sd::ServiceDaemon,
    fullname: Option<String>,
}

/// Opens the `mdns-sd` responder: IPv4 interfaces only, without
/// loopback. A thread logs the errors of the responder (A10).
pub fn open_daemon() -> Result<Box<dyn Responder>, String> {
    use mdns_sd::{DaemonEvent, IfKind, ServiceDaemon};
    let error = |error: mdns_sd::Error| format!("mDNS responder not started: {error}");
    let daemon = ServiceDaemon::new().map_err(error)?;
    let configured = daemon
        .disable_interface(vec![IfKind::IPv6, IfKind::LoopbackV4])
        .and_then(|()| daemon.set_ip_check_interval(IP_CHECK_S))
        .and_then(|()| daemon.monitor());
    let events = match configured {
        Ok(events) => events,
        Err(failure) => {
            let _ = daemon.shutdown();
            return Err(error(failure));
        }
    };
    let spawned = std::thread::Builder::new()
        .name("mdns-events".to_owned())
        .spawn(move || {
            // The loop ends when the responder stops.
            while let Ok(event) = events.recv() {
                match event {
                    DaemonEvent::Error(error) => tracing::warn!(%error, "mDNS responder error"),
                    DaemonEvent::IpAdd(ip) => tracing::info!(%ip, "mDNS address added"),
                    DaemonEvent::IpDel(ip) => tracing::info!(%ip, "mDNS address removed"),
                    _ => {}
                }
            }
        });
    if let Err(failure) = spawned {
        tracing::warn!(error = %failure, "mDNS errors are not logged");
    }
    Ok(Box::new(Daemon {
        daemon,
        fullname: None,
    }))
}

impl Responder for Daemon {
    fn register(&mut self, record: &ServiceRecord) -> Result<(), String> {
        let info = service_info(record)?;
        let fullname = info.get_fullname().to_owned();
        // A new instance name is a new service: withdraw the old one.
        if let Some(old) = self.fullname.take_if(|old| *old != fullname) {
            match self.daemon.unregister(&old) {
                Ok(done) => {
                    if done.recv_timeout(STOP_TIMEOUT).is_err() {
                        tracing::warn!("mDNS goodbye not confirmed in time");
                    }
                }
                Err(error) => tracing::warn!(%error, "old mDNS record not withdrawn"),
            }
        }
        self.daemon
            .register(info)
            .map_err(|error| format!("mDNS record not registered: {error}"))?;
        self.fullname = Some(fullname);
        Ok(())
    }

    fn stop(self: Box<Self>) {
        if let Some(fullname) = &self.fullname {
            match self.daemon.unregister(fullname) {
                Ok(done) => {
                    if done.recv_timeout(STOP_TIMEOUT).is_err() {
                        tracing::warn!("mDNS goodbye not confirmed in time");
                    }
                }
                Err(error) => tracing::warn!(%error, "mDNS record not withdrawn"),
            }
        }
        match self.daemon.shutdown() {
            Ok(done) => {
                if done.recv_timeout(STOP_TIMEOUT).is_err() {
                    tracing::warn!("mDNS responder stop not confirmed in time");
                }
            }
            Err(error) => tracing::warn!(%error, "mDNS responder not stopped"),
        }
        tracing::info!("mDNS advertisement stopped");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{Arc, Mutex};

    fn station<'a>(lane_name: Option<&'a str>, host_name: Option<&'a str>) -> Station<'a> {
        Station {
            id: Some("01a1e0a4-9453-758c-8afc-d361847364ce"),
            lane_name,
            lane_number: 3,
            host_name,
        }
    }

    #[test]
    fn fr_net_004_service_record_has_name_port_id_and_lane() {
        let record =
            service_record(&station(Some("Lane A"), Some("Range-PC.lan")), 8081).expect("record");
        assert_eq!(record.instance, "Lane A");
        assert_eq!(record.host, "range-pc.local.");
        assert_eq!(record.port, 8081);
        let txt: Vec<(&str, &str)> = record
            .txt
            .iter()
            .map(|(key, value)| (key.as_str(), value.as_str()))
            .collect();
        assert_eq!(
            txt,
            [
                ("id", "01a1e0a4-9453-758c-8afc-d361847364ce"),
                ("lane", "Lane A"),
                ("lane_number", "3"),
                ("path", "/"),
                ("protocol", PROTOCOL),
                ("version", env!("CARGO_PKG_VERSION")),
            ]
        );
        // The record makes a valid `mdns-sd` service without a network.
        let info = service_info(&record).expect("service");
        assert_eq!(info.get_fullname(), "Lane A._oosst._tcp.local.");
        assert_eq!(info.get_type(), SERVICE_TYPE);
        assert_eq!(info.get_hostname(), "range-pc.local.");
        assert_eq!(info.get_port(), 8081);
        assert_eq!(info.get_property_val_str("lane_number"), Some("3"));
        assert!(info.is_addr_auto());

        // Without a lane name, the host name is the station name.
        let record = service_record(&station(None, Some("range-pc")), 8080).expect("record");
        assert_eq!(record.instance, "range-pc");
        assert!(!record.txt.contains_key("lane"), "{record:?}");
        assert_eq!(station_name(None, None), "OOSST station");
        assert_eq!(station_name(Some("  "), Some("pc")), "pc");
        // A long lane name is cut to one DNS label (63 bytes).
        let long = "Č".repeat(40);
        let record = service_record(&station(Some(&long), Some("pc")), 8080).expect("record");
        assert_eq!(record.instance, "Č".repeat(31));
        // A host name that mDNS cannot use gives no record.
        for host in [None, Some("bad host"), Some("localhost")] {
            assert!(
                service_record(&station(None, host), 8080).is_err(),
                "{host:?}"
            );
        }
    }

    #[derive(Default)]
    struct Log {
        opened: usize,
        registered: Vec<ServiceRecord>,
        stopped: usize,
    }

    struct Fake(Arc<Mutex<Log>>);

    impl Responder for Fake {
        fn register(&mut self, record: &ServiceRecord) -> Result<(), String> {
            self.0.lock().expect("log").registered.push(record.clone());
            Ok(())
        }

        fn stop(self: Box<Self>) {
            self.0.lock().expect("log").stopped += 1;
        }
    }

    #[test]
    fn fr_net_004_nfr_sec_002_no_advertisement_while_local_only() {
        let record = || service_record(&station(Some("Lane A"), Some("range-pc")), 8080);
        for (lan_enabled, mdns, reason) in [
            (false, true, "lan_off"),
            (false, false, "lan_off"),
            (true, false, "mdns_off"),
        ] {
            let log = Arc::new(Mutex::new(Log::default()));
            let open = {
                let log = Arc::clone(&log);
                move || -> Result<Box<dyn Responder>, String> {
                    log.lock().expect("log").opened += 1;
                    Ok(Box::new(Fake(log)))
                }
            };
            let advertisement = start(lan_enabled, mdns, record, open);
            assert_eq!(advertisement.state(), &State::Off(reason));
            advertisement.stop();
            // No responder means no mDNS socket and no packet.
            let log = log.lock().expect("log");
            assert_eq!((log.opened, log.registered.len()), (0, 0));
        }

        // LAN access and mDNS on: one responder announces the record.
        let log = Arc::new(Mutex::new(Log::default()));
        let open = {
            let log = Arc::clone(&log);
            move || -> Result<Box<dyn Responder>, String> {
                log.lock().expect("log").opened += 1;
                Ok(Box::new(Fake(log)))
            }
        };
        let advertisement = start(true, true, record, open);
        assert_eq!(
            advertisement.state(),
            &State::Advertising {
                instance: "Lane A".to_owned(),
                host: "range-pc.local.".to_owned()
            }
        );
        assert_eq!(advertisement.state().to_json()["host"], "range-pc.local");
        advertisement.stop();
        let log = log.lock().expect("log");
        assert_eq!(log.opened, 1);
        assert_eq!(log.registered, [record().expect("record")]);
        assert_eq!(log.stopped, 1);

        // A failure is not fatal: the state tells it.
        let failed = start(true, true, record, || Err("no multicast".to_owned()));
        assert_eq!(failed.state(), &State::Failed("no multicast".to_owned()));
        let failed = start(true, true, || Err("bad host".to_owned()), open_daemon);
        assert_eq!(failed.state(), &State::Failed("bad host".to_owned()));
    }

    #[test]
    fn fr_par_019_mdns_record_follows_the_lane() {
        let log = Arc::new(Mutex::new(Log::default()));
        let open = {
            let log = Arc::clone(&log);
            move || -> Result<Box<dyn Responder>, String> { Ok(Box::new(Fake(log))) }
        };
        let first = service_record(&station(Some("Lane A"), Some("range-pc")), 8080);
        let mut advertisement = start(true, true, || first, open);
        let lane_b = Station {
            lane_number: 4,
            ..station(Some("Lane B"), Some("range-pc"))
        };
        let second = service_record(&lane_b, 8080).expect("record");
        advertisement.update(&second).expect("update");
        assert_eq!(
            advertisement.state(),
            &State::Advertising {
                instance: "Lane B".to_owned(),
                host: "range-pc.local.".to_owned()
            }
        );
        let registered = log.lock().expect("log").registered.clone();
        assert_eq!(registered.len(), 2);
        assert_eq!(registered[1].txt["lane"], "Lane B");
        assert_eq!(registered[1].txt["lane_number"], "4");
        // Without an advertisement, an update does nothing.
        let mut off = start(false, true, || Err("unused".to_owned()), open_daemon);
        off.update(&second).expect("no-op");
        assert_eq!(off.state(), &State::Off("lan_off"));
    }
}
