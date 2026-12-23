//! Backup and restore of the library (FR-DATA-006, FR-SET-009,
//! NFR-REL-006).

use super::{backups, paired, HistoryStore, HistoryWriter, SaveRequest};
use crate::Snapshot;
use rusqlite::Connection;
use std::{
    path::{Path, PathBuf},
    sync::Arc,
};

fn library(name: &str) -> (PathBuf, Arc<HistoryStore>, HistoryWriter) {
    let folder = std::env::temp_dir().join(format!("oosst-{name}-{}", uuid::Uuid::now_v7()));
    let path = folder.join("oosst.db");
    let (store, writer) = HistoryStore::open(path.clone()).expect("library");
    (path, store, writer)
}

async fn cleanup(path: &Path, store: Arc<HistoryStore>, writer: HistoryWriter) {
    writer.close().await.expect("close");
    drop((store, writer));
    let _ = std::fs::remove_dir_all(path.parent().expect("folder"));
}

async fn save(writer: &HistoryWriter, id: &str, status: &str) {
    let snapshot = Snapshot {
        session_id: Some(id.into()),
        status: status.into(),
        title: id.into(),
        target_id: "issf_10m_air_pistol".into(),
        input_mode: "simulator".into(),
        ..Default::default()
    };
    writer
        .commit(SaveRequest::new(snapshot))
        .await
        .expect("saved");
}

fn client(id: &str, token: u8) -> paired::NewClient {
    paired::NewClient {
        client_id: id.into(),
        client_name: id.into(),
        role: "coach",
        token_hash: [token; 32],
        utc: "2026-12-01T10:00:00Z".into(),
    }
}

fn name(entry: &serde_json::Value) -> String {
    entry["name"].as_str().expect("backup name").to_owned()
}

/// FR-DATA-006 "Restore of a backup of an open session": the restored
/// session is not open, so History can delete it. A session in its undo
/// window at the time of the backup does not come back.
#[tokio::test]
async fn fr_data_006_a_restored_open_session_is_recovered() {
    let (path, store, writer) = library("restore-open");
    save(&writer, "open", "running").await;
    save(&writer, "discarded", "discarded").await;
    let backup = store.backup("manual", 7).expect("backup");
    assert_eq!(store.session_count(), Ok(1));
    writer
        .restore_backup(path.clone(), name(&backup))
        .await
        .expect("restored");
    let status = |id: &str| {
        store.session(id).expect("read").map(|session| {
            session["snapshot"]["status"]
                .as_str()
                .unwrap_or_default()
                .to_owned()
        })
    };
    assert_eq!(status("open").as_deref(), Some("recovered"));
    assert_eq!(status("discarded"), None);
    writer
        .delete_from_history("open".into(), std::time::Duration::from_secs(10))
        .await
        .expect("a recovered session can be deleted");
    cleanup(&path, store, writer).await;
}

/// FR-DATA-006 "Paired clients after a restore", FR-NET-006: a restore does
/// not give a revoked client its access again, and a client that was paired
/// after the backup stays paired. The station keeps its id.
#[tokio::test]
async fn fr_data_006_fr_net_006_a_restore_keeps_the_paired_clients_of_now() {
    let (path, store, writer) = library("restore-paired");
    let id = writer
        .station_id(uuid::Uuid::now_v7().to_string())
        .await
        .expect("station id");
    writer
        .paired_client(client("revoked", 1))
        .await
        .expect("paired");
    writer
        .paired_client(client("stays", 2))
        .await
        .expect("paired");
    let backup = store.backup("manual", 7).expect("backup");
    assert!(writer
        .paired_delete("revoked".into())
        .await
        .expect("revoke"));
    writer
        .paired_client(client("new", 3))
        .await
        .expect("paired");
    writer
        .restore_backup(path.clone(), name(&backup))
        .await
        .expect("restored");
    let clients: Vec<_> = store
        .paired_clients()
        .expect("clients")
        .into_iter()
        .map(|client| (client.client_id, client.token_hash[0]))
        .collect();
    assert_eq!(clients, [("new".to_owned(), 3), ("stays".to_owned(), 2)]);
    assert_eq!(
        writer.station_id("other".into()).await.expect("station id"),
        id
    );
    cleanup(&path, store, writer).await;
}

/// FR-DATA-006 "Damaged backup": the restore refuses it and the library
/// does not change.
#[tokio::test]
async fn fr_data_006_a_damaged_backup_is_refused_and_changes_nothing() {
    let (path, store, writer) = library("restore-damaged");
    save(&writer, "kept", "ended").await;
    let backup = store.backup("manual", 7).expect("backup");
    let file = backups::folder(&path).join(name(&backup));
    let mut bytes = std::fs::read(&file).expect("bytes");
    let half = bytes.len() / 2 / 4096 * 4096;
    // The second half of the file has no content, as after a power loss.
    bytes[half..].fill(0);
    std::fs::write(&file, bytes).expect("damage");
    save(&writer, "after", "ended").await;
    let error = writer
        .restore_backup(path.clone(), name(&backup))
        .await
        .expect_err("damaged");
    assert!(error.starts_with(backups::DAMAGED), "{error}");
    assert_eq!(store.session_count(), Ok(2));
    assert_eq!(backups::list(&path).len(), 1, "no safety backup");
    cleanup(&path, store, writer).await;
}

/// FR-DATA-006 "Backup during a write", NFR-REL-002: the backup does not
/// wait for a write of the session, and the writer does not wait for it.
#[tokio::test]
async fn fr_data_006_nfr_rel_002_a_backup_does_not_use_the_writer() {
    let (path, store, writer) = library("backup-reader");
    save(&writer, "stored", "ended").await;
    let other = Connection::open(&path).expect("connection");
    other
        .execute_batch("BEGIN IMMEDIATE; UPDATE session SET title='not committed';")
        .expect("open write");
    let backup = store.backup("auto", 7).expect("backup");
    other.execute_batch("ROLLBACK;").expect("rollback");
    drop(other);
    let copy =
        Connection::open(backups::folder(&path).join(name(&backup))).expect("open the backup");
    let title: String = copy
        .query_row("SELECT title FROM session", [], |row| row.get(0))
        .expect("session");
    assert_eq!(title, "stored");
    drop(copy);
    let kinds = store.diagnostics();
    assert_eq!(kinds["errors"], 0);
    cleanup(&path, store, writer).await;
}
