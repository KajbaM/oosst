//! The owner claim of a `--headless` station (FR-NET-003, Q-PI-4,
//! docs/17 §2 and §4.8). The rig serves one station state on a loopback
//! listener and on remote listeners; a test opens the claim window the
//! way `--headless` does.

use super::{tokens::bearer, tokens::call, *};
use crate::pairing::Pairing;

const CLAIM: &str = "/api/v1/pairing/claim";
const CLIENTS: &str = "/api/v1/pairing/clients";
const WINDOW: Duration = Duration::from_secs(30 * 60);

fn claimer(id: &str) -> Value {
    json!({"client_id": id, "client_name": "Phone"})
}

/// The owner claim counters of the diagnostics (A10).
async fn counters(rig: &Rig) -> (u64, u64) {
    let (status, body, _) = request(rig.owner, "GET", "/api/v1/diagnostics", "").await;
    assert_eq!(status, 200, "{body}");
    let security = &body["security"];
    (
        security["owner_claims"].as_u64().expect("claims"),
        security["owner_claims_refused"].as_u64().expect("refused"),
    )
}

/// A `--headless` restart: a new pairing state reads the library.
fn restart(rig: &Rig) -> Pairing {
    let pairing = Pairing::new(Arc::clone(&rig.clock) as _, Arc::new(TestRandom::new(11)));
    pairing.clients().allow_owner();
    pairing
        .clients()
        .load(rig._store.paired_clients().expect("rows"));
    pairing.open_claim(WINDOW);
    pairing
}

#[tokio::test]
async fn fr_net_003_claim_within_the_window_gives_an_owner_token() {
    let rig = rig().await;
    rig.pairing.open_claim(WINDOW);
    let (status, open, head) = request(rig.remote, "GET", CLAIM, "").await;
    assert_eq!(status, 200, "{open}");
    assert!(head.contains("cache-control: no-store"), "{head}");
    assert_eq!(open, json!({"open": true, "closes_in_s": 1800}));

    let (status, claimed, head) = post(rig.remote, CLAIM, &claimer("phone-1")).await;
    assert_eq!(status, 201, "{claimed}");
    assert_eq!(
        (claimed["role"].as_str(), claimed["client_id"].as_str()),
        (Some("owner"), Some("phone-1"))
    );
    let token = claimed["client_token"].as_str().expect("token").to_owned();
    assert_eq!(token_bytes(&token).len(), 16, "128-bit token");
    assert!(head.contains("set-cookie: oosst_token="), "{head}");
    let role: String = library(&rig)
        .query_row(
            "SELECT role FROM paired_client WHERE client_id='phone-1'",
            [],
            |row| row.get(0),
        )
        .expect("row");
    assert_eq!(role, "owner");

    // The token gives the owner routes; the list shows the owner client.
    let (status, list) = call(rig.remote, "GET", CLIENTS, &bearer(&token), "").await;
    assert_eq!(status, 200, "{list}");
    assert_eq!(list["clients"][0]["role"], "owner", "{list}");
    assert_eq!(list["clients"][0]["client_name"], "Phone", "{list}");
    let (status, closed, _) = request(rig.remote, "GET", CLAIM, "").await;
    assert_eq!(status, 200);
    assert_eq!(closed, json!({"open": false, "closes_in_s": null}));
    assert_eq!(counters(&rig).await, (1, 0));
}

#[tokio::test]
async fn fr_net_003_second_claim_is_refused_with_claim_closed() {
    let rig = rig().await;
    rig.pairing.open_claim(WINDOW);
    let (status, body, _) = post(rig.remote, CLAIM, &claimer("phone-1")).await;
    assert_eq!(status, 201, "{body}");
    let (status, body, _) = post(rig.neighbour, CLAIM, &claimer("phone-2")).await;
    assert_eq!((status, error_code(&body)), (409, "claim_closed"), "{body}");
    // The same address again within 1 s: the attempt limit of the PIN.
    let (status, body, head) = post(rig.neighbour, CLAIM, &claimer("phone-2")).await;
    assert_eq!((status, error_code(&body)), (429, "rate_limited"), "{body}");
    assert!(head.contains("retry-after: 1"), "{head}");
    // A body that names a role is refused before the claim.
    rig.clock.advance(Duration::from_secs(1));
    let named = json!({"client_id": "p", "client_name": "P", "role": "owner"});
    let (status, body, _) = post(rig.neighbour, CLAIM, &named).await;
    assert_eq!((status, error_code(&body)), (400, "invalid_args"), "{body}");
    let rows: i64 = library(&rig)
        .query_row("SELECT count(*) FROM paired_client", [], |row| row.get(0))
        .expect("count");
    assert_eq!(rows, 1);
    assert_eq!(counters(&rig).await, (1, 3));
}

#[tokio::test]
async fn fr_net_003_no_claim_without_headless() {
    let rig = rig().await;
    let (status, body, _) = request(rig.remote, "GET", CLAIM, "").await;
    assert_eq!(status, 200, "{body}");
    assert_eq!(body, json!({"open": false, "closes_in_s": null}));
    let (status, body, _) = post(rig.remote, CLAIM, &claimer("phone-1")).await;
    assert_eq!((status, error_code(&body)), (409, "claim_closed"), "{body}");
    assert!(!rig.pairing.clients().owner_allowed());
    assert_eq!(counters(&rig).await, (0, 1));
}

#[tokio::test]
async fn fr_net_003_no_claim_after_the_window() {
    let rig = rig().await;
    rig.pairing.open_claim(WINDOW);
    rig.clock.advance(WINDOW - Duration::from_secs(1));
    let (_, body, _) = request(rig.remote, "GET", CLAIM, "").await;
    assert_eq!(body, json!({"open": true, "closes_in_s": 1}));
    rig.clock.advance(Duration::from_secs(1));
    let (_, body, _) = request(rig.remote, "GET", CLAIM, "").await;
    assert_eq!(body, json!({"open": false, "closes_in_s": null}));
    let (status, body, _) = post(rig.remote, CLAIM, &claimer("phone-1")).await;
    assert_eq!((status, error_code(&body)), (409, "claim_closed"), "{body}");
    // `network.owner_claim_minutes` 0 opens no window.
    let off = Pairing::new(Arc::clone(&rig.clock) as _, Arc::new(TestRandom::new(3)));
    off.open_claim(Duration::ZERO);
    assert_eq!(off.claim_open(), None);
}

#[tokio::test]
async fn fr_net_003_revoke_and_reset_owner_reopen_the_claim() {
    let rig = rig().await;
    rig.pairing.open_claim(WINDOW);
    let (status, claimed, _) = post(rig.remote, CLAIM, &claimer("phone-1")).await;
    assert_eq!(status, 201, "{claimed}");
    let token = claimed["client_token"].as_str().expect("token").to_owned();
    // A restart keeps the window closed while the owner client exists.
    assert_eq!(restart(&rig).claim_open(), None);

    // The owner revokes its own token: the claim opens again in the window.
    let path = format!("{CLIENTS}/phone-1");
    let (status, body) = call(rig.remote, "DELETE", &path, &bearer(&token), "").await;
    assert_eq!(status, 200, "{body}");
    assert!(rig.pairing.claim_open().is_some());
    rig.clock.advance(Duration::from_secs(1));
    let (status, body, _) = post(rig.remote, CLAIM, &claimer("phone-2")).await;
    assert_eq!(status, 201, "{body}");
    assert_eq!(restart(&rig).claim_open(), None);

    // `oosst-station reset-owner` deletes the owner rows; the next
    // `--headless` start opens the window again.
    assert_eq!(
        crate::history::HistoryStore::delete_owner_clients(&rig.path),
        Ok(1)
    );
    assert_eq!(restart(&rig).claim_open(), Some(WINDOW));
    assert_eq!(
        crate::history::HistoryStore::delete_owner_clients(&rig.path),
        Ok(0)
    );
}

/// FR-NET-012: a viewer can read the client ids in the diagnostics. A
/// pairing with the id of the owner must not take the role `owner` away:
/// then anyone could claim the station in the claim window.
#[tokio::test]
async fn fr_net_012_a_pairing_does_not_replace_the_owner() {
    let rig = rig().await;
    rig.pairing.open_claim(WINDOW);
    let (status, claimed, _) = post(rig.remote, CLAIM, &claimer("phone-1")).await;
    assert_eq!(status, 201, "{claimed}");
    let token = claimed["client_token"].as_str().expect("token").to_owned();
    let (status, started, _) = post(rig.owner, START, &json!({"role": "viewer"})).await;
    assert_eq!(status, 200, "{started}");
    let pair = |id: &str| json!({"pin": started["pin"], "client_id": id, "client_name": "Tablet"});

    let (status, body, _) = post(rig.neighbour, COMPLETE, &pair("phone-1")).await;
    assert_eq!((status, error_code(&body)), (409, "is_owner"), "{body}");
    assert_eq!(rig.pairing.claim_open(), None, "the claim is open again");
    let (status, list) = call(rig.remote, "GET", CLIENTS, &bearer(&token), "").await;
    assert_eq!(status, 200, "{list}");

    // The refused attempt does not end the pairing.
    rig.clock.advance(Duration::from_secs(1));
    let (status, body, _) = post(rig.neighbour, COMPLETE, &pair("tablet-1")).await;
    assert_eq!(status, 200, "{body}");
    assert_eq!(body["role"], "viewer");
}
