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
use tokio::net::{TcpListener, TcpStream};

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

/// The text for a station that found no free port in `ports`.
pub fn no_port(ports: &[u16], error: &std::io::Error) -> String {
    let (name, use_) = match ports {
        [port] => (format!("the port {port}"), "uses it"),
        [first, .., last] => (format!("the ports {first} to {last}"), "uses them"),
        [] => ("a port".to_owned(), "uses it"),
    };
    let reason = if error.kind() == std::io::ErrorKind::AddrInUse {
        format!("another program {use_}")
    } else {
        error.to_string()
    };
    format!(
        "OOSST cannot use {name}: {reason}. To select another port, start OOSST \
         with the option `--port`, for example `--port 9080`."
    )
}

/// Turns on `TCP_NODELAY` for one connection (NFR-LAT-002). A failure is
/// logged (A10): the connection works, but its messages can be late.
///
/// Without it, the system keeps a small packet back until the client
/// confirms the packet before it. A live `aim` message then waits up to
/// 40 ms, or for one Wi-Fi round trip.
pub fn no_send_delay(stream: &TcpStream) {
    if let Err(error) = stream.set_nodelay(true) {
        tracing::warn!(%error, "could not turn on TCP_NODELAY");
    }
}

/// The kind of a LAN address, in rank order (FR-NET-003, docs/14 §9).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum AddressKind {
    /// An IPv4 address of an interface with an IPv4 default route.
    DefaultRoute,
    /// Another IPv4 address that is not loopback.
    Lan,
    /// An address of a virtual interface, or a link-local address.
    Virtual,
    /// `<first label>.local`.
    Mdns,
    /// The host name of the system.
    HostName,
}

impl AddressKind {
    /// The name in `GET /api/v1/network` (docs/17 §4.8).
    pub fn as_str(self) -> &'static str {
        match self {
            Self::DefaultRoute => "default_route",
            Self::Lan => "lan",
            Self::Virtual => "virtual",
            Self::Mdns => "mdns",
            Self::HostName => "host_name",
        }
    }
}

/// One LAN host name of the station, with the interface of its address.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LanAddress {
    /// `host:port`, lower case.
    pub host: String,
    /// The interface name; `None` for a host name.
    pub interface: Option<String>,
    pub kind: AddressKind,
}

/// Name prefixes of virtual interfaces: container, VM and bridge
/// interfaces. A remote device usually cannot reach their addresses. The
/// last three are the adapter names of Hyper-V and WSL, VirtualBox and
/// VMware on Windows (`windows-native-texts`).
const VIRTUAL_PREFIXES: [&str; 15] = [
    "docker",
    "br-",
    "veth",
    "virbr",
    "vmnet",
    "vboxnet",
    "lxcbr",
    "lxdbr",
    "podman",
    "cni",
    "flannel",
    "cali",
    "vEthernet",
    "VirtualBox",
    "VMware",
];

/// The metric of the IPv4 default route of each interface, from the text
/// of `/proc/net/route`. A route counts when its destination and its mask
/// are `00000000` and the flag `RTF_UP` (0x1) is set. Malformed lines are
/// ignored.
fn default_routes(routes: &str) -> std::collections::BTreeMap<String, u32> {
    let mut metrics = std::collections::BTreeMap::new();
    for line in routes.lines().skip(1) {
        let fields: Vec<&str> = line.split_whitespace().collect();
        let [name, destination, _, flags, _, _, metric, mask, ..] = fields.as_slice() else {
            continue;
        };
        let up = u32::from_str_radix(flags, 16).is_ok_and(|flags| flags & 0x1 != 0);
        let Ok(metric) = metric.parse::<u32>() else {
            continue;
        };
        if *destination == "00000000" && *mask == "00000000" && up {
            let best = metrics.entry((*name).to_owned()).or_insert(metric);
            *best = (*best).min(metric);
        }
    }
    metrics
}

/// The LAN host names in rank order (design of `qr-address-selection`
/// D1). The sort key is the kind, the route metric, the interface name and
/// the address. `routes` is the text of `/proc/net/route`; `None` gives no
/// default route. One address on two interfaces is listed once, with its
/// best rank. A host name with characters outside `a-z`, `0-9`, `-` and
/// `.` is not used (fail closed).
pub fn rank_addresses(
    interfaces: &[(String, IpAddr)],
    routes: Option<&str>,
    host_name: Option<&str>,
    port: u16,
) -> Vec<LanAddress> {
    let metrics = routes.map(default_routes).unwrap_or_default();
    let mut ranked: Vec<(AddressKind, u32, String, Ipv4Addr)> = Vec::new();
    for (name, address) in interfaces {
        let IpAddr::V4(ip) = address.to_canonical() else {
            continue;
        };
        if ip.is_loopback() || ip.is_unspecified() || ip.is_multicast() || ip.is_broadcast() {
            continue;
        }
        let is_virtual = ip.is_link_local()
            || VIRTUAL_PREFIXES
                .iter()
                .any(|prefix| name.starts_with(prefix));
        let (kind, metric) = match metrics.get(name) {
            Some(&metric) if !is_virtual => (AddressKind::DefaultRoute, metric),
            _ if is_virtual => (AddressKind::Virtual, u32::MAX),
            _ => (AddressKind::Lan, u32::MAX),
        };
        ranked.push((kind, metric, name.clone(), ip));
    }
    ranked.sort();
    let mut addresses: Vec<LanAddress> = Vec::new();
    for (kind, _, name, ip) in ranked {
        let host = format!("{ip}:{port}");
        if addresses.iter().any(|address| address.host == host) {
            continue;
        }
        addresses.push(LanAddress {
            host,
            interface: (!name.is_empty()).then_some(name),
            kind,
        });
    }
    if let Some(name) = host_name.and_then(valid_host_name) {
        addresses.push(LanAddress {
            host: format!("{}:{port}", mdns_host(&name)),
            interface: None,
            kind: AddressKind::Mdns,
        });
        addresses.push(LanAddress {
            host: format!("{name}:{port}"),
            interface: None,
            kind: AddressKind::HostName,
        });
    }
    addresses
}

/// The LAN host names of `addresses` without interface names or routes
/// (tests): each IPv4 address that is not loopback, then the host names.
#[cfg(test)]
pub fn lan_hosts(addresses: &[IpAddr], host_name: Option<&str>, port: u16) -> Vec<LanAddress> {
    let interfaces: Vec<(String, IpAddr)> = addresses
        .iter()
        .map(|address| (String::new(), *address))
        .collect();
    rank_addresses(&interfaces, None, host_name, port)
}

/// The host of the QR codes (design of `qr-address-selection` D4):
/// `selected` with `port` when `addresses` has it, else the first address.
/// The second value is false when `selected` is set and not available.
pub fn qr_host(
    addresses: &[LanAddress],
    selected: Option<&str>,
    port: u16,
) -> (Option<String>, bool) {
    let wanted = selected.map(|host| format!("{}:{port}", host.to_ascii_lowercase()));
    match wanted {
        Some(wanted) if addresses.iter().any(|address| address.host == wanted) => {
            (Some(wanted), true)
        }
        other => (
            addresses.first().map(|address| address.host.clone()),
            other.is_none(),
        ),
    }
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

/// The interfaces and their addresses. A read error gives no address
/// (fail closed) and a warning (A10).
pub fn interface_addresses() -> Vec<(String, IpAddr)> {
    match if_addrs::get_if_addrs() {
        Ok(interfaces) => interfaces
            .iter()
            .map(|interface| (interface.name.clone(), interface.ip()))
            .collect(),
        Err(error) => {
            tracing::warn!(%error, "network interfaces not read; LAN addresses refused");
            Vec::new()
        }
    }
}

/// The text of `/proc/net/route`, else `None` with a warning. Only Linux
/// has it (Q-PLAT-2).
fn route_table() -> Option<String> {
    #[cfg(target_os = "linux")]
    {
        match std::fs::read_to_string("/proc/net/route") {
            Ok(text) => Some(text),
            Err(error) => {
                tracing::warn!(%error, "route table not read; no default-route rank");
                None
            }
        }
    }
    #[cfg(not(target_os = "linux"))]
    {
        None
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

/// The LAN host names of this computer now, in rank order. It does
/// blocking system calls; do not call it on the request path.
pub fn current_hosts(port: u16) -> Vec<LanAddress> {
    rank_addresses(
        &interface_addresses(),
        route_table().as_deref(),
        host_name().as_deref(),
        port,
    )
}

/// Keeps the LAN part of the shared policy (FR-NET-001).
pub struct LanHosts {
    base: Policy,
    shared: SharedPolicy,
    hosts: Vec<LanAddress>,
}

impl LanHosts {
    /// Puts `base` plus `hosts` in `shared`.
    pub fn new(base: Policy, shared: SharedPolicy, hosts: Vec<LanAddress>) -> Self {
        shared.store(Arc::new(base.with_lan_hosts(&hosts)));
        Self {
            base,
            shared,
            hosts,
        }
    }

    pub fn hosts(&self) -> &[LanAddress] {
        &self.hosts
    }

    /// Replaces the LAN host names. Returns true if they or their rank
    /// order changed.
    pub fn update(&mut self, hosts: Vec<LanAddress>) -> bool {
        if hosts == self.hosts {
            return false;
        }
        let names = |list: &[LanAddress]| -> BTreeSet<String> {
            list.iter().map(|address| address.host.clone()).collect()
        };
        let (new, old) = (names(&hosts), names(&self.hosts));
        tracing::info!(
            added = ?new.difference(&old).collect::<Vec<_>>(),
            removed = ?old.difference(&new).collect::<Vec<_>>(),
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
    interface_addresses()
        .into_iter()
        .find_map(|(_, ip)| match ip {
            IpAddr::V4(ip) if !ip.is_loopback() && !ip.is_link_local() => Some(ip),
            _ => None,
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    use oosst_core::settings::Settings;
    use tokio::net::TcpStream;

    fn interfaces(list: &[(&str, &str)]) -> Vec<(String, IpAddr)> {
        list.iter()
            .map(|(name, ip)| ((*name).to_owned(), ip.parse().expect("ip")))
            .collect()
    }

    fn hosts_of(addresses: &[LanAddress]) -> Vec<&str> {
        addresses
            .iter()
            .map(|address| address.host.as_str())
            .collect()
    }

    /// `/proc/net/route` of a laptop on Wi-Fi with Docker.
    const ROUTES: &str =
        "Iface\tDestination\tGateway \tFlags\tRefCnt\tUse\tMetric\tMask\t\tMTU\tWindow\tIRTT\n\
        wlp0s20f3\t00000000\t0164A8C0\t0003\t0\t0\t600\t00000000\t0\t0\t0\n\
        wlp0s20f3\t0064A8C0\t00000000\t0001\t0\t0\t600\t00FFFFFF\t0\t0\t0\n\
        docker0\t000011AC\t00000000\t0001\t0\t0\t0\t0000FFFF\t0\t0\t0\n";

    #[test]
    fn fr_net_003_rank_puts_default_route_first() {
        let list = interfaces(&[
            ("docker0", "172.17.0.1"),
            ("enp3s0", "10.1.1.5"),
            ("lo", "127.0.0.1"),
            ("wlp0s20f3", "192.168.100.9"),
        ]);
        let ranked = rank_addresses(&list, Some(ROUTES), Some("range-pc"), 8080);
        assert_eq!(
            hosts_of(&ranked),
            [
                "192.168.100.9:8080",
                "10.1.1.5:8080",
                "172.17.0.1:8080",
                "range-pc.local:8080",
                "range-pc:8080",
            ]
        );
        assert_eq!(ranked[0].kind, AddressKind::DefaultRoute);
        assert_eq!(ranked[0].interface.as_deref(), Some("wlp0s20f3"));
        assert_eq!(ranked[1].kind, AddressKind::Lan);
        assert_eq!(ranked[2].kind, AddressKind::Virtual);
        assert_eq!(ranked[3].kind, AddressKind::Mdns);
        assert_eq!(ranked[3].interface, None);
        assert_eq!(ranked[4].kind, AddressKind::HostName);

        // Two default routes: the lower metric comes first.
        let routes =
            format!("{ROUTES}enp3s0\t00000000\t0101010A\t0003\t0\t0\t100\t00000000\t0\t0\t0\n");
        let ranked = rank_addresses(&list, Some(&routes), None, 8080);
        assert_eq!(
            hosts_of(&ranked),
            ["10.1.1.5:8080", "192.168.100.9:8080", "172.17.0.1:8080"]
        );
        // A route that is not up does not count.
        let down = ROUTES.replace("0164A8C0\t0003", "0164A8C0\t0002");
        let ranked = rank_addresses(&list, Some(&down), None, 8080);
        assert_eq!(ranked[0].host, "10.1.1.5:8080");
    }

    /// `windows-native-texts`: Windows has no `/proc/net/route`, and its
    /// interface names are adapter names. The adapters of Hyper-V, WSL,
    /// VirtualBox and VMware rank after the Wi-Fi and Ethernet adapters,
    /// so the QR code does not use a host-only address.
    #[test]
    fn fr_net_003_rank_puts_windows_virtual_adapters_last() {
        let list = interfaces(&[
            ("Ethernet 2", "10.1.1.5"),
            ("VMware Network Adapter VMnet8", "192.168.229.1"),
            ("VirtualBox Host-Only Network", "192.168.56.1"),
            ("Wi-Fi", "192.168.100.9"),
            ("vEthernet (WSL)", "172.29.16.1"),
            ("vEthernet (Default Switch)", "172.20.80.1"),
        ]);
        let ranked = rank_addresses(&list, None, Some("RANGE-PC"), 8080);
        assert_eq!(
            hosts_of(&ranked),
            [
                "10.1.1.5:8080",
                "192.168.100.9:8080",
                "192.168.229.1:8080",
                "192.168.56.1:8080",
                "172.20.80.1:8080",
                "172.29.16.1:8080",
                "range-pc.local:8080",
                "range-pc:8080",
            ]
        );
        assert_eq!(ranked[1].kind, AddressKind::Lan);
        assert_eq!(ranked[2].kind, AddressKind::Virtual);
    }

    #[test]
    fn fr_net_003_rank_puts_virtual_and_link_local_last() {
        let list = interfaces(&[
            ("br-1a2b3c", "172.18.0.1"),
            ("veth9f8e", "169.254.10.2"),
            ("virbr0", "192.168.122.1"),
            ("eth0", "169.254.3.4"),
            ("wg0", "10.8.0.2"),
            ("eth1", "192.168.1.20"),
        ]);
        let ranked = rank_addresses(&list, Some(""), None, 8080);
        assert_eq!(
            hosts_of(&ranked),
            [
                "192.168.1.20:8080",
                "10.8.0.2:8080",
                "172.18.0.1:8080",
                "169.254.3.4:8080",
                "169.254.10.2:8080",
                "192.168.122.1:8080",
            ]
        );
        assert!(ranked[2..]
            .iter()
            .all(|address| address.kind == AddressKind::Virtual));
        // One address on two interfaces is listed once, with the best rank.
        let twice = interfaces(&[("docker0", "10.0.0.7"), ("eth0", "10.0.0.7")]);
        let ranked = rank_addresses(&twice, None, None, 8080);
        assert_eq!(hosts_of(&ranked), ["10.0.0.7:8080"]);
        assert_eq!(ranked[0].interface.as_deref(), Some("eth0"));
    }

    #[test]
    fn fr_net_003_rank_without_route_table_uses_prefixes() {
        let list = interfaces(&[("docker0", "172.17.0.1"), ("wlp0s20f3", "192.168.100.9")]);
        let ranked = rank_addresses(&list, None, None, 8080);
        assert_eq!(hosts_of(&ranked), ["192.168.100.9:8080", "172.17.0.1:8080"]);
        assert_eq!(ranked[0].kind, AddressKind::Lan);
        // A malformed route table gives no default route and no panic.
        let ranked = rank_addresses(&list, Some("garbage\n\t\t\n00000000"), None, 8080);
        assert_eq!(ranked[0].host, "192.168.100.9:8080");
    }

    #[tokio::test]
    async fn fr_net_001_nfr_sec_001_default_binds_loopback_only() {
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
        let error = bind(true, [port]).await.expect_err("in use");
        let text = no_port(&[port], &error);
        let start = format!("OOSST cannot use the port {port}: another program uses it. ");
        assert!(
            text.starts_with(&start) && text.contains("`--port`"),
            "{text}"
        );
        let all = no_port(&[8080, 8081, 8089], &error);
        assert!(all.contains("the ports 8080 to 8089: another program uses them"));
        let refused = std::io::Error::from(std::io::ErrorKind::PermissionDenied);
        assert!(no_port(&[80], &refused).contains("the port 80: permission denied"));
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
        let names: BTreeSet<String> = hosts.iter().map(|address| address.host.clone()).collect();
        let expected: BTreeSet<String> = [
            "10.0.0.5:8080",
            "192.168.1.10:8080",
            "range-pc.lan:8080",
            "range-pc.local:8080",
        ]
        .map(str::to_owned)
        .into();
        assert_eq!(names, expected);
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
