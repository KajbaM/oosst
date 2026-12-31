//! The limits of the TCP connections (NFR-REL-016, docs/14 §9).
//!
//! Each connection holds a file descriptor of the process, and the library
//! needs file descriptors too. The usual limit of Linux is 1024. Without a
//! limit here, one device in the network can take them all, also without a
//! client token: then the owner cannot connect and History cannot open.
//!
//! - One LAN address has at most [`PER_ADDRESS`] open connections
//!   ([`HUB_PER_ADDRESS`] on a hub), and all
//!   LAN addresses together have at most [`LAN_TOTAL`]. The station closes
//!   a connection above a limit at once and counts it (A10). A loopback
//!   peer has no limit.
//! - A device that disappears (a tablet that leaves the Wi-Fi) does not
//!   close its connection. The system finds this out after about
//!   [`GONE_AFTER`] and ends the connection.

use crate::diagnostics::StationStats;
use axum::serve::Listener;
use socket2::{SockRef, TcpKeepalive};
use std::{
    collections::BTreeMap,
    io::{self, IoSlice},
    net::{IpAddr, SocketAddr},
    pin::Pin,
    sync::{Arc, Mutex, PoisonError},
    task::{Context, Poll},
    time::Duration,
};
use tokio::{
    io::{AsyncRead, AsyncWrite, ReadBuf},
    net::{TcpListener, TcpStream},
};

/// The open connections of one LAN address. A browser uses 6 for the
/// requests and one WebSocket for each tab; a hub uses some for each of
/// its clients.
pub const PER_ADDRESS: usize = 64;
/// The same limit on a range hub. The hub page opens one WebSocket for each
/// lane, so two pages with all lanes and their requests must have room.
pub const HUB_PER_ADDRESS: usize = 2 * crate::hub_range::MAX_LANES + 32;
/// The open connections of all LAN addresses together.
pub const LAN_TOTAL: usize = 512;
/// The time without an answer of the peer after which a connection ends.
pub const GONE_AFTER: Duration = Duration::from_secs(60);
/// The same time for a connection of the hub to a lane (FR-HUB-022). The
/// hub waits for the file of a lane, and the other lanes wait for the hub.
pub const LANE_GONE_AFTER: Duration = Duration::from_secs(15);

/// The most data of a connection that waits in the system (NFR-LAT-002).
#[cfg(target_os = "linux")]
const UNSENT_BYTES: u32 = 16 * 1024;

/// The number of open connections of each LAN address.
pub type Open = Arc<Mutex<BTreeMap<IpAddr, usize>>>;

/// The listener of the station with the connection limits.
pub struct Connections {
    listener: TcpListener,
    open: Open,
    per_address: usize,
    stats: Arc<StationStats>,
}

impl Connections {
    pub fn new(listener: TcpListener, per_address: usize, stats: Arc<StationStats>) -> Self {
        Self {
            listener,
            open: Open::default(),
            per_address,
            stats,
        }
    }
}

impl Listener for Connections {
    type Io = Connection;
    type Addr = SocketAddr;

    async fn accept(&mut self) -> (Connection, SocketAddr) {
        loop {
            let (stream, peer) = Listener::accept(&mut self.listener).await;
            let slot = Slot::take(&self.open, peer.ip(), self.per_address, LAN_TOTAL);
            let Some(slot) = slot else {
                self.stats.connection_refused();
                // One line for each refusal could fill the log file.
                tracing::debug!(%peer, "connection above the limit closed");
                continue;
            };
            crate::network::no_send_delay(&stream);
            end_when_gone(&stream, GONE_AFTER);
            keep_send_queue_short(&stream);
            return (
                Connection {
                    stream,
                    _slot: slot,
                },
                peer,
            );
        }
    }

    fn local_addr(&self) -> io::Result<SocketAddr> {
        self.listener.local_addr()
    }
}

/// Limits the data that the system takes and has not sent yet. Without the
/// limit, it takes some 100 kB for a device with a weak Wi-Fi signal, and
/// the preview is then seconds old. With the limit, the frames wait in the
/// station, which leaves out the old ones. Windows has no such option. A
/// failure is logged (A10): the connection works.
fn keep_send_queue_short(stream: &TcpStream) {
    #[cfg(target_os = "linux")]
    if let Err(error) = SockRef::from(stream).set_tcp_notsent_lowat(UNSENT_BYTES) {
        tracing::warn!(%error, "could not limit the send queue of a connection");
    }
    #[cfg(not(target_os = "linux"))]
    let _ = stream;
}

/// Lets the system end the connection when the peer does not answer for
/// `after`. A failure is logged (A10): the connection works.
fn end_when_gone(stream: &TcpStream, after: Duration) {
    let socket = SockRef::from(stream);
    let keepalive = TcpKeepalive::new()
        .with_time(after / 2)
        .with_interval(after / 6)
        .with_retries(3);
    let set = socket.set_tcp_keepalive(&keepalive);
    // The keepalive runs only while no data waits for a confirmation. This
    // is the limit for a live stream.
    #[cfg(target_os = "linux")]
    let set = set.and_then(|()| socket.set_tcp_user_timeout(Some(after)));
    if let Err(error) = set {
        tracing::warn!(%error, "could not limit the wait for a device that is gone");
    }
}

/// Opens a connection of the hub to a lane. A lane without power or network
/// does not close it, so the system ends it after [`LANE_GONE_AFTER`]
/// (FR-HUB-022).
pub async fn connect_lane(address: SocketAddr) -> io::Result<TcpStream> {
    let stream = TcpStream::connect(address).await?;
    crate::network::no_send_delay(&stream);
    end_when_gone(&stream, LANE_GONE_AFTER);
    Ok(stream)
}

/// The place of one open connection (or preview) in the limits. A loopback
/// peer has none.
pub struct Slot(Option<(Open, IpAddr)>);

impl Slot {
    /// `None` when the limit of one address or of all addresses is reached.
    pub fn take(open: &Open, peer: IpAddr, per_address: usize, total: usize) -> Option<Self> {
        let peer = peer.to_canonical();
        if peer.is_loopback() {
            return Some(Self(None));
        }
        let mut counts = open.lock().unwrap_or_else(PoisonError::into_inner);
        let all: usize = counts.values().sum();
        let own = counts.get(&peer).copied().unwrap_or(0);
        if own >= per_address || all >= total {
            return None;
        }
        counts.insert(peer, own + 1);
        Some(Self(Some((Arc::clone(open), peer))))
    }
}

impl Drop for Slot {
    fn drop(&mut self) {
        let Some((open, peer)) = self.0.take() else {
            return;
        };
        let mut counts = open.lock().unwrap_or_else(PoisonError::into_inner);
        // The map has only the addresses with an open connection.
        match counts.get_mut(&peer) {
            Some(count) if *count > 1 => *count -= 1,
            _ => drop(counts.remove(&peer)),
        }
    }
}

/// An accepted connection. It holds its place in the limits until it ends.
pub struct Connection {
    stream: TcpStream,
    _slot: Slot,
}

impl AsyncRead for Connection {
    fn poll_read(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &mut ReadBuf<'_>,
    ) -> Poll<io::Result<()>> {
        Pin::new(&mut self.stream).poll_read(cx, buf)
    }
}

impl AsyncWrite for Connection {
    fn poll_write(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &[u8],
    ) -> Poll<io::Result<usize>> {
        Pin::new(&mut self.stream).poll_write(cx, buf)
    }

    fn poll_write_vectored(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        bufs: &[IoSlice<'_>],
    ) -> Poll<io::Result<usize>> {
        Pin::new(&mut self.stream).poll_write_vectored(cx, bufs)
    }

    fn is_write_vectored(&self) -> bool {
        self.stream.is_write_vectored()
    }

    fn poll_flush(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        Pin::new(&mut self.stream).poll_flush(cx)
    }

    fn poll_shutdown(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        Pin::new(&mut self.stream).poll_shutdown(cx)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn take(open: &Open, peer: IpAddr) -> Option<Slot> {
        Slot::take(open, peer, PER_ADDRESS, LAN_TOTAL)
    }

    fn ip(text: &str) -> IpAddr {
        text.parse().expect("ip")
    }

    /// NFR-REL-016: one address cannot take all connections, and a closed
    /// connection gives its place back.
    #[test]
    fn nfr_rel_016_one_address_has_a_limit() {
        let open = Open::default();
        let mut slots: Vec<Slot> = (0..PER_ADDRESS)
            .map(|_| take(&open, ip("192.168.1.20")).expect("below the limit"))
            .collect();
        assert!(take(&open, ip("192.168.1.20")).is_none());
        // The same device through an IPv6 socket.
        assert!(take(&open, ip("::ffff:192.168.1.20")).is_none());
        assert!(take(&open, ip("192.168.1.21")).is_some());
        slots.pop();
        assert!(take(&open, ip("192.168.1.20")).is_some());
        slots.clear();
        assert!(open.lock().expect("counts").is_empty(), "no old address");
    }

    /// NFR-REL-016: many addresses together have a limit, and a loopback
    /// peer (the owner at the station) has none.
    #[test]
    fn nfr_rel_016_the_owner_at_the_station_has_no_limit() {
        let open = Open::default();
        let mut slots = Vec::new();
        for host in 0..LAN_TOTAL {
            let peer = IpAddr::from([
                10,
                0,
                u8::try_from(host / 200).expect("u8"),
                u8::try_from(host % 200).expect("u8"),
            ]);
            slots.push(take(&open, peer).expect("below the limit"));
        }
        assert!(take(&open, ip("192.168.1.20")).is_none());
        for _ in 0..LAN_TOTAL {
            slots.push(take(&open, ip("127.0.0.1")).expect("no limit"));
        }
    }

    async fn accepted() -> (Connection, TcpStream) {
        let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
        let address = listener.local_addr().expect("address");
        let mut listener = Connections::new(listener, PER_ADDRESS, Arc::new(StationStats::new()));
        let client = TcpStream::connect(address).await.expect("connect");
        (Listener::accept(&mut listener).await.0, client)
    }

    /// NFR-LAT-002: the system does not keep a small live message back
    /// until the client confirms the message before it.
    #[tokio::test]
    async fn nfr_lat_002_an_accepted_connection_sends_at_once() {
        let (accepted, _client) = accepted().await;
        assert!(accepted.stream.nodelay().expect("option"));
    }

    /// NFR-LAT-002: old data does not wait in the system.
    #[cfg(target_os = "linux")]
    #[tokio::test]
    async fn nfr_lat_002_an_accepted_connection_has_a_short_send_queue() {
        let (accepted, _client) = accepted().await;
        let socket = SockRef::from(&accepted.stream);
        assert_eq!(socket.tcp_notsent_lowat().expect("option"), UNSENT_BYTES);
    }

    /// NFR-REL-016: the system ends the connection of a device that is
    /// gone.
    #[tokio::test]
    async fn nfr_rel_016_an_accepted_connection_ends_when_the_device_is_gone() {
        let (accepted, _client) = accepted().await;
        let socket = SockRef::from(&accepted.stream);
        assert!(socket.keepalive().expect("option"));
        #[cfg(target_os = "linux")]
        assert_eq!(socket.tcp_user_timeout().expect("option"), Some(GONE_AFTER));
    }

    /// FR-HUB-022: a lane without power does not hold the hub.
    #[tokio::test]
    async fn fr_hub_022_a_connection_to_a_lane_ends_when_the_lane_is_gone() {
        let lane = TcpListener::bind("127.0.0.1:0").await.expect("bind");
        let stream = connect_lane(lane.local_addr().expect("address"))
            .await
            .expect("connect");
        assert!(stream.nodelay().expect("option"));
        let socket = SockRef::from(&stream);
        assert!(socket.keepalive().expect("option"));
        #[cfg(target_os = "linux")]
        {
            let after = LANE_GONE_AFTER;
            assert_eq!(
                socket.tcp_keepalive_time().expect("option"),
                Duration::from_secs(7)
            );
            assert_eq!(socket.tcp_user_timeout().expect("option"), Some(after));
        }
    }
}
