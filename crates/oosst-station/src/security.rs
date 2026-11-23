//! `Origin` and `Host` checks (FR-NET-009, docs/14 §9).
//!
//! CORS does not protect WebSockets, and a DNS-rebinding page can reach a
//! localhost server under its own host name. Every request must name the
//! station in `Host` (loopback name or address with the bound port, or a
//! configured development host); WebSocket upgrades and state-changing
//! requests (any method except GET, HEAD, OPTIONS) that carry an `Origin`
//! must come from the station's own origin or a configured development
//! origin (the Vite dev server, which proxies `/api` without rewriting
//! `Host`). Non-browser clients send no `Origin` and are allowed; browsers
//! always send it on these requests. Rejections answer 403 and are counted
//! (A10).

use crate::diagnostics::StationStats;
use arc_swap::ArcSwap;
use axum::{
    extract::{Request, State},
    http::{header, HeaderMap, Method, StatusCode},
    middleware::Next,
    response::{IntoResponse, Response},
    Json,
};
use serde_json::json;
use std::{collections::BTreeSet, sync::Arc};

/// Environment variable with extra allowed origins, comma separated.
pub const ALLOWED_ORIGINS_ENV: &str = "OOSST_ALLOWED_ORIGINS";
/// The Vite dev server (`npm --prefix web run dev`, docs/15).
pub const DEV_ORIGINS: [&str; 2] = ["http://127.0.0.1:5173", "http://localhost:5173"];
const LOOPBACK_HOSTS: [&str; 3] = ["127.0.0.1", "localhost", "[::1]"];

/// Why a request was refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Rejection {
    Host,
    Origin,
}

/// The allow-lists for one bound port.
#[derive(Clone, Debug)]
pub struct Policy {
    hosts: BTreeSet<String>,
    origins: BTreeSet<String>,
    /// The LAN host names only, in rank order (FR-NET-001, FR-NET-003).
    /// The QR codes use them.
    lan: Vec<crate::network::LanAddress>,
    /// The bound port (FR-NET-004, `GET /api/v1/network`).
    port: u16,
}

/// The policy of the guard. A writer replaces it in one atomic step.
pub type SharedPolicy = Arc<ArcSwap<Policy>>;

pub fn shared(policy: Policy) -> SharedPolicy {
    Arc::new(ArcSwap::from_pointee(policy))
}

/// `scheme://authority` of an origin, lower-cased, or `None` if malformed.
fn normalize_origin(origin: &str) -> Option<(String, String)> {
    let origin = origin.trim().trim_end_matches('/').to_ascii_lowercase();
    let (scheme, authority) = origin.split_once("://")?;
    if !matches!(scheme, "http" | "https")
        || authority.is_empty()
        || authority.contains(['/', '@', '?', '#'])
    {
        return None;
    }
    Some((origin.clone(), authority.to_owned()))
}

impl Policy {
    /// Loopback station on `port`, plus `extra` origins (and their hosts).
    pub fn new(port: u16, extra: &[String]) -> Self {
        let mut hosts = BTreeSet::new();
        let mut origins = BTreeSet::new();
        for host in LOOPBACK_HOSTS {
            hosts.insert(format!("{host}:{port}"));
            for scheme in ["http", "https"] {
                origins.insert(format!("{scheme}://{host}:{port}"));
            }
        }
        for origin in extra {
            match normalize_origin(origin) {
                Some((origin, authority)) => {
                    hosts.insert(authority);
                    origins.insert(origin);
                }
                None => tracing::warn!(origin, "ignoring malformed allowed origin"),
            }
        }
        Self {
            hosts,
            origins,
            lan: Vec::new(),
            port,
        }
    }

    /// The bound port.
    pub fn port(&self) -> u16 {
        self.port
    }

    /// The station policy: the dev-server origins plus `OOSST_ALLOWED_ORIGINS`.
    pub fn from_env(port: u16) -> Self {
        let mut extra: Vec<String> = DEV_ORIGINS
            .iter()
            .map(|origin| (*origin).to_owned())
            .collect();
        if let Ok(value) = std::env::var(ALLOWED_ORIGINS_ENV) {
            extra.extend(
                value
                    .split(',')
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(str::to_owned),
            );
        }
        Self::new(port, &extra)
    }

    /// This policy plus the LAN host names (`host:port`, lower case) and
    /// their `http://` origins (FR-NET-001, docs/14 §9).
    pub fn with_lan_hosts(&self, hosts: &[crate::network::LanAddress]) -> Self {
        let mut policy = self.clone();
        for address in hosts {
            policy.hosts.insert(address.host.clone());
            policy.origins.insert(format!("http://{}", address.host));
        }
        policy.lan = hosts.to_vec();
        policy
    }

    /// The LAN host names (`host:port`) in rank order, empty while LAN
    /// access is off.
    pub fn lan_hosts(&self) -> &[crate::network::LanAddress] {
        &self.lan
    }

    pub fn host_allowed(&self, host: Option<&str>) -> bool {
        host.is_some_and(|host| self.hosts.contains(&host.trim().to_ascii_lowercase()))
    }

    /// A missing `Origin` (non-browser client) is allowed; `null` is not.
    pub fn origin_allowed(&self, origin: Option<&str>) -> bool {
        origin.is_none_or(|origin| {
            normalize_origin(origin).is_some_and(|(origin, _)| self.origins.contains(&origin))
        })
    }

    /// Checks one request's headers.
    pub fn check(&self, method: &Method, headers: &HeaderMap) -> Result<(), Rejection> {
        let text = |name| {
            headers
                .get(name)
                .map(|value| value.to_str().unwrap_or("\u{fffd}"))
        };
        if !self.host_allowed(text(header::HOST)) {
            return Err(Rejection::Host);
        }
        let upgrade =
            text(header::UPGRADE).is_some_and(|value| value.eq_ignore_ascii_case("websocket"));
        let state_changing = !matches!(*method, Method::GET | Method::HEAD | Method::OPTIONS);
        if (upgrade || state_changing) && !self.origin_allowed(text(header::ORIGIN)) {
            return Err(Rejection::Origin);
        }
        Ok(())
    }
}

/// Middleware state.
#[derive(Clone)]
pub struct Guard {
    pub policy: SharedPolicy,
    pub stats: Arc<StationStats>,
}

/// The Content-Security-Policy of every answer (NFR-SEC-003): only the
/// station's own scripts, styles, images and connections. `wasm-unsafe-eval`
/// lets the browser compile the core WASM module; inline styles are needed
/// by the chart library and by computed positions.
pub const CONTENT_SECURITY_POLICY: &str = "default-src 'self'; script-src 'self' 'wasm-unsafe-eval'; \
    style-src 'self' 'unsafe-inline'; img-src 'self' data: blob:; connect-src 'self'; \
    font-src 'self'; object-src 'none'; base-uri 'none'; frame-ancestors 'none'; form-action 'self'";

/// Adds the security headers to an accepted answer (NFR-SEC-003).
pub fn protect(headers: &mut HeaderMap) {
    headers.insert(
        header::CONTENT_SECURITY_POLICY,
        axum::http::HeaderValue::from_static(CONTENT_SECURITY_POLICY),
    );
    headers.insert(
        header::X_CONTENT_TYPE_OPTIONS,
        axum::http::HeaderValue::from_static("nosniff"),
    );
    headers.insert(
        header::REFERRER_POLICY,
        axum::http::HeaderValue::from_static("no-referrer"),
    );
}

/// Axum middleware applying [`Policy::check`] to every request. An
/// accepted request has the policy in its extensions.
pub async fn guard(State(guard): State<Guard>, mut request: Request, next: Next) -> Response {
    let policy = guard.policy.load_full();
    match policy.check(request.method(), request.headers()) {
        Ok(()) => {
            request.extensions_mut().insert(policy);
            let mut response = next.run(request).await;
            protect(response.headers_mut());
            response
        }
        Err(rejection) => {
            guard.stats.security_rejected(rejection);
            let (code, message) = match rejection {
                Rejection::Host => ("forbidden_host", "Host header does not name this station"),
                Rejection::Origin => ("forbidden_origin", "Origin is not this station"),
            };
            tracing::warn!(
                code,
                method = %request.method(),
                path = request.uri().path(),
                host = ?request.headers().get(header::HOST),
                origin = ?request.headers().get(header::ORIGIN),
                "request refused"
            );
            (
                StatusCode::FORBIDDEN,
                Json(json!({"error": {"code": code, "message": message, "details": null}})),
            )
                .into_response()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::http::HeaderValue;

    #[test]
    fn nfr_sec_003_answers_have_a_strict_content_security_policy() {
        let mut map = HeaderMap::new();
        protect(&mut map);
        let csp = map[header::CONTENT_SECURITY_POLICY].to_str().expect("text");
        assert!(csp.starts_with("default-src 'self';"));
        assert!(csp.contains("object-src 'none'"));
        assert!(csp.contains("frame-ancestors 'none'"));
        assert!(!csp.contains("'unsafe-eval'"));
        assert!(!csp.contains("script-src 'self' 'unsafe-inline'"));
        assert_eq!(map[header::X_CONTENT_TYPE_OPTIONS], "nosniff");
    }

    fn headers(pairs: &[(header::HeaderName, &str)]) -> HeaderMap {
        let mut map = HeaderMap::new();
        for (name, value) in pairs {
            map.insert(name.clone(), HeaderValue::from_str(value).expect("header"));
        }
        map
    }

    fn policy() -> Policy {
        Policy::new(8080, &DEV_ORIGINS.map(str::to_owned))
    }

    #[test]
    fn fr_net_009_loopback_host_with_bound_port_is_allowed() {
        let policy = policy();
        for host in [
            "127.0.0.1:8080",
            "localhost:8080",
            "LOCALHOST:8080",
            "[::1]:8080",
            "127.0.0.1:5173",
        ] {
            assert!(policy.host_allowed(Some(host)), "{host}");
        }
        for host in [
            "evil.example:8080",
            "127.0.0.1:8081",
            "127.0.0.1",
            "localhost",
            "10.0.0.2:8080",
            "",
        ] {
            assert!(!policy.host_allowed(Some(host)), "{host}");
        }
        assert!(!policy.host_allowed(None));
    }

    #[test]
    fn fr_net_009_dns_rebinding_host_is_rejected_for_every_method() {
        let policy = policy();
        let rebinding = headers(&[(header::HOST, "attacker.example:8080")]);
        assert_eq!(policy.check(&Method::GET, &rebinding), Err(Rejection::Host));
        assert_eq!(
            policy.check(&Method::POST, &rebinding),
            Err(Rejection::Host)
        );
    }

    #[test]
    fn fr_net_009_origin_checked_on_upgrades_and_state_changes() {
        let policy = policy();
        let ok_host = (header::HOST, "127.0.0.1:8080");
        let evil = (header::ORIGIN, "http://evil.example");
        for method in [Method::POST, Method::PUT, Method::PATCH, Method::DELETE] {
            assert_eq!(
                policy.check(&method, &headers(&[ok_host.clone(), evil.clone()])),
                Err(Rejection::Origin),
                "{method}"
            );
            let own = headers(&[ok_host.clone(), (header::ORIGIN, "http://127.0.0.1:8080")]);
            assert_eq!(policy.check(&method, &own), Ok(()));
        }
        let upgrade = |origin: &str| {
            headers(&[
                ok_host.clone(),
                (header::UPGRADE, "websocket"),
                (header::ORIGIN, origin),
            ])
        };
        assert_eq!(
            policy.check(&Method::GET, &upgrade("http://evil.example")),
            Err(Rejection::Origin)
        );
        assert_eq!(
            policy.check(&Method::GET, &upgrade("null")),
            Err(Rejection::Origin)
        );
        assert_eq!(
            policy.check(&Method::GET, &upgrade("http://localhost:8080")),
            Ok(())
        );
        assert_eq!(
            policy.check(&Method::GET, &upgrade("http://localhost:5173")),
            Ok(())
        );
        assert_eq!(
            policy.check(&Method::GET, &upgrade("http://127.0.0.1:8081")),
            Err(Rejection::Origin)
        );
        // Plain reads and non-browser clients (no Origin) pass.
        assert_eq!(
            policy.check(&Method::GET, &headers(&[ok_host.clone(), evil])),
            Ok(())
        );
        assert_eq!(policy.check(&Method::POST, &headers(&[ok_host])), Ok(()));
    }

    #[test]
    fn fr_net_009_configured_origins_extend_the_allow_list() {
        let policy = Policy::new(
            8080,
            &["https://Coach.Local:8443/".to_owned(), "ftp://x".to_owned()],
        );
        assert!(policy.origin_allowed(Some("https://coach.local:8443")));
        assert!(policy.host_allowed(Some("coach.local:8443")));
        assert!(!policy.origin_allowed(Some("ftp://x")));
        assert!(!policy.origin_allowed(Some("http://localhost:5173")));
    }
}
