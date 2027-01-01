//! The paired clients in memory (FR-NET-003, FR-NET-006, docs/17 §2,
//! ADR-012).
//!
//! The station checks a client token on each request. It does not read the
//! library for this. The list here is loaded from `paired_client` at start
//! and changed together with the library on pairing and revoke.
//!
//! - The list holds the SHA-256 of each token, never the token.
//! - A lookup compares the digest with each entry in constant time and
//!   does not stop at a match.
//! - A stored role other than `coach` or `viewer` is refused, so a token
//!   never gives `owner` (fail closed). Only a `--headless` station calls
//!   [`PairedClients::allow_owner`]; then a claimed owner token gives
//!   `owner` (FR-NET-003, Q-PI-4).
//! - `last_seen_utc` changes in memory on each use. The library gets the
//!   new value at most once per [`SEEN_WRITE_INTERVAL`] for each client.

use crate::{
    access::Role,
    pairing::{same_digest, sha256, Clock, Digest32},
};
use serde_json::{json, Value};
use std::{
    collections::VecDeque,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Mutex, MutexGuard, PoisonError,
    },
    time::Duration,
};

/// The shortest time between two `last_seen_utc` writes of one client.
pub const SEEN_WRITE_INTERVAL: Duration = Duration::from_secs(60);
/// The longest token that the station hashes. A client token has 22
/// characters.
const MAX_TOKEN: usize = 128;
/// The number of revoked tokens that the station remembers until its end.
const MAX_ENDED: usize = 64;

/// A paired client as the library stores it.
pub struct Stored {
    pub client_id: String,
    pub client_name: String,
    pub role: String,
    pub token_hash: Digest32,
    pub created_utc: String,
    pub last_seen_utc: String,
}

struct Known {
    client_id: String,
    client_name: String,
    role: Role,
    token_hash: Digest32,
    created_utc: String,
    last_seen_utc: String,
    /// The monotonic time of the last `last_seen_utc` write. `None`: the
    /// next use writes it.
    written: Option<Duration>,
}

/// The client of a valid token.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Paired {
    pub client_id: String,
    pub client_name: String,
    pub role: Role,
    /// The SHA-256 of the token. A new pairing of the same `client_id`
    /// replaces it, so a socket of the old token can find out.
    pub token_hash: Digest32,
    /// The new `last_seen_utc` when the library must get it now.
    pub write_seen: Option<String>,
}

/// The paired clients. Each method holds the lock for a short time and
/// never across an `await`.
pub struct PairedClients {
    clock: Arc<dyn Clock>,
    known: Mutex<Vec<Known>>,
    /// The hashes of the last revoked tokens, the oldest first. They give no
    /// access: the client of such a token gets the true reason (FR-NET-006).
    ended: Mutex<VecDeque<Digest32>>,
    /// True on a `--headless` station: a stored `owner` role is valid.
    owner: AtomicBool,
    /// Wakes [`Self::revoked`] after each change of `known`.
    changed: tokio::sync::Notify,
}

impl PairedClients {
    pub fn new(clock: Arc<dyn Clock>) -> Self {
        Self {
            clock,
            known: Mutex::new(Vec::new()),
            ended: Mutex::new(VecDeque::new()),
            owner: AtomicBool::new(false),
            changed: tokio::sync::Notify::new(),
        }
    }

    /// Accepts the stored role `owner` from now on (a `--headless`
    /// station, FR-NET-003). Call it before [`Self::load`].
    pub fn allow_owner(&self) {
        self.owner.store(true, Ordering::SeqCst);
    }

    /// True when a stored `owner` role is valid.
    pub fn owner_allowed(&self) -> bool {
        self.owner.load(Ordering::SeqCst)
    }

    /// True when a client with the role `owner` exists.
    pub fn has_owner(&self) -> bool {
        self.known().iter().any(|client| client.role == Role::Owner)
    }

    /// True when `client_id` is a client with the role `owner`.
    pub fn is_owner(&self, client_id: &str) -> bool {
        self.known()
            .iter()
            .any(|client| client.role == Role::Owner && client.client_id == client_id)
    }

    fn role(&self, name: &str) -> Option<Role> {
        match name {
            "coach" => Some(Role::Coach),
            "viewer" => Some(Role::Viewer),
            "owner" if self.owner_allowed() => Some(Role::Owner),
            _ => None,
        }
    }

    fn known(&self) -> MutexGuard<'_, Vec<Known>> {
        self.known.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn ended(&self) -> MutexGuard<'_, VecDeque<Digest32>> {
        self.ended.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The `details` of the 401 for `token`: `{"reason": "revoked"}` when the
    /// owner revoked it since the start of the station, else `null`
    /// (FR-NET-006, docs/17 §2).
    pub fn refusal(&self, token: Option<&str>) -> Value {
        let revoked = token
            .filter(|token| !token.is_empty() && token.len() <= MAX_TOKEN)
            .map(sha256)
            .is_some_and(|digest| self.ended().iter().any(|ended| same_digest(ended, &digest)));
        if revoked {
            json!({"reason": "revoked"})
        } else {
            Value::Null
        }
    }

    fn utc_now(&self) -> String {
        crate::history::utc_from_unix_ms(u128::try_from(self.clock.unix_ms()).unwrap_or(0))
    }

    /// Replaces the list with the rows of the library.
    pub fn load(&self, rows: Vec<Stored>) {
        let mut known = Vec::with_capacity(rows.len());
        for row in rows {
            let Some(role) = self.role(&row.role) else {
                tracing::warn!(client_id = %row.client_id, "paired client with an unknown role ignored");
                continue;
            };
            known.push(Known {
                client_id: row.client_id,
                client_name: row.client_name,
                role,
                token_hash: row.token_hash,
                created_utc: row.created_utc,
                last_seen_utc: row.last_seen_utc,
                written: None,
            });
        }
        tracing::info!(clients = known.len(), "paired clients loaded");
        *self.known() = known;
        self.changed.notify_waiters();
    }

    /// Adds a client that the library has stored. A known `client_id` is
    /// replaced, so its old token stops working. Returns true when it
    /// replaced a client.
    pub fn insert(&self, row: Stored) -> bool {
        let Some(role) = self.role(&row.role) else {
            return false;
        };
        let mut known = self.known();
        let before = known.len();
        known.retain(|client| client.client_id != row.client_id);
        let replaced = known.len() != before;
        known.push(Known {
            client_id: row.client_id,
            client_name: row.client_name,
            role,
            token_hash: row.token_hash,
            created_utc: row.created_utc,
            last_seen_utc: row.last_seen_utc,
            written: Some(self.clock.monotonic()),
        });
        drop(known);
        self.changed.notify_waiters();
        replaced
    }

    /// True when `token_hash` is the valid token of `client_id`. False
    /// after a revoke, and after a new pairing of the same `client_id`.
    pub fn is_current(&self, client_id: &str, token_hash: &Digest32) -> bool {
        self.known().iter().any(|client| {
            client.client_id == client_id && same_digest(&client.token_hash, token_hash)
        })
    }

    /// Waits until the token of `client` is not valid (FR-NET-006). A
    /// response without an end stops then. Without a paired client (a
    /// loopback peer), it waits forever.
    pub async fn revoked(&self, client: Option<&Paired>) {
        let Some(client) = client else {
            return std::future::pending().await;
        };
        loop {
            // Register before the check, so no change is missed.
            let mut changed = std::pin::pin!(self.changed.notified());
            changed.as_mut().enable();
            if !self.is_current(&client.client_id, &client.token_hash) {
                return;
            }
            changed.await;
        }
    }

    /// Removes a client, so its token stops working at once. Returns its
    /// name and role.
    pub fn remove(&self, client_id: &str) -> Option<(String, Role)> {
        let mut known = self.known();
        let index = known
            .iter()
            .position(|client| client.client_id == client_id)?;
        // Before the token stops working, so a request cannot come between.
        {
            let mut ended = self.ended();
            if ended.len() == MAX_ENDED {
                ended.pop_front();
            }
            ended.push_back(known[index].token_hash);
        }
        let client = known.remove(index);
        drop(known);
        self.changed.notify_waiters();
        Some((client.client_name, client.role))
    }

    /// The clients for `GET /api/v1/pairing/clients`, ordered by
    /// `created_utc` and `client_id`. A row has no token and no hash.
    pub fn list(&self) -> Vec<Value> {
        let known = self.known();
        let mut rows: Vec<&Known> = known.iter().collect();
        rows.sort_by(|a, b| (&a.created_utc, &a.client_id).cmp(&(&b.created_utc, &b.client_id)));
        rows.into_iter()
            .map(|client| {
                json!({"client_id": client.client_id, "client_name": client.client_name,
                    "role": client.role, "created_utc": client.created_utc,
                    "last_seen_utc": client.last_seen_utc})
            })
            .collect()
    }

    /// Finds the client of `token` and records the use. `None` for an
    /// unknown token.
    pub fn authenticate(&self, token: &str) -> Option<Paired> {
        if token.is_empty() || token.len() > MAX_TOKEN {
            return None;
        }
        let digest = sha256(token);
        let now = self.clock.monotonic();
        let utc = self.utc_now();
        let mut known = self.known();
        // Compare with each entry; do not stop at the match.
        let mut found = None;
        for (index, client) in known.iter().enumerate() {
            if same_digest(&digest, &client.token_hash) {
                found = Some(index);
            }
        }
        let client = known.get_mut(found?)?;
        client.last_seen_utc.clone_from(&utc);
        let due = client
            .written
            .is_none_or(|at| now.saturating_sub(at) >= SEEN_WRITE_INTERVAL);
        if due {
            client.written = Some(now);
        }
        Some(Paired {
            client_id: client.client_id.clone(),
            client_name: client.client_name.clone(),
            role: client.role,
            token_hash: client.token_hash,
            write_seen: due.then_some(utc),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pairing::TestClock;

    fn stored(id: &str, role: &str, token: &str) -> Stored {
        Stored {
            client_id: id.to_owned(),
            client_name: format!("{id} name"),
            role: role.to_owned(),
            token_hash: sha256(token),
            created_utc: "2026-01-01T00:00:00.000Z".to_owned(),
            last_seen_utc: "2026-01-01T00:00:00.000Z".to_owned(),
        }
    }

    /// FR-NET-006: a revoke and a new pairing end the wait, another client
    /// does not.
    #[tokio::test]
    async fn fr_net_006_a_revoke_and_a_new_pairing_end_the_wait() {
        let clients = Arc::new(PairedClients::new(Arc::new(TestClock::new(0))));
        clients.load(vec![
            stored("a", "coach", "token-a"),
            stored("b", "viewer", "token-b"),
        ]);
        let wait = |token: &str| {
            let (clients, paired) = (Arc::clone(&clients), clients.authenticate(token));
            tokio::spawn(async move { clients.revoked(paired.as_ref()).await })
        };
        let (first, second) = (wait("token-a"), wait("token-b"));
        tokio::task::yield_now().await;
        clients.remove("a").expect("client a");
        first.await.expect("the revoke ends the wait");
        assert!(!second.is_finished(), "client b keeps its token");
        clients.insert(stored("b", "viewer", "token-b2"));
        second.await.expect("the new pairing ends the wait");
    }

    /// FR-NET-006 "Reason after a revoke": only a revoked token has the
    /// reason, and the list of them does not grow without a limit.
    #[test]
    fn fr_net_006_a_revoked_token_has_its_reason() {
        let clients = PairedClients::new(Arc::new(TestClock::new(0)));
        clients.load(vec![
            stored("a", "coach", "token-a"),
            stored("b", "viewer", "token-b"),
        ]);
        let revoked = json!({"reason": "revoked"});
        clients.remove("a").expect("client a");
        assert_eq!(clients.refusal(Some("token-a")), revoked);
        assert!(clients.authenticate("token-a").is_none());
        // A new pairing replaces the token; the owner revoked nothing.
        clients.insert(stored("b", "viewer", "token-b2"));
        for token in [None, Some(""), Some("other"), Some("token-b")] {
            assert_eq!(clients.refusal(token), Value::Null, "{token:?}");
        }
        for index in 0..MAX_ENDED {
            let id = format!("c{index}");
            clients.insert(stored(&id, "viewer", &id));
            clients.remove(&id).expect("client");
        }
        assert_eq!(clients.refusal(Some("token-a")), Value::Null);
        assert_eq!(clients.refusal(Some("c0")), revoked);
        assert_eq!(clients.ended().len(), MAX_ENDED);
    }

    #[test]
    fn fr_net_003_last_seen_writes_are_throttled() {
        let clock = Arc::new(TestClock::new(1_789_000_000_000));
        let clients = PairedClients::new(Arc::clone(&clock) as _);
        clients.load(vec![
            stored("a", "coach", "token-a"),
            stored("b", "viewer", "token-b"),
            stored("c", "owner", "token-c"),
        ]);
        // The first use after the load writes, the next uses wait 60 s.
        let first = clients.authenticate("token-a").expect("a");
        assert_eq!(first.role, Role::Coach);
        assert!(first.write_seen.is_some());
        clock.advance(Duration::from_secs(59));
        assert_eq!(clients.authenticate("token-a").expect("a").write_seen, None);
        clock.advance(Duration::from_secs(1));
        let due = clients.authenticate("token-a").expect("a");
        assert_eq!(
            due.write_seen.as_deref(),
            Some("2026-09-10T00:27:40.000Z"),
            "{due:?}"
        );
        assert_eq!(
            clients.authenticate("token-b").expect("b").role,
            Role::Viewer
        );
        // A stored owner role and an unknown token give nothing.
        assert_eq!(clients.authenticate("token-c"), None);
        assert_eq!(clients.authenticate("token-x"), None);
        assert_eq!(clients.authenticate(""), None);
        assert_eq!(clients.authenticate(&"t".repeat(200)), None);
        // A new pairing of a known id replaces its token.
        assert!(clients.insert(stored("a", "viewer", "token-a2")));
        assert_eq!(clients.authenticate("token-a"), None);
        let new = clients.authenticate("token-a2").expect("a2");
        assert_eq!((new.role, new.write_seen), (Role::Viewer, None));
    }

    #[test]
    fn fr_net_003_owner_token_only_on_a_headless_station() {
        let clock = Arc::new(TestClock::new(1_789_000_000_000));
        let rows = || {
            vec![
                stored("o", "owner", "token-o"),
                stored("c", "coach", "token-c"),
            ]
        };
        // Without `--headless` a stored owner gives nothing (fail closed).
        let desktop = PairedClients::new(Arc::clone(&clock) as _);
        desktop.load(rows());
        assert!(!desktop.has_owner());
        assert_eq!(desktop.authenticate("token-o"), None);
        assert!(!desktop.insert(stored("o2", "owner", "token-o2")));
        assert_eq!(desktop.authenticate("token-o2"), None);
        // A `--headless` station accepts the claimed owner.
        let headless = PairedClients::new(Arc::clone(&clock) as _);
        headless.allow_owner();
        headless.load(rows());
        assert!(headless.has_owner());
        assert_eq!(
            headless.authenticate("token-o").expect("owner").role,
            Role::Owner
        );
        let owners: Vec<Value> = headless
            .list()
            .into_iter()
            .filter(|row| row["role"] == "owner")
            .collect();
        assert_eq!(owners.len(), 1);
        assert_eq!(owners[0]["client_id"], "o");
        assert!(headless.remove("o").is_some());
        assert!(!headless.has_owner());
    }
}
