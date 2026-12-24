//! Station discovery of the hub (FR-HUB-002, docs/17 §1, ADR-023,
//! change `multi-station-hub`).
//!
//! - [`is_local_address`] is the address check of ADR-023. The hub uses
//!   only loopback, private and link-local addresses. It refuses each
//!   other address, counts it (`security.rejected_hub_address`) and logs
//!   it (A10).
//! - [`Registry`] is pure. It takes [`Event`]s and keeps one [`Entry`] for
//!   each station id. The caller gives the time. The list is sorted by
//!   the lane number, then by the station id.
//! - [`Discovery`] is the shared registry of a running hub. [`start`]
//!   makes it only in hub mode, so a station never starts a hub task
//!   (NFR-SEC-002). The mDNS browse of `_oosst._tcp` runs only while
//!   `network.lan_enabled` and `network.mdns` are both true.
//! - The hub does not advertise `_oosst._tcp` itself
//!   ([`crate::hub_mode::StationMode::advertises`]). Thus a hub never
//!   lists itself or another hub.

use crate::{diagnostics::StationStats, hub_client::Limits, hub_mode::StationMode, mdns};
use serde::Serialize;
use serde_json::{json, Value};
use std::{
    collections::BTreeMap,
    net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr},
    path::PathBuf,
    sync::{
        atomic::{AtomicU64, Ordering},
        Arc, Mutex, PoisonError,
    },
    time::{Instant, SystemTime, UNIX_EPOCH},
};

/// True when `address` is a loopback, private (RFC 1918, `fc00::/7`) or
/// link-local (`169.254.0.0/16`, `fe80::/10`) address, also in the
/// IPv4-mapped IPv6 form. The hub connects only to these addresses
/// (ADR-023, NFR-SEC-002).
pub fn is_local_address(address: IpAddr) -> bool {
    match address {
        IpAddr::V4(v4) => is_local_v4(v4),
        IpAddr::V6(v6) => match v6.to_ipv4_mapped() {
            Some(v4) => is_local_v4(v4),
            None => is_local_v6(v6),
        },
    }
}

fn is_local_v4(address: Ipv4Addr) -> bool {
    address.is_loopback() || address.is_private() || address.is_link_local()
}

fn is_local_v6(address: Ipv6Addr) -> bool {
    let first = address.segments()[0];
    address.is_loopback() || (first & 0xfe00) == 0xfc00 || (first & 0xffc0) == 0xfe80
}

/// How the hub knows a station.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Source {
    /// The station advertises `_oosst._tcp`.
    Mdns,
    /// The user added the station by its address. A manual station stays
    /// manual when mDNS finds it too.
    Manual,
}

/// The state of a station in the list.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Presence {
    Online,
    Offline,
}

/// One answer of a station: an mDNS record or the `GET /api/v1/info`
/// answer of a manual station.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Sighting {
    pub station_id: String,
    pub name: String,
    pub lane: u16,
    /// Each address of the answer. The registry uses the first local one.
    pub addresses: Vec<IpAddr>,
    pub port: u16,
    /// The mDNS full name. `None` for a manual station.
    pub instance: Option<String>,
    /// The URL that the user added. `None` for mDNS.
    pub url: Option<String>,
    pub source: Source,
}

/// An input of the registry.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Event {
    /// A station answered.
    Resolved(Sighting),
    /// mDNS removed the instance (goodbye or time-out).
    Removed { instance: String },
    /// The hub did not reach the manual station `station_id`.
    Unreachable { station_id: String },
}

/// One station of the list (docs/17 §4.9).
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Entry {
    pub station_id: String,
    pub name: String,
    pub lane: u16,
    pub address: IpAddr,
    pub port: u16,
    pub state: Presence,
    pub last_seen_unix_ms: i64,
    pub source: Source,
    #[serde(skip)]
    instance: Option<String>,
    /// The URL that the user added, for the stored list.
    #[serde(skip)]
    pub url: Option<String>,
}

/// The result of [`Registry::apply`].
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Applied {
    /// The addresses that failed [`is_local_address`].
    pub refused: Vec<IpAddr>,
    /// True when the list changed.
    pub changed: bool,
}

/// The stations of the hub, one entry for each station id
/// (FR-HUB-002).
#[derive(Debug, Default)]
pub struct Registry {
    entries: BTreeMap<String, Entry>,
    /// The mDNS records of a second station with the station id of an online
    /// station, by the mDNS instance. The list keeps the first station.
    rivals: BTreeMap<String, Sighting>,
}

impl Registry {
    /// Applies `event` at the time `now_unix_ms`.
    pub fn apply(&mut self, event: Event, now_unix_ms: i64) -> Applied {
        match event {
            Event::Resolved(sighting) => self.resolve(sighting, now_unix_ms),
            Event::Removed { instance } => {
                self.rivals.remove(&instance);
                let mut gone = Vec::new();
                for entry in self.entries.values_mut() {
                    if entry.instance.as_deref() == Some(instance.as_str())
                        && entry.state == Presence::Online
                    {
                        entry.state = Presence::Offline;
                        gone.push(entry.station_id.clone());
                    }
                }
                let changed = !gone.is_empty();
                for station_id in gone {
                    self.take_rival(&station_id, now_unix_ms);
                }
                Applied {
                    refused: Vec::new(),
                    changed,
                }
            }
            Event::Unreachable { station_id } => {
                let entry = self.entries.get_mut(&station_id);
                let changed = entry.is_some_and(|entry| {
                    let online = entry.state == Presence::Online;
                    entry.state = Presence::Offline;
                    online
                });
                self.take_rival(&station_id, now_unix_ms);
                Applied {
                    refused: Vec::new(),
                    changed,
                }
            }
        }
    }

    fn resolve(&mut self, sighting: Sighting, now_unix_ms: i64) -> Applied {
        let (local, refused): (Vec<IpAddr>, Vec<IpAddr>) = sighting
            .addresses
            .iter()
            .copied()
            .partition(|address| is_local_address(*address));
        // IPv4 sorts before IPv6: the same answer gives the same address.
        let Some(address) = local.into_iter().min() else {
            return Applied {
                refused,
                changed: false,
            };
        };
        if let Some(instance) = sighting.instance.as_ref() {
            if self.is_rival(&sighting, instance, address) {
                let changed = !self.rivals.contains_key(instance);
                self.rivals.insert(instance.clone(), sighting);
                return Applied { refused, changed };
            }
            self.rivals.remove(instance);
        }
        let source = match self.entries.get(&sighting.station_id) {
            Some(old) if old.source == Source::Manual => Source::Manual,
            _ => sighting.source,
        };
        let instance = sighting.instance.or_else(|| {
            self.entries
                .get(&sighting.station_id)
                .and_then(|old| old.instance.clone())
        });
        let url = sighting.url.or_else(|| {
            self.entries
                .get(&sighting.station_id)
                .and_then(|old| old.url.clone())
        });
        let entry = Entry {
            station_id: sighting.station_id.clone(),
            name: sighting.name,
            lane: sighting.lane,
            address,
            port: sighting.port,
            state: Presence::Online,
            last_seen_unix_ms: now_unix_ms,
            source,
            instance,
            url,
        };
        self.entries.insert(sighting.station_id, entry);
        Applied {
            refused,
            changed: true,
        }
    }

    /// True when `sighting` is of another station than the online entry with
    /// the same station id: another mDNS instance at another address. A
    /// copied library or SD card gives such stations.
    fn is_rival(&self, sighting: &Sighting, instance: &str, address: IpAddr) -> bool {
        self.entries.get(&sighting.station_id).is_some_and(|old| {
            old.state == Presence::Online
                && old.instance.as_deref().is_some_and(|old| old != instance)
                && (old.address, old.port) != (address, sighting.port)
        })
    }

    /// Lists the second station with the id `station_id` after the first one
    /// went away. A station that restarts with another name and another
    /// address comes back this way.
    fn take_rival(&mut self, station_id: &str, now_unix_ms: i64) {
        let found = self
            .rivals
            .iter()
            .find(|(_, rival)| rival.station_id == station_id)
            .map(|(instance, _)| instance.clone());
        if let Some(rival) = found.and_then(|instance| self.rivals.remove(&instance)) {
            if let Some(old) = self.entries.get_mut(station_id) {
                old.instance = None;
            }
            self.resolve(rival, now_unix_ms);
        }
    }

    /// The stations that the list leaves out, because another online station
    /// has the same station id.
    pub fn duplicates(&self) -> Vec<Sighting> {
        self.rivals.values().cloned().collect()
    }

    /// Adds a stored manual station as offline, when the list does not
    /// have it yet.
    pub fn restore(&mut self, entry: Entry) {
        self.entries
            .entry(entry.station_id.clone())
            .or_insert(Entry {
                state: Presence::Offline,
                instance: None,
                ..entry
            });
    }

    /// Removes `station_id` from the list. True when the list had it.
    pub fn remove(&mut self, station_id: &str) -> bool {
        self.rivals
            .retain(|_, rival| rival.station_id != station_id);
        self.entries.remove(station_id).is_some()
    }

    /// The stations sorted by the lane number, then by the station id.
    pub fn entries(&self) -> Vec<Entry> {
        let mut entries: Vec<Entry> = self.entries.values().cloned().collect();
        entries.sort_by(|a, b| (a.lane, &a.station_id).cmp(&(b.lane, &b.station_id)));
        entries
    }

    /// The entry of `station_id`.
    pub fn get(&self, station_id: &str) -> Option<&Entry> {
        self.entries.get(station_id)
    }
}

impl Entry {
    /// A manual entry, for [`Registry::restore`].
    pub fn manual(
        station_id: String,
        name: String,
        lane: u16,
        address: IpAddr,
        port: u16,
        url: String,
    ) -> Self {
        Self {
            station_id,
            name,
            lane,
            address,
            port,
            state: Presence::Offline,
            last_seen_unix_ms: 0,
            source: Source::Manual,
            instance: None,
            url: Some(url),
        }
    }
}

/// The station values of an mDNS record, or the reason why the hub
/// ignores the record.
pub fn sighting(service: &mdns_sd::ResolvedService) -> Result<Sighting, &'static str> {
    let station_id = service
        .get_property_val_str("id")
        .map(str::trim)
        .filter(|id| !id.is_empty())
        .ok_or("no_station_id")?;
    let lane = service
        .get_property_val_str("lane_number")
        .and_then(|lane| lane.trim().parse::<u16>().ok())
        .ok_or("no_lane_number")?;
    let mut addresses: Vec<IpAddr> = service
        .get_addresses()
        .iter()
        .map(mdns_sd::ScopedIp::to_ip_addr)
        .collect();
    addresses.sort_unstable();
    Ok(Sighting {
        station_id: station_id.to_owned(),
        name: mdns_sd::instance_name_unescaped(service.get_fullname()),
        lane,
        addresses,
        port: service.get_port(),
        instance: Some(service.get_fullname().to_owned()),
        url: None,
        source: Source::Mdns,
    })
}

/// The state of the mDNS browse of the hub.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Browse {
    /// No browse: `lan_off` or `mdns_off`.
    Off(&'static str),
    Browsing,
    Failed(String),
}

impl Browse {
    fn to_json(&self) -> Value {
        match self {
            Self::Off(reason) => json!({"state": "off", "reason": reason}),
            Self::Browsing => json!({"state": "browsing", "service_type": "_oosst._tcp"}),
            Self::Failed(error) => json!({"state": "failed", "error": error}),
        }
    }
}

/// The station list of a running hub. Only the hub makes it ([`start`]).
pub struct Discovery {
    registry: Mutex<Registry>,
    browse: Mutex<Browse>,
    ignored: AtomicU64,
    stats: Arc<StationStats>,
    /// The stored manual stations (`hub-stations.v1.json`), or `None`.
    pub file: Option<PathBuf>,
    /// One writer of the file at a time.
    pub save: Mutex<()>,
    /// The file is damaged and still at its path (NFR-REL-009).
    pub damaged: crate::stored_file::Damaged,
    /// The limits of the hub client.
    pub limits: Limits,
    /// The station tokens of the hub (FR-HUB-003).
    pub tokens: crate::hub_pairing::Tokens,
    /// The address and the time of the last identity check of each station
    /// that was correct ([`crate::hub_identity`]).
    pub identified: Mutex<BTreeMap<String, (SocketAddr, Instant)>>,
    /// The clock of each reached station minus the clock of the hub, ms
    /// (FR-HUB-004), from the last identity check.
    pub clocks: Mutex<BTreeMap<String, i64>>,
    /// Identity checks that found another station (A10).
    pub mismatches: AtomicU64,
    /// The counters of the relay (FR-HUB-004).
    pub relay: crate::hub_relay::RelayStats,
    /// The range command counters (FR-HUB-005).
    pub range: crate::hub_range::RangeStats,
    /// The collection counters (FR-HUB-007).
    pub collect: crate::hub_collect::CollectStats,
}

pub fn lock<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The time now in Unix milliseconds, for `last_seen_unix_ms`.
pub fn now_unix_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |elapsed| {
            i64::try_from(elapsed.as_millis()).unwrap_or(i64::MAX)
        })
}

impl Discovery {
    pub fn new(stats: Arc<StationStats>) -> Self {
        Self {
            registry: Mutex::new(Registry::default()),
            browse: Mutex::new(Browse::Off("not_started")),
            ignored: AtomicU64::new(0),
            stats,
            file: None,
            save: Mutex::new(()),
            damaged: crate::stored_file::Damaged::default(),
            limits: Limits::default(),
            tokens: crate::hub_pairing::Tokens::default(),
            identified: Mutex::new(BTreeMap::new()),
            clocks: Mutex::new(BTreeMap::new()),
            mismatches: AtomicU64::new(0),
            relay: crate::hub_relay::RelayStats::default(),
            range: crate::hub_range::RangeStats::default(),
            collect: crate::hub_collect::CollectStats::default(),
        }
    }

    /// The discovery with the stored manual stations in `file`.
    #[must_use]
    /// The station tokens are in the same folder
    /// ([`crate::hub_pairing::TOKENS_FILE`]).
    pub fn with_file(self, file: Option<PathBuf>) -> Self {
        let tokens = match &file {
            Some(file) => crate::hub_pairing::Tokens::open(
                file.with_file_name(crate::hub_pairing::TOKENS_FILE),
            ),
            None => crate::hub_pairing::Tokens::default(),
        };
        Self {
            file,
            tokens,
            ..self
        }
    }

    /// Applies `event` now. It counts and logs each refused address
    /// (A10).
    pub fn apply(&self, event: Event) -> Applied {
        let (applied, duplicates) = {
            let mut registry = lock(&self.registry);
            let before = registry.rivals.len();
            let applied = registry.apply(event, now_unix_ms());
            let new = registry.rivals.len() > before;
            (
                applied,
                if new {
                    registry.duplicates()
                } else {
                    Vec::new()
                },
            )
        };
        for station in duplicates {
            tracing::warn!(station_id = %station.station_id, name = %station.name,
                addresses = ?station.addresses, "two stations have the same station id");
        }
        for address in &applied.refused {
            self.refused(*address, "mdns");
        }
        applied
    }

    /// Counts and logs an address that failed [`is_local_address`]
    /// (ADR-023, A10).
    pub fn refused(&self, address: IpAddr, from: &str) {
        self.stats.hub_address_refused();
        tracing::warn!(%address, from, "hub refused a station address that is not local");
    }

    /// Counts and logs an mDNS record without the station values (A10).
    pub fn ignore(&self, reason: &str, instance: &str) {
        self.ignored.fetch_add(1, Ordering::Relaxed);
        tracing::warn!(
            reason,
            instance,
            "hub ignored an mDNS record of _oosst._tcp"
        );
    }

    /// Adds a stored manual station as offline.
    pub fn restore(&self, entry: Entry) {
        lock(&self.registry).restore(entry);
    }

    /// Removes `station_id` from the list. True when the list had it.
    pub fn remove(&self, station_id: &str) -> bool {
        lock(&self.identified).remove(station_id);
        self.collect.forget(station_id);
        lock(&self.registry).remove(station_id)
    }

    /// Gives the station `station_id` the address where it answered.
    pub fn move_to(&self, station_id: &str, address: IpAddr, port: u16) {
        if let Some(entry) = lock(&self.registry).entries.get_mut(station_id) {
            entry.address = address;
            entry.port = port;
        }
    }

    /// The stations sorted by the lane number, then by the station id.
    pub fn stations(&self) -> Vec<Entry> {
        lock(&self.registry).entries()
    }

    /// The entry of `station_id`.
    pub fn station(&self, station_id: &str) -> Option<Entry> {
        lock(&self.registry).get(station_id).cloned()
    }

    /// The `discovery` object of `GET /api/v1/hub/stations`.
    pub fn state_json(&self) -> Value {
        let mut value = lock(&self.browse).to_json();
        value["ignored_records"] = json!(self.ignored.load(Ordering::Relaxed));
        value["identity_mismatches"] = json!(self.mismatches.load(Ordering::Relaxed));
        value["duplicate_stations"] = lock(&self.registry)
            .duplicates()
            .iter()
            .map(|station| {
                json!({
                    "station_id": station.station_id,
                    "name": station.name,
                    "lane": station.lane,
                    "address": station.addresses.iter().find(|address| is_local_address(**address)),
                })
            })
            .collect();
        value
    }

    fn set_browse(&self, browse: Browse) {
        *lock(&self.browse) = browse;
    }
}

/// Makes the station list of the hub and starts the mDNS browse when
/// `lan_enabled` and `mdns` are both true. A station gets `None`, and
/// `open` is not called (NFR-SEC-002: the hub client code runs only in
/// hub mode). A browse failure is logged and shown; the hub runs on.
pub fn start(
    mode: StationMode,
    stats: Arc<StationStats>,
    (lan_enabled, mdns): (bool, bool),
    file: Option<PathBuf>,
    open: impl FnOnce(Arc<Discovery>) -> Result<(), String>,
) -> Option<Arc<Discovery>> {
    if mode != StationMode::Hub {
        return None;
    }
    let discovery = Arc::new(Discovery::new(stats).with_file(file));
    let browse = match (lan_enabled, mdns) {
        (false, _) => Browse::Off("lan_off"),
        (true, false) => Browse::Off("mdns_off"),
        (true, true) => match open(Arc::clone(&discovery)) {
            Ok(()) => Browse::Browsing,
            Err(error) => {
                tracing::warn!(%error, "hub mDNS browse failed; add the stations by address");
                Browse::Failed(error)
            }
        },
    };
    discovery.set_browse(browse);
    Some(discovery)
}

/// Browses `_oosst._tcp` with `mdns-sd` and feeds `discovery`. IPv4
/// interfaces only, without loopback, as the responder of the station
/// (ADR-013). A thread reads the events.
pub fn browse_mdns(discovery: Arc<Discovery>) -> Result<(), String> {
    use mdns_sd::{IfKind, ServiceDaemon, ServiceEvent};
    let error = |error: mdns_sd::Error| format!("mDNS browse not started: {error}");
    let daemon = ServiceDaemon::new().map_err(error)?;
    let receiver = match daemon
        .disable_interface(vec![IfKind::IPv6, IfKind::LoopbackV4])
        .and_then(|()| daemon.browse(mdns::SERVICE_TYPE))
    {
        Ok(receiver) => receiver,
        Err(failure) => {
            let _ = daemon.shutdown();
            return Err(error(failure));
        }
    };
    std::thread::Builder::new()
        .name("hub-mdns-browse".to_owned())
        .spawn(move || {
            // The thread keeps the daemon. The loop ends when it stops.
            let _daemon = daemon;
            while let Ok(event) = receiver.recv() {
                match event {
                    ServiceEvent::ServiceResolved(service) => match sighting(&service) {
                        Ok(sighting) => {
                            discovery.apply(Event::Resolved(sighting));
                        }
                        Err(reason) => discovery.ignore(reason, service.get_fullname()),
                    },
                    ServiceEvent::ServiceRemoved(_, instance) => {
                        discovery.apply(Event::Removed { instance });
                    }
                    _ => {}
                }
            }
        })
        .map(drop)
        .map_err(|failure| format!("mDNS browse thread not started: {failure}"))
}

#[cfg(test)]
#[path = "hub_discovery_unit_tests.rs"]
mod tests;
