//! Paired LAN clients (docs/16 §4.5; FR-NET-003, ADR-012). The writer
//! thread stores the rows. A row holds the SHA-256 of the client token,
//! never the token.

use rusqlite::{params, Connection};
use serde_json::Value;

/// A new paired client. `role` is `coach` or `viewer`; the table refuses
/// each other value.
pub struct NewClient {
    pub client_id: String,
    pub client_name: String,
    pub role: &'static str,
    pub token_hash: [u8; 32],
    /// The time of the pairing, ISO-8601 UTC.
    pub utc: String,
}

/// Stores the client. A new pairing of a known `client_id` replaces its
/// row, so the old token stops working.
pub fn insert(connection: &Connection, client: &NewClient) -> Result<Value, String> {
    connection
        .execute(
            "INSERT INTO paired_client(client_id,client_name,role,token_hash,created_utc,last_seen_utc)
            VALUES(?1,?2,?3,?4,?5,?5)
            ON CONFLICT(client_id) DO UPDATE SET client_name=excluded.client_name,
                role=excluded.role, token_hash=excluded.token_hash,
                created_utc=excluded.created_utc, last_seen_utc=excluded.last_seen_utc",
            params![
                client.client_id,
                client.client_name,
                client.role,
                client.token_hash.as_slice(),
                client.utc
            ],
        )
        .map(|_| Value::Null)
        .map_err(|error| error.to_string())
}
