//! Paired LAN clients (docs/16 §4.5; FR-NET-003, ADR-012). The writer
//! thread stores the rows. A row holds the SHA-256 of the client token,
//! never the token.

use crate::paired_clients::Stored;
use rusqlite::{params, Connection};
use serde_json::Value;

/// A new paired client. `role` is `coach` or `viewer`, or `owner` for the
/// owner claim of a `--headless` station; the table refuses each other
/// value.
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

/// Sets `last_seen_utc` of a client. An unknown client is no error: a
/// revoke can come first.
pub fn seen(connection: &Connection, client_id: &str, utc: &str) -> Result<Value, String> {
    connection
        .execute(
            "UPDATE paired_client SET last_seen_utc=?2 WHERE client_id=?1",
            params![client_id, utc],
        )
        .map(|_| Value::Null)
        .map_err(|error| error.to_string())
}

/// All paired clients, ordered by `client_id`.
pub fn all(connection: &Connection) -> Result<Vec<Stored>, String> {
    let mut statement = connection
        .prepare(
            "SELECT client_id,client_name,role,token_hash,created_utc,last_seen_utc
            FROM paired_client ORDER BY client_id",
        )
        .map_err(|error| error.to_string())?;
    let rows = statement
        .query_map([], |row| {
            let hash: Vec<u8> = row.get(3)?;
            Ok((
                Stored {
                    client_id: row.get(0)?,
                    client_name: row.get(1)?,
                    role: row.get(2)?,
                    token_hash: [0; 32],
                    created_utc: row.get(4)?,
                    last_seen_utc: row.get(5)?,
                },
                hash,
            ))
        })
        .map_err(|error| error.to_string())?;
    let mut clients = Vec::new();
    for row in rows {
        let (mut client, hash) = row.map_err(|error| error.to_string())?;
        // The table checks the length; a wrong length is refused here too.
        client.token_hash = hash
            .try_into()
            .map_err(|_| format!("paired client {}: bad token hash", client.client_id))?;
        clients.push(client);
    }
    Ok(clients)
}

/// Replaces all paired clients with `clients`, with their times. A restore
/// of a backup keeps the clients of the live library with it (FR-NET-006).
pub fn replace_all(connection: &mut Connection, clients: &[Stored]) -> Result<(), String> {
    let error = |error: rusqlite::Error| error.to_string();
    let transaction = connection.transaction().map_err(error)?;
    transaction
        .execute("DELETE FROM paired_client", [])
        .map_err(error)?;
    for client in clients {
        transaction
            .execute(
                "INSERT INTO paired_client(client_id,client_name,role,token_hash,created_utc,last_seen_utc)
                VALUES(?1,?2,?3,?4,?5,?6)",
                params![
                    client.client_id,
                    client.client_name,
                    client.role,
                    client.token_hash.as_slice(),
                    client.created_utc,
                    client.last_seen_utc
                ],
            )
            .map_err(error)?;
    }
    transaction.commit().map_err(error)
}

/// Deletes a client. Returns true when the row existed.
pub fn delete(connection: &Connection, client_id: &str) -> Result<Value, String> {
    connection
        .execute("DELETE FROM paired_client WHERE client_id=?1", [client_id])
        .map(|count| Value::Bool(count > 0))
        .map_err(|error| error.to_string())
}

/// Deletes each client with the role `owner` (`oosst-station
/// reset-owner`, FR-NET-003). Returns the number of deleted rows.
pub fn delete_owners(connection: &Connection) -> Result<usize, String> {
    connection
        .execute("DELETE FROM paired_client WHERE role='owner'", [])
        .map_err(|error| error.to_string())
}
