//! Pairing of remote clients (FR-NET-003, docs/17 §2 and §4.8, ADR-012).
//!
//! The owner starts a pairing and chooses the role `coach` or `viewer`.
//! The station makes a 6-digit PIN and a one-time token. Both are valid
//! for `network.pairing_ttl_s`. A remote client sends one of them and gets
//! a 128-bit client token with the role of the pairing. The history
//! library stores only the SHA-256 hash of the client token
//! (`paired_client`, docs/16 §4.5).
//!
//! Limits (fail closed):
//! - One pairing is open at a time. A new start ends the open pairing.
//! - A pairing ends after one success, after the TTL, after the 5th
//!   wrong PIN or one-time token, and when the owner cancels it.
//! - The station accepts one attempt per second from one IP address. An
//!   attempt within 1 s of the last accepted attempt gets no PIN check.
//! - The attempt table holds at most [`MAX_TRACKED_IPS`] addresses. When
//!   it is full of addresses of the last second, each new address is
//!   refused.
//!
//! The PIN, the one-time token and the client token never go to a log.
//! The module keeps only the SHA-256 digests of the PIN and the one-time
//! token, and it compares digests in constant time.
//!
//! Owner claim (FR-NET-003, Q-PI-4): a `--headless` station has no local
//! browser, so [`Pairing::open_claim`] opens a window of
//! `network.owner_claim_minutes` after the start. In this window one LAN
//! client can claim a client token with the role `owner`, while no owner
//! client exists. A station without `--headless` never opens the window.
//!
//! Tests inject the clock and the random source. The station uses the
//! monotonic system clock and the OS random source. This is station code,
//! not core code, so A1 and A15 do not apply.

use crate::{access::Role, paired_clients::PairedClients};
use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine as _};
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeMap,
    net::IpAddr,
    sync::{Arc, Mutex, MutexGuard, PoisonError},
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

/// The 5th wrong credential ends the pairing (docs/17 §2).
pub const MAX_FAILURES: u8 = 5;
/// The shortest time between two attempts from one IP address.
pub const ATTEMPT_INTERVAL: Duration = Duration::from_secs(1);
/// The maximum number of IP addresses in the attempt table.
pub const MAX_TRACKED_IPS: usize = 256;
/// A one-time token and a client token have 128 random bits.
const TOKEN_BYTES: usize = 16;
/// The number of digits of a PIN.
const PIN_DIGITS: usize = 6;

/// True when `text` has the form of a PIN: exactly 6 digits.
pub fn is_pin(text: &str) -> bool {
    text.len() == PIN_DIGITS && text.bytes().all(|byte| byte.is_ascii_digit())
}

/// The time source of the pairing module.
pub trait Clock: Send + Sync {
    /// Monotonic time since an origin of the clock.
    fn monotonic(&self) -> Duration;
    /// Wall-clock time in milliseconds since the Unix epoch.
    fn unix_ms(&self) -> i64;
}

/// The system clock of the station.
pub struct SystemClock {
    origin: Instant,
}

impl Clock for SystemClock {
    fn monotonic(&self) -> Duration {
        self.origin.elapsed()
    }

    fn unix_ms(&self) -> i64 {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |elapsed| {
                i64::try_from(elapsed.as_millis()).unwrap_or(i64::MAX)
            })
    }
}

/// The random source of the pairing module.
pub trait Random: Send + Sync {
    fn fill(&self, bytes: &mut [u8]) -> Result<(), String>;
}

/// The random source of the operating system (CSPRNG).
pub struct OsRandom;

impl Random for OsRandom {
    fn fill(&self, bytes: &mut [u8]) -> Result<(), String> {
        getrandom::fill(bytes).map_err(|error| format!("OS random source failed: {error}"))
    }
}

pub type Digest32 = [u8; 32];

/// SHA-256 of a text.
pub fn sha256(text: &str) -> Digest32 {
    Sha256::digest(text.as_bytes()).into()
}

/// Compares two digests in constant time.
pub fn same_digest(a: &Digest32, b: &Digest32) -> bool {
    let difference = a
        .iter()
        .zip(b)
        .fold(0u8, |bits, (left, right)| bits | (left ^ right));
    std::hint::black_box(difference) == 0
}

/// The open pairing. It holds digests, not the secrets.
struct Open {
    role: Role,
    pin: Digest32,
    one_time_token: Digest32,
    expires: Duration,
    failures: u8,
}

/// The owner claim window of a `--headless` station.
struct ClaimWindow {
    /// The monotonic time at which the window closes.
    closes: Duration,
    /// True while one claim is stored. A second claim waits for it.
    busy: bool,
}

#[derive(Default)]
struct State {
    open: Option<Open>,
    /// The owner claim window; `None` without `--headless`.
    claim: Option<ClaimWindow>,
    /// The monotonic time of the last accepted attempt of each address.
    attempts: BTreeMap<IpAddr, Duration>,
}

/// A started pairing. The owner shows the PIN and the QR code.
pub struct Started {
    pub role: Role,
    pub pin: String,
    pub one_time_token: String,
    pub expires_unix_ms: i64,
}

/// The secret that a remote client sends.
pub enum Credential {
    Pin(String),
    OneTimeToken(String),
}

/// A completed pairing. Give `client_token` to the client once, and store
/// only `token_hash`.
pub struct Granted {
    pub role: Role,
    pub client_token: String,
    pub token_hash: Digest32,
    pub unix_ms: i64,
}

/// Why the station refused an attempt.
#[derive(Debug, PartialEq, Eq)]
pub enum Refusal {
    /// An attempt within 1 s of the last attempt of the address, or a
    /// full attempt table.
    RateLimited,
    /// No pairing is open, or it expired.
    NoPairing,
    /// A wrong credential for a pairing of `role`. With `remaining` 0,
    /// the pairing ended.
    Wrong { remaining: u8, role: Role },
    /// The random source failed.
    Random(String),
}

/// Why the station refused an owner claim.
#[derive(Debug, PartialEq, Eq)]
pub enum ClaimRefusal {
    /// No window, the window closed, an owner client exists, or another
    /// claim is stored now.
    Closed,
    /// The random source failed.
    Random(String),
}

/// The pairing state of the station. Each method holds the lock for a
/// short time and never across an `await`.
pub struct Pairing {
    clock: Arc<dyn Clock>,
    random: Arc<dyn Random>,
    state: Mutex<State>,
    /// The paired clients and their token hashes.
    clients: PairedClients,
}

impl Pairing {
    pub fn new(clock: Arc<dyn Clock>, random: Arc<dyn Random>) -> Self {
        Self {
            clients: PairedClients::new(Arc::clone(&clock)),
            clock,
            random,
            state: Mutex::new(State::default()),
        }
    }

    /// The paired clients (FR-NET-003, FR-NET-006).
    pub fn clients(&self) -> &PairedClients {
        &self.clients
    }

    /// The pairing of the station: system clock and OS random source.
    pub fn system() -> Arc<Self> {
        Arc::new(Self::new(
            Arc::new(SystemClock {
                origin: Instant::now(),
            }),
            Arc::new(OsRandom),
        ))
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Starts a pairing for `role` that is valid for `ttl`. It ends the
    /// open pairing. The role `owner` is refused.
    pub fn start(&self, role: Role, ttl: Duration) -> Result<Started, String> {
        if role == Role::Owner {
            return Err("pairing never grants the role owner".to_owned());
        }
        let pin = self.pin()?;
        let (one_time_token, one_time_hash) = self.token()?;
        let now = self.clock.monotonic();
        let ttl_ms = i64::try_from(ttl.as_millis()).unwrap_or(i64::MAX);
        let expires_unix_ms = self.clock.unix_ms().saturating_add(ttl_ms);
        let replaced = self
            .state()
            .open
            .replace(Open {
                role,
                pin: sha256(&pin),
                one_time_token: one_time_hash,
                expires: now.saturating_add(ttl),
                failures: 0,
            })
            .is_some();
        tracing::info!(
            role = role.name(),
            ttl_s = ttl.as_secs(),
            replaced,
            "pairing started"
        );
        Ok(Started {
            role,
            pin,
            one_time_token,
            expires_unix_ms,
        })
    }

    /// Ends the open pairing (FR-NET-014): its PIN and its one-time token
    /// stop working. Gives false when no pairing is open.
    pub fn cancel(&self) -> bool {
        let now = self.clock.monotonic();
        let ended = self.state().open.take();
        let ended = ended.is_some_and(|open| now < open.expires);
        if ended {
            tracing::info!("pairing cancelled by the owner");
        }
        ended
    }

    /// Records an attempt from `ip`. Call it before any other check of
    /// the request.
    pub fn attempt(&self, ip: IpAddr) -> Result<(), Refusal> {
        let now = self.clock.monotonic();
        let ip = ip.to_canonical();
        let recent = |last: &Duration| now.saturating_sub(*last) < ATTEMPT_INTERVAL;
        let mut state = self.state();
        match state.attempts.get(&ip) {
            Some(last) if recent(last) => return Err(Refusal::RateLimited),
            Some(_) => {}
            None if state.attempts.len() >= MAX_TRACKED_IPS => {
                // Only the addresses of the last second are necessary.
                state.attempts.retain(|_, last| recent(last));
                if state.attempts.len() >= MAX_TRACKED_IPS {
                    return Err(Refusal::RateLimited);
                }
            }
            None => {}
        }
        state.attempts.insert(ip, now);
        Ok(())
    }

    /// Checks `credential` against the open pairing. A success ends the
    /// pairing and gives a new client token.
    pub fn redeem(&self, credential: &Credential) -> Result<Granted, Refusal> {
        let (client_token, token_hash) = self.token().map_err(Refusal::Random)?;
        let now = self.clock.monotonic();
        let mut state = self.state();
        let Some(open) = state.open.as_mut() else {
            return Err(Refusal::NoPairing);
        };
        if now >= open.expires {
            state.open = None;
            tracing::info!("pairing expired");
            return Err(Refusal::NoPairing);
        }
        let (given, expected) = match credential {
            Credential::Pin(pin) => (sha256(pin), &open.pin),
            Credential::OneTimeToken(token) => (sha256(token), &open.one_time_token),
        };
        if !same_digest(&given, expected) {
            open.failures = open.failures.saturating_add(1);
            let remaining = MAX_FAILURES.saturating_sub(open.failures);
            let role = open.role;
            if remaining == 0 {
                state.open = None;
                tracing::warn!(
                    failures = MAX_FAILURES,
                    "pairing ended after wrong credentials"
                );
            }
            return Err(Refusal::Wrong { remaining, role });
        }
        let role = open.role;
        state.open = None;
        drop(state);
        Ok(Granted {
            role,
            client_token,
            token_hash,
            unix_ms: self.clock.unix_ms(),
        })
    }

    /// A uniform 6-digit PIN (rejection sampling).
    fn pin(&self) -> Result<String, String> {
        const RANGE: u32 = 1_000_000;
        const LIMIT: u32 = u32::MAX - u32::MAX % RANGE;
        for _ in 0..64 {
            let mut bytes = [0u8; 4];
            self.random.fill(&mut bytes)?;
            let value = u32::from_le_bytes(bytes);
            if value < LIMIT {
                return Ok(format!("{:06}", value % RANGE));
            }
        }
        Err("the random source gave no PIN".to_owned())
    }

    /// A new 128-bit token (base64url without padding) and its SHA-256.
    fn token(&self) -> Result<(String, Digest32), String> {
        let mut bytes = [0u8; TOKEN_BYTES];
        self.random.fill(&mut bytes)?;
        let token = URL_SAFE_NO_PAD.encode(bytes);
        let hash = sha256(&token);
        Ok((token, hash))
    }

    /// Opens the owner claim window of a `--headless` station for
    /// `window` from now (FR-NET-003, Q-PI-4). The paired clients accept
    /// the role `owner` from now on. A zero `window` opens no window.
    pub fn open_claim(&self, window: Duration) {
        self.clients.allow_owner();
        if window.is_zero() {
            tracing::info!("owner claim off: network.owner_claim_minutes is 0");
            return;
        }
        let closes = self.clock.monotonic().saturating_add(window);
        self.state().claim = Some(ClaimWindow {
            closes,
            busy: false,
        });
        if self.clients.has_owner() {
            tracing::info!("owner claim closed: an owner client exists");
        } else {
            tracing::info!(
                minutes = window.as_secs() / 60,
                "owner claim open: the first LAN client that claims becomes the owner"
            );
        }
    }

    /// The time until the owner claim closes, or `None` when no claim is
    /// possible now.
    pub fn claim_open(&self) -> Option<Duration> {
        let now = self.clock.monotonic();
        let state = self.state();
        let window = state.claim.as_ref()?;
        if window.busy || now >= window.closes || self.clients.has_owner() {
            return None;
        }
        Some(window.closes.saturating_sub(now))
    }

    /// Starts an owner claim. A success gives a new client token with the
    /// role `owner`. Store it, then call [`Self::claim_done`] (also after
    /// a failure). Until then each other claim is refused.
    pub fn claim(&self) -> Result<Granted, ClaimRefusal> {
        let (client_token, token_hash) = self.token().map_err(ClaimRefusal::Random)?;
        let now = self.clock.monotonic();
        // One lock for the check and the reservation: two claims at the
        // same time give one owner (lock order: state, then clients).
        let mut state = self.state();
        let window = state.claim.as_mut().ok_or(ClaimRefusal::Closed)?;
        if window.busy || now >= window.closes || self.clients.has_owner() {
            return Err(ClaimRefusal::Closed);
        }
        window.busy = true;
        drop(state);
        Ok(Granted {
            role: Role::Owner,
            client_token,
            token_hash,
            unix_ms: self.clock.unix_ms(),
        })
    }

    /// Ends the claim of [`Self::claim`]. After a stored claim the owner
    /// client exists, so the window stays closed.
    pub fn claim_done(&self) {
        if let Some(window) = self.state().claim.as_mut() {
            window.busy = false;
        }
    }

    /// The number of addresses in the attempt table.
    #[cfg(test)]
    pub fn tracked(&self) -> usize {
        self.state().attempts.len()
    }
}

/// A clock that moves only when a test moves it.
#[cfg(test)]
pub struct TestClock {
    elapsed_ms: std::sync::atomic::AtomicU64,
    unix_origin_ms: i64,
}

#[cfg(test)]
impl TestClock {
    pub fn new(unix_origin_ms: i64) -> Self {
        Self {
            elapsed_ms: std::sync::atomic::AtomicU64::new(0),
            unix_origin_ms,
        }
    }

    pub fn advance(&self, by: Duration) {
        let ms = u64::try_from(by.as_millis()).expect("short duration");
        self.elapsed_ms
            .fetch_add(ms, std::sync::atomic::Ordering::SeqCst);
    }
}

#[cfg(test)]
impl Clock for TestClock {
    fn monotonic(&self) -> Duration {
        Duration::from_millis(self.elapsed_ms.load(std::sync::atomic::Ordering::SeqCst))
    }

    fn unix_ms(&self) -> i64 {
        self.unix_origin_ms + i64::try_from(self.monotonic().as_millis()).expect("short test time")
    }
}

/// A deterministic random source (SplitMix64) for tests.
#[cfg(test)]
pub struct TestRandom(std::sync::atomic::AtomicU64);

#[cfg(test)]
impl TestRandom {
    pub fn new(seed: u64) -> Self {
        Self(std::sync::atomic::AtomicU64::new(seed))
    }
}

#[cfg(test)]
impl Random for TestRandom {
    fn fill(&self, bytes: &mut [u8]) -> Result<(), String> {
        for chunk in bytes.chunks_mut(8) {
            let mut z = self
                .0
                .fetch_add(0x9E37_79B9_7F4A_7C15, std::sync::atomic::Ordering::SeqCst)
                .wrapping_add(0x9E37_79B9_7F4A_7C15);
            z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
            z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
            z ^= z >> 31;
            chunk.copy_from_slice(&z.to_le_bytes()[..chunk.len()]);
        }
        Ok(())
    }
}
