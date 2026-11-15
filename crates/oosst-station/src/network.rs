//! LAN binding and the LAN host names (FR-NET-001, docs/14 §9, docs/17
//! §1, ADR-012, ADR-013).
//!
//! The station reads `network.lan_enabled` once at start (`x-apply:
//! restart`). With the value false, it binds `127.0.0.1` only. With the
//! value true, it binds `0.0.0.0` with the same port fallback. Then the
//! `Host` and `Origin` checks also accept the IPv4 address of each
//! interface, the host name and `<host name>.local`, with the bound port.
//!
//! A background task reads the interface list every 10 s. It replaces
//! the policy of the guard in one atomic step, so a DHCP change works
//! without a restart. The request path only loads the current policy. It
//! does no system call and takes no lock.
//!
//! The station binds IPv4 only (`0.0.0.0`). Thus the LAN host names have
//! no IPv6 address, because no request can arrive on one.

use crate::security::{Policy, SharedPolicy};
use std::{
    collections::BTreeSet,
    net::{IpAddr, Ipv4Addr},
    sync::Arc,
    time::Duration,
};
use tokio::net::TcpListener;

/// The period of the interface-list refresh (ADR-013).
pub const REFRESH: Duration = Duration::from_secs(10);

/// The bind address for the value of `network.lan_enabled`.
pub fn bind_ip(lan_enabled: bool) -> Ipv4Addr {
    if lan_enabled {
        Ipv4Addr::UNSPECIFIED
    } else {
        Ipv4Addr::LOCALHOST
    }
}

/// Binds the first free port of `ports` on [`bind_ip`] (docs/17 §1).
pub async fn bind(
    lan_enabled: bool,
    ports: impl IntoIterator<Item = u16>,
) -> std::io::Result<TcpListener> {
    let ip = bind_ip(lan_enabled);
    let mut last_error = None;
    for port in ports {
        match TcpListener::bind((ip, port)).await {
            Ok(listener) => return Ok(listener),
            Err(error) => {
                tracing::warn!(%ip, port, %error, "station port unavailable");
                last_error = Some(error);
            }
        }
    }
    Err(last_error.unwrap_or_else(|| {
        std::io::Error::new(std::io::ErrorKind::InvalidInput, "no station port to bind")
    }))
}

/// The `host:port` names of the LAN: each IPv4 address that is not
/// loopback, the host name and `<first label>.local`. A host name with
/// characters outside `a-z`, `0-9`, `-` and `.` is not used (fail closed).
pub fn lan_hosts(addresses: &[IpAddr], host_name: Option<&str>, port: u16) -> BTreeSet<String> {
    let mut hosts = BTreeSet::new();
    for address in addresses {
        if let IpAddr::V4(ip) = address.to_canonical() {
            if !(ip.is_loopback() || ip.is_unspecified() || ip.is_multicast() || ip.is_broadcast())
            {
                hosts.insert(format!("{ip}:{port}"));
            }
        }
    }
    if let Some(name) = host_name.and_then(valid_host_name) {
        hosts.insert(format!("{}:{port}", mdns_host(&name)));
        hosts.insert(format!("{name}:{port}"));
    }
    hosts
}

/// The host name in lower case, without a final dot. `None` for a name
/// with characters outside `a-z`, `0-9`, `-` and `.` (fail closed).
pub fn valid_host_name(host_name: &str) -> Option<String> {
    let name = host_name.trim().trim_end_matches('.').to_ascii_lowercase();
    let valid = !name.is_empty()
        && name.len() <= 253
        && name != "localhost"
        && name
            .split('.')
            .all(|label| !label.is_empty() && !label.starts_with('-') && !label.ends_with('-'))
        && name
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-' || byte == b'.');
    valid.then_some(name)
}

/// The mDNS name of a valid host name: `<first label>.local` (FR-NET-004).
pub fn mdns_host(valid_name: &str) -> String {
    let label = valid_name.split('.').next().unwrap_or(valid_name);
    format!("{label}.local")
}

/// The addresses of the network interfaces. A read error gives no
/// address (fail closed) and a warning (A10).
pub fn interface_addresses() -> Vec<IpAddr> {
    match if_addrs::get_if_addrs() {
        Ok(interfaces) => interfaces.iter().map(if_addrs::Interface::ip).collect(),
        Err(error) => {
            tracing::warn!(%error, "network interfaces not read; LAN addresses refused");
            Vec::new()
        }
    }
}

/// The host name of this computer, if the system gives one.
pub fn host_name() -> Option<String> {
    #[cfg(target_os = "linux")]
    {
        std::fs::read_to_string("/proc/sys/kernel/hostname")
            .ok()
            .map(|name| name.trim().to_owned())
            .filter(|name| !name.is_empty())
    }
    #[cfg(not(target_os = "linux"))]
    {
        std::env::var("COMPUTERNAME").ok()
    }
}

/// The lane of the station (FR-PAR-019, docs/17 §3.2).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Lane {
    /// `station.lane_name`, else the host name, else `OOSST station`.
    pub name: String,
    /// `station.lane_number`.
    pub number: u16,
}

/// The lane of the settings `station`. A lane name that is null or
/// empty gives the host name. `x-apply: live`: read it at each use.
pub fn lane(station: &oosst_core::settings::StationSettings) -> Lane {
    Lane {
        name: crate::mdns::station_name(station.lane_name.as_deref(), host_name().as_deref()),
        number: station.lane_number,
    }
}

/// The LAN host names of this computer now. It does blocking system
/// calls; do not call it on the request path.
pub fn current_hosts(port: u16) -> BTreeSet<String> {
    lan_hosts(&interface_addresses(), host_name().as_deref(), port)
}

/// Keeps the LAN part of the shared policy (FR-NET-001).
pub struct LanHosts {
    base: Policy,
    shared: SharedPolicy,
    hosts: BTreeSet<String>,
}

impl LanHosts {
    /// Puts `base` plus `hosts` in `shared`.
    pub fn new(base: Policy, shared: SharedPolicy, hosts: BTreeSet<String>) -> Self {
        shared.store(Arc::new(base.with_lan_hosts(&hosts)));
        Self {
            base,
            shared,
            hosts,
        }
    }

    pub fn hosts(&self) -> &BTreeSet<String> {
        &self.hosts
    }

    /// Replaces the LAN host names. Returns true if they changed.
    pub fn update(&mut self, hosts: BTreeSet<String>) -> bool {
        if hosts == self.hosts {
            return false;
        }
        tracing::info!(
            added = ?hosts.difference(&self.hosts).collect::<Vec<_>>(),
            removed = ?self.hosts.difference(&hosts).collect::<Vec<_>>(),
            "LAN host names changed"
        );
        self.shared
            .store(Arc::new(self.base.with_lan_hosts(&hosts)));
        self.hosts = hosts;
        true
    }

    /// Reads the interface list every [`REFRESH`] in a blocking thread.
    pub fn spawn_refresh(mut self, port: u16) {
        tokio::spawn(async move {
            let mut tick = tokio::time::interval(REFRESH);
            tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
            tick.tick().await;
            loop {
                tick.tick().await;
                match tokio::task::spawn_blocking(move || current_hosts(port)).await {
                    Ok(hosts) => {
                        self.update(hosts);
                    }
                    Err(error) => tracing::warn!(%error, "LAN host names not refreshed"),
                }
            }
        });
    }
}

/// The first IPv4 address of this computer that is not loopback.
#[cfg(test)]
pub fn lan_ipv4() -> Option<Ipv4Addr> {
    interface_addresses().into_iter().find_map(|ip| match ip {
        IpAddr::V4(ip) if !ip.is_loopback() && !ip.is_link_local() => Some(ip),
        _ => None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use oosst_core::settings::Settings;
    use tokio::net::TcpStream;

    #[tokio::test]
    async fn fr_net_001_default_binds_loopback_only() {
        let lan_enabled = Settings::default().network.lan_enabled;
        assert!(!lan_enabled, "LAN access is off by default");
        let listener = bind(lan_enabled, [0]).await.expect("bind");
        let address = listener.local_addr().expect("address");
        assert_eq!(address.ip(), IpAddr::V4(Ipv4Addr::LOCALHOST));
        let port = address.port();
        assert!(TcpStream::connect((Ipv4Addr::LOCALHOST, port))
            .await
            .is_ok());
        match lan_ipv4() {
            Some(ip) => assert!(
                TcpStream::connect((ip, port)).await.is_err(),
                "a LAN address must not reach a local-only station"
            ),
            None => eprintln!("SKIP connect part: this computer has no LAN IPv4 address"),
        }
    }

    #[tokio::test]
    async fn fr_net_001_lan_enabled_binds_all_interfaces() {
        let listener = bind(true, [0]).await.expect("bind");
        let address = listener.local_addr().expect("address");
        assert_eq!(address.ip(), IpAddr::V4(Ipv4Addr::UNSPECIFIED));
        let port = address.port();
        assert!(TcpStream::connect((Ipv4Addr::LOCALHOST, port))
            .await
            .is_ok());
        match lan_ipv4() {
            Some(ip) => assert!(
                TcpStream::connect((ip, port)).await.is_ok(),
                "a LAN address must reach the station"
            ),
            None => eprintln!("SKIP connect part: this computer has no LAN IPv4 address"),
        }
        // A busy port gives the next candidate, as on loopback.
        let next = bind(true, [port, 0]).await.expect("fallback");
        assert_ne!(next.local_addr().expect("address").port(), port);
        assert!(bind(true, [port]).await.is_err());
    }

    #[test]
    fn fr_net_001_lan_host_names_pass_the_host_check() {
        let addresses: Vec<IpAddr> = [
            "192.168.1.10",
            "127.0.0.1",
            "0.0.0.0",
            "::1",
            "fe80::1",
            "::ffff:10.0.0.5",
        ]
        .iter()
        .map(|ip| ip.parse().expect("ip"))
        .collect();
        let hosts = lan_hosts(&addresses, Some(" Range-PC.lan.\n"), 8080);
        let expected: BTreeSet<String> = [
            "10.0.0.5:8080",
            "192.168.1.10:8080",
            "range-pc.lan:8080",
            "range-pc.local:8080",
        ]
        .map(str::to_owned)
        .into();
        assert_eq!(hosts, expected);
        for bad in ["", "localhost", "evil host", "a/b", "-x", "x..y", "x\u{e9}"] {
            assert!(
                lan_hosts(&[], Some(bad), 8080).is_empty(),
                "host name {bad:?}"
            );
        }

        let shared = crate::security::shared(Policy::new(8080, &[]));
        let mut lan = LanHosts::new(Policy::new(8080, &[]), Arc::clone(&shared), hosts);
        let policy = shared.load();
        for host in [
            "192.168.1.10:8080",
            "RANGE-PC.local:8080",
            "range-pc.lan:8080",
            "127.0.0.1:8080",
        ] {
            assert!(policy.host_allowed(Some(host)), "{host}");
        }
        assert!(policy.origin_allowed(Some("http://range-pc.local:8080")));
        assert!(policy.origin_allowed(Some("http://192.168.1.10:8080")));
        // DNS rebinding stays blocked: only known names pass.
        for host in [
            "attacker.example:8080",
            "192.168.1.10:8081",
            "192.168.1.10",
            "range-pc.local.attacker.example:8080",
            "192.168.1.11:8080",
        ] {
            assert!(!policy.host_allowed(Some(host)), "{host}");
        }
        assert!(!policy.origin_allowed(Some("http://attacker.example")));

        // A DHCP change: the refresh replaces the list in one step.
        let renewed = lan_hosts(&["192.168.1.77".parse().expect("ip")], None, 8080);
        assert!(lan.update(renewed.clone()));
        assert!(!lan.update(renewed));
        let policy = shared.load();
        assert!(policy.host_allowed(Some("192.168.1.77:8080")));
        assert!(!policy.host_allowed(Some("192.168.1.10:8080")));
        assert!(!policy.host_allowed(Some("range-pc.local:8080")));
        assert!(policy.host_allowed(Some("localhost:8080")));
    }
}
