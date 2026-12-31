//! The HTTP client of the hub (FR-HUB-002, ADR-023, NFR-SEC-002).
//!
//! Only the hub uses this module: the station routes that call it answer
//! 409 in station mode, and a station starts no hub task. The client:
//! - takes only `http://<host>[:<port>][/]` ([`parse_url`]);
//! - resolves a host name once, and refuses the request when an address
//!   is not loopback, private or link-local
//!   ([`crate::hub_discovery::is_local_address`]);
//! - sends one request with HTTP/1.1 on `hyper` ([`call`]): `GET
//!   /api/v1/info`, for the pairing (FR-HUB-003) `POST
//!   /api/v1/pairing/complete` and `GET /api/v1/pairing/me`, and for the
//!   range commands (FR-HUB-005) `POST /api/v1/session` and `POST
//!   /api/v1/session/action`. Each request
//!   has a connect time-out of 3 s, a total time-out of 5 s and a body
//!   limit of 64 KiB. It follows no redirect and reads no proxy variable.

use bytes::Bytes;
use http_body_util::{BodyExt, Full, Limited};
use serde_json::Value;
use std::{
    future::Future,
    net::{IpAddr, SocketAddr},
    time::Duration,
};

/// The time and size limits of one request.
#[derive(Clone, Copy, Debug)]
pub struct Limits {
    pub connect: Duration,
    pub total: Duration,
    pub body_bytes: usize,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            connect: Duration::from_secs(3),
            total: Duration::from_secs(5),
            body_bytes: 64 * 1024,
        }
    }
}

/// The host of a station URL.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Host {
    Ip(IpAddr),
    Name(String),
}

/// A parsed station URL.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StationUrl {
    pub host: Host,
    pub port: u16,
}

impl StationUrl {
    /// The URL in its normal form, `http://<host>:<port>/`.
    pub fn text(&self) -> String {
        format!("http://{}/", self.authority())
    }

    /// The `Host` header value.
    pub fn authority(&self) -> String {
        match &self.host {
            Host::Ip(IpAddr::V6(ip)) => format!("[{ip}]:{}", self.port),
            Host::Ip(ip) => format!("{ip}:{}", self.port),
            Host::Name(name) => format!("{name}:{}", self.port),
        }
    }
}

/// A failure of the hub client, with its docs/17 §4.9 answer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Failure {
    /// 400 `invalid_args`: the URL is not a station URL.
    Invalid(String),
    /// 400 `invalid_args`: the address is not local (ADR-023).
    NotLocal(IpAddr),
    /// 502 `station_unreachable`: no connection, or the name has no
    /// address.
    Unreachable(String),
    /// 504 `station_timeout`: no answer in the time limit.
    Timeout,
    /// 502 `station_invalid_answer`, with the reason.
    Answer(&'static str),
}

/// Parses a station URL: `http://`, a host (an IP address or a host
/// name), an optional port (default 80) and an optional `/`. Each other
/// part is refused: user, path, query and fragment.
pub fn parse_url(text: &str) -> Result<StationUrl, Failure> {
    let invalid = |message: &str| Failure::Invalid(message.to_owned());
    let text = text.trim();
    let rest = text
        .get(..7)
        .filter(|scheme| scheme.eq_ignore_ascii_case("http://"))
        .and_then(|_| text.get(7..))
        .ok_or_else(|| invalid("the station URL must start with http://"))?;
    let authority = rest.strip_suffix('/').unwrap_or(rest);
    if authority.is_empty() {
        return Err(invalid("the station URL has no host"));
    }
    if authority.contains(['/', '?', '#', '@', '\\', ' ']) {
        return Err(invalid(
            "the station URL must have only a host and a port, for example http://192.168.1.21:8080/",
        ));
    }
    let (host, port) = if let Some(bracketed) = authority.strip_prefix('[') {
        let (ip, after) = bracketed
            .split_once(']')
            .ok_or_else(|| invalid("the IPv6 address has no ]"))?;
        let ip: std::net::Ipv6Addr = ip
            .parse()
            .map_err(|_| invalid("the IPv6 address is not valid"))?;
        let port = match after {
            "" => None,
            port => Some(
                port.strip_prefix(':')
                    .ok_or_else(|| invalid("the port must follow a colon"))?,
            ),
        };
        (Host::Ip(IpAddr::V6(ip)), port)
    } else {
        let (host, port) = match authority.split_once(':') {
            Some((host, port)) => (host, Some(port)),
            None => (authority, None),
        };
        let host = match host.parse::<std::net::Ipv4Addr>() {
            Ok(ip) => Host::Ip(IpAddr::V4(ip)),
            Err(_) => Host::Name(host_name(host).ok_or_else(|| invalid("the host is not valid"))?),
        };
        (host, port)
    };
    let port = match port {
        None => 80,
        Some(port) => port
            .parse::<u16>()
            .ok()
            .filter(|port| *port != 0)
            .ok_or_else(|| invalid("the port must be a number from 1 to 65535"))?,
    };
    Ok(StationUrl { host, port })
}

/// A valid DNS host name in lower case: labels of letters, digits and
/// `-`, with dots between them.
fn host_name(host: &str) -> Option<String> {
    let valid = !host.is_empty()
        && host.len() <= 253
        && host.split('.').all(|label| {
            !label.is_empty()
                && label.len() <= 63
                && !label.starts_with('-')
                && !label.ends_with('-')
                && label.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
        })
        // A name of digits and dots only is a wrong IPv4 address.
        && !host.chars().all(|c| c.is_ascii_digit() || c == '.');
    valid.then(|| host.to_ascii_lowercase())
}

/// The time limit for the address of a host name. The OS can need much more
/// time when no name server answers, and the check of all lanes waits.
const NAME_TIME: Duration = Duration::from_secs(5);

/// The addresses of the host `name` from the `answer` of the OS.
async fn resolved<T: Iterator<Item = SocketAddr>>(
    name: &str,
    limit: Duration,
    answer: impl Future<Output = std::io::Result<T>>,
) -> Result<Vec<SocketAddr>, Failure> {
    let none =
        |reason: String| Failure::Unreachable(format!("the name {name} has no address: {reason}"));
    match tokio::time::timeout(limit, answer).await {
        Ok(Ok(found)) => Ok(found.collect()),
        Ok(Err(error)) => Err(none(error.to_string())),
        Err(_) => Err(none("no answer in time".to_owned())),
    }
}

/// The socket addresses of `url`. A host name is resolved once. Each
/// address must pass `check`, else the result is [`Failure::NotLocal`]
/// with the first refused address.
pub async fn addresses(
    url: &StationUrl,
    check: impl Fn(IpAddr) -> bool,
) -> Result<Vec<SocketAddr>, Failure> {
    let mut found: Vec<SocketAddr> = match &url.host {
        Host::Ip(ip) => vec![SocketAddr::new(*ip, url.port)],
        Host::Name(name) => {
            let answer = tokio::net::lookup_host((name.as_str(), url.port));
            resolved(name, NAME_TIME, answer).await?
        }
    };
    found.sort_unstable();
    found.dedup();
    if let Some(refused) = found.iter().find(|address| !check(address.ip())) {
        return Err(Failure::NotLocal(refused.ip()));
    }
    if found.is_empty() {
        return Err(Failure::Unreachable("the name has no address".to_owned()));
    }
    Ok(found)
}

/// Aborts the connection task when the request ends.
struct AbortOnDrop(tokio::task::JoinHandle<()>);

impl Drop for AbortOnDrop {
    fn drop(&mut self) {
        self.0.abort();
    }
}

/// One request of the hub to a station.
#[derive(Clone, Copy, Debug)]
pub struct Call<'a> {
    pub method: &'a str,
    pub path: &'a str,
    /// A JSON body, else no body.
    pub body: Option<&'a Value>,
    /// The client token of the station (`Authorization: Bearer`).
    pub bearer: Option<&'a str>,
}

impl<'a> Call<'a> {
    /// A `GET` of `path` without a token.
    pub fn get(path: &'a str) -> Self {
        Self {
            method: "GET",
            path,
            body: None,
            bearer: None,
        }
    }
}

/// Sends `call` to the station at `address` and gives the status and
/// the JSON answer (`null` when the answer is not JSON). `authority` is
/// the `Host` header. A redirect is refused.
pub async fn call(
    address: SocketAddr,
    authority: &str,
    call: Call<'_>,
    limits: Limits,
) -> Result<(u16, Value), Failure> {
    match call_raw(address, authority, call, limits).await? {
        (status, Some(body)) => Ok((status, serde_json::from_slice(&body).unwrap_or(Value::Null))),
        (_, None) => Err(Failure::Answer("too_large")),
    }
}

/// Sends `call` as [`call`] does and gives the status and the body
/// bytes. The body is `None` when it is larger than `limits.body_bytes`:
/// the status is then still known, for example for a range command whose
/// answer is a large session snapshot (FR-HUB-005).
pub async fn call_raw(
    address: SocketAddr,
    authority: &str,
    call: Call<'_>,
    limits: Limits,
) -> Result<(u16, Option<Bytes>), Failure> {
    tokio::time::timeout(limits.total, call_once(address, authority, call, limits))
        .await
        .map_err(|_| Failure::Timeout)?
}

/// Reads `GET /api/v1/info` of the station at `address` and gives the
/// JSON answer. `authority` is the `Host` header.
pub async fn get_info(
    address: SocketAddr,
    authority: &str,
    limits: Limits,
) -> Result<Value, Failure> {
    match call(address, authority, Call::get("/api/v1/info"), limits).await? {
        (200, Value::Null) => Err(Failure::Answer("not_json")),
        (200, info) => Ok(info),
        _ => Err(Failure::Answer("status")),
    }
}

async fn call_once(
    address: SocketAddr,
    authority: &str,
    call: Call<'_>,
    limits: Limits,
) -> Result<(u16, Option<Bytes>), Failure> {
    let Answer {
        status,
        body,
        _connection,
    } = open(address, authority, call, limits.connect).await?;
    match Limited::new(body, limits.body_bytes).collect().await {
        Ok(body) => Ok((status, Some(body.to_bytes()))),
        Err(error) if error.is::<http_body_util::LengthLimitError>() => Ok((status, None)),
        Err(error) => Err(Failure::Unreachable(error.to_string())),
    }
}

/// The start of an answer. The connection ends with this value.
pub struct Answer {
    pub status: u16,
    pub body: hyper::body::Incoming,
    _connection: AbortOnDrop,
}

/// Sends `call` and gives the answer before its body arrives, for a file
/// that does not go into the memory. The caller limits the total time and
/// the size.
pub async fn open(
    address: SocketAddr,
    authority: &str,
    call: Call<'_>,
    connect: Duration,
) -> Result<Answer, Failure> {
    let unreachable = |error: &dyn std::fmt::Display| Failure::Unreachable(error.to_string());
    let stream = tokio::time::timeout(connect, crate::connections::connect_lane(address))
        .await
        .map_err(|_| Failure::Timeout)?
        .map_err(|error| unreachable(&error))?;
    let (mut sender, connection) =
        hyper::client::conn::http1::handshake(hyper_util::rt::TokioIo::new(stream))
            .await
            .map_err(|error| unreachable(&error))?;
    let connection = AbortOnDrop(tokio::spawn(async move {
        if let Err(error) = connection.await {
            tracing::debug!(%error, "hub client connection ended with an error");
        }
    }));
    let mut request = hyper::Request::builder()
        .method(call.method)
        .uri(call.path)
        .header(hyper::header::HOST, authority)
        .header(hyper::header::ACCEPT, "application/json");
    if let Some(token) = call.bearer {
        request = request.header(hyper::header::AUTHORIZATION, format!("Bearer {token}"));
    }
    let body = match call.body {
        Some(body) => {
            request = request.header(hyper::header::CONTENT_TYPE, "application/json");
            Bytes::from(body.to_string())
        }
        None => Bytes::new(),
    };
    let request = request
        .body(Full::new(body))
        .map_err(|error| Failure::Invalid(error.to_string()))?;
    let response = sender
        .send_request(request)
        .await
        .map_err(|error| unreachable(&error))?;
    let status = response.status();
    if status.is_redirection() {
        return Err(Failure::Answer("redirect"));
    }
    Ok(Answer {
        status: status.as_u16(),
        body: response.into_body(),
        _connection: connection,
    })
}

/// The station values of a `GET /api/v1/info` answer (docs/17 §4.1).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StationInfo {
    pub station_id: String,
    pub name: String,
    pub lane: u16,
    /// The epoch of the station run. An older station gives none.
    pub epoch: Option<String>,
    /// The clock of the station. An older station gives none.
    pub time_unix_ms: Option<i64>,
}

/// Reads the station values. A hub or an answer without the station id
/// or the lane number is refused with the reason.
pub fn station_info(info: &Value) -> Result<StationInfo, Failure> {
    if info["mode"] != "station" {
        return Err(Failure::Answer("not_a_station"));
    }
    let station_id = info["station_id"]
        .as_str()
        .map(str::trim)
        .filter(|id| !id.is_empty())
        .ok_or(Failure::Answer("no_station_id"))?;
    let lane = info["lane_number"]
        .as_u64()
        .and_then(|lane| u16::try_from(lane).ok())
        .ok_or(Failure::Answer("no_lane_number"))?;
    let name = info["station_name"]
        .as_str()
        .map(str::trim)
        .filter(|name| !name.is_empty())
        .unwrap_or(station_id);
    Ok(StationInfo {
        station_id: station_id.to_owned(),
        name: name.to_owned(),
        lane,
        epoch: info["epoch"].as_str().map(str::to_owned),
        time_unix_ms: info["time_unix_ms"].as_i64(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    /// A lane with a host name does not hold the check of the other lanes.
    #[tokio::test]
    async fn fr_hub_002_a_name_server_without_an_answer_does_not_hold_the_hub() {
        let silent = std::future::pending::<std::io::Result<std::vec::IntoIter<SocketAddr>>>();
        let found = resolved("lane-3.local", Duration::from_millis(5), silent);
        let found = tokio::time::timeout(Duration::from_secs(20), found).await;
        let reason = "the name lane-3.local has no address: no answer in time";
        assert_eq!(found, Ok(Err(Failure::Unreachable(reason.to_owned()))));
    }

    #[test]
    fn fr_hub_002_station_url_is_parsed_strictly() {
        let ok = |text: &str| parse_url(text).map(|url| url.text());
        assert_eq!(
            ok("http://192.168.1.21:8080/"),
            Ok("http://192.168.1.21:8080/".to_owned())
        );
        assert_eq!(
            ok(" HTTP://10.0.0.2:8081 "),
            Ok("http://10.0.0.2:8081/".to_owned())
        );
        assert_eq!(ok("http://10.0.0.2"), Ok("http://10.0.0.2:80/".to_owned()));
        assert_eq!(
            ok("http://Lane-3.local:8080/"),
            Ok("http://lane-3.local:8080/".to_owned())
        );
        assert_eq!(
            ok("http://[fe80::1]:8080/"),
            Ok("http://[fe80::1]:8080/".to_owned())
        );
        for text in [
            "",
            "https://192.168.1.21:8080/",
            "ftp://192.168.1.21/",
            "192.168.1.21:8080",
            "http://",
            "http:///",
            "http://192.168.1.21:8080/api/v1/info",
            "http://192.168.1.21:8080/?x=1",
            "http://192.168.1.21:8080/#x",
            "http://user@192.168.1.21:8080/",
            "http://192.168.1.21:0/",
            "http://192.168.1.21:70000/",
            "http://192.168.1.21:port/",
            "http://192.168.1.300:8080/",
            "http://bad_host:8080/",
            "http://[fe80::1/",
            "http://[fe80::1]8080/",
            "http://-lane.local/",
        ] {
            assert!(
                matches!(parse_url(text), Err(Failure::Invalid(_))),
                "{text}: {:?}",
                parse_url(text)
            );
        }
    }

    #[tokio::test]
    async fn nfr_sec_002_each_address_must_pass_the_check() {
        let public = parse_url("http://203.0.113.5:8080/").expect("url");
        assert_eq!(
            addresses(&public, crate::hub_discovery::is_local_address).await,
            Err(Failure::NotLocal("203.0.113.5".parse().expect("ip")))
        );
        let local = parse_url("http://192.168.1.21:8080/").expect("url");
        assert_eq!(
            addresses(&local, crate::hub_discovery::is_local_address).await,
            Ok(vec!["192.168.1.21:8080".parse().expect("address")])
        );
        // `localhost` resolves to loopback addresses only.
        let name = parse_url("http://localhost:8080/").expect("url");
        let found = addresses(&name, crate::hub_discovery::is_local_address)
            .await
            .expect("loopback");
        assert!(
            found.iter().all(|address| address.ip().is_loopback()),
            "{found:?}"
        );
        // A check that refuses each address refuses the name.
        assert!(matches!(
            addresses(&name, |_| false).await,
            Err(Failure::NotLocal(_))
        ));
    }

    #[test]
    fn fr_hub_002_info_answer_gives_the_station_values() {
        let info = json!({"mode": "station", "station_id": "s-1",
            "station_name": "Lane A", "lane_number": 3});
        assert_eq!(
            station_info(&info),
            Ok(StationInfo {
                station_id: "s-1".to_owned(),
                name: "Lane A".to_owned(),
                lane: 3,
                epoch: None,
                time_unix_ms: None,
            })
        );
        for (info, reason) in [
            (
                json!({"mode": "hub", "station_id": "h", "lane_number": 1}),
                "not_a_station",
            ),
            (
                json!({"station_id": "s", "lane_number": 1}),
                "not_a_station",
            ),
            (
                json!({"mode": "station", "station_id": null, "lane_number": 1}),
                "no_station_id",
            ),
            (
                json!({"mode": "station", "station_id": "s"}),
                "no_lane_number",
            ),
            (
                json!({"mode": "station", "station_id": "s", "lane_number": 70000}),
                "no_lane_number",
            ),
        ] {
            assert_eq!(station_info(&info), Err(Failure::Answer(reason)), "{info}");
        }
    }
}
