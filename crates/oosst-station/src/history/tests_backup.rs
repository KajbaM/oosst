//! Backup and restore of the library (FR-DATA-006, FR-SET-009,
//! NFR-REL-006).

use super::{backups, paired, query, HistoryStore, HistoryWriter, SaveRequest};
use crate::Snapshot;
use rusqlite::{params, Connection};
use serde_json::json;
use std::{
    path::{Path, PathBuf},
    sync::Arc,
};

pub(super) fn library(name: &str) -> (PathBuf, Arc<HistoryStore>, HistoryWriter) {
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

pub(super) async fn save(writer: &HistoryWriter, id: &str, status: &str) {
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

pub(super) fn client(id: &str, token: u8) -> paired::NewClient {
    paired::NewClient {
        client_id: id.into(),
        client_name: id.into(),
        role: "coach",
        token_hash: [token; 32],
        utc: "2026-12-01T10:00:00Z".into(),
    }
}

pub(super) fn name(entry: &serde_json::Value) -> String {
    entry["name"].as_str().expect("backup name").to_owned()
}

/// FR-DATA-006 "Wrong clock" and "No automatic backups": the backup of the
/// day stays beside 7 backups with later times, and with 0 the station
/// writes no backup.
#[tokio::test]
async fn fr_data_006_the_daily_backup_stays_and_zero_writes_none() {
    let (path, store, writer) = library("daily");
    let folder = path.parent().expect("folder").join("backups");
    std::fs::create_dir_all(&folder).expect("backup folder");
    for day in 1..=7 {
        let file = folder.join(format!("oosst-209901{day:02}T000000Z-auto.db"));
        std::fs::write(file, b"x").expect("later backup");
    }
    let entry = store.daily_backup(7).expect("backup").expect("written");
    let day = &entry["utc"].as_str().expect("time")[..10];
    // Without this, the next check writes the backup again.
    assert!(backups::has_automatic_on(&path, day));
    assert_eq!(backups::list(&path).len(), 7);
    assert_eq!(store.daily_backup(0), Ok(None));
    assert!(backups::list(&path).is_empty());
    cleanup(&path, store, writer).await;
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

/// FR-HIST-001 "Damaged column": a wrong value in a column of one session
/// does not hide the other sessions.
#[tokio::test]
async fn fr_hist_001_a_damaged_column_does_not_hide_the_others() {
    let (path, store, writer) = library("damaged-column");
    for id in ["good", "bad"] {
        save(&writer, id, "ended").await;
    }
    for (damage, status) in [
        ("started_utc=x'FF'", "unreadable"),
        ("snapshot_json=x'00'", "unreadable"),
        ("snapshot_json=CAST(x'7BFF7D' AS TEXT)", "unreadable"),
        ("settings_json='{'", "ended"),
        ("title=CAST(x'41FF' AS TEXT)", "ended"),
    ] {
        let connection = Connection::open(&path).expect("connection");
        let before: (String, String, Option<String>, String) = connection
            .query_row(
                "SELECT started_utc,snapshot_json,settings_json,title FROM session WHERE id='bad'",
                [],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)),
            )
            .expect("row");
        connection
            .execute(&format!("UPDATE session SET {damage} WHERE id='bad'"), [])
            .expect("damage");
        let sessions = store.sessions().expect(damage);
        let status_of = |id: &str| {
            let list = sessions.as_array().expect("list");
            list.iter()
                .find(|session| session["id"] == id)
                .map(|session| session["status"].clone())
        };
        assert_eq!(status_of("good"), Some(json!("ended")), "{damage}");
        assert_eq!(status_of("bad"), Some(json!(status)), "{damage}");
        assert!(store.progress().is_ok(), "{damage}");
        let rows = store.list_sessions(&query::SessionFilter::default());
        let rows = rows.expect(damage);
        assert_eq!(rows["sessions"].as_array().map(Vec::len), Some(2));
        connection
            .execute(
                "UPDATE session SET started_utc=?1,snapshot_json=?2,settings_json=?3,title=?4
                WHERE id='bad'",
                params![before.0, before.1, before.2, before.3],
            )
            .expect("repair");
    }
    writer.close().await.expect("close");
    drop(store);
    std::fs::remove_dir_all(path.parent().expect("folder")).expect("cleanup");
}

/// FR-HIST-001 "Unreadable session", FR-DATA-005: one damaged session does
/// not hide the others and does not stop the start of the station, and an
/// import refuses its file.
#[tokio::test]
async fn fr_hist_001_fr_data_005_an_unreadable_session_does_not_hide_the_others() {
    let (path, store, writer) = library("unreadable");
    save(&writer, "good", "ended").await;
    for (id, status) in [
        ("bad", "ended"),
        ("bad-open", "running"),
        ("bad-text", "running"),
        ("bad-type", "paused"),
    ] {
        save(&writer, id, status).await;
    }
    Connection::open(&path)
        .expect("connection")
        .execute(
            "UPDATE session SET snapshot_json=CASE id WHEN 'bad' THEN '{\"status\":5}'
                WHEN 'bad-text' THEN CAST(x'41FF' AS TEXT) WHEN 'bad-type' THEN x'41FF'
                ELSE '{' END
            WHERE id LIKE 'bad%'",
            [],
        )
        .expect("damage");
    writer.close().await.expect("close");
    drop((store, writer));

    let (store, writer) = HistoryStore::open(path.clone()).expect("the station starts");
    let sessions = store.sessions().expect("sessions");
    let mut list: Vec<_> = sessions
        .as_array()
        .expect("list")
        .iter()
        .map(|session| (session["id"].as_str(), session["status"].as_str()))
        .collect();
    list.sort_unstable();
    assert_eq!(
        list,
        [
            (Some("bad"), Some("unreadable")),
            (Some("bad-open"), Some("unreadable")),
            (Some("bad-text"), Some("unreadable")),
            (Some("bad-type"), Some("unreadable")),
            (Some("good"), Some("ended")),
        ]
    );
    let bad = sessions
        .as_array()
        .expect("list")
        .iter()
        .find(|session| session["id"] == "bad")
        .expect("listed");
    assert_eq!(bad["title"], "bad");
    assert_eq!(bad["analysis"]["shots"], 0);
    let progress = store.progress().expect("progress");
    assert_eq!(progress.as_array().map(Vec::len), Some(1));
    let problem = store.session("bad").expect_err("unreadable");
    assert!(
        problem.starts_with("The data of session bad cannot be read"),
        "{problem}"
    );

    let file = path.with_file_name("bad.oosst");
    let bytes = super::archive::export(&path, "bad", false).expect("export");
    std::fs::write(&file, bytes).expect("file");
    let refused = super::archive::check_file(&file).expect_err("refused");
    assert!(refused.starts_with(super::archive::REFUSED), "{refused}");
    writer.delete("bad".into()).await.expect("delete");
    assert_eq!(store.session_count(), Ok(4));
    let kept: Vec<u8> = Connection::open(&path)
        .expect("connection")
        .query_row(
            "SELECT CAST(snapshot_json AS BLOB) FROM session
            WHERE id='bad-type' AND status='recovered'",
            [],
            |row| row.get(0),
        )
        .expect("recovered");
    assert_eq!(kept, [0x41, 0xFF], "the data stays as it is");
    // A delete from History without readable data ends at the next start.
    let connection = Connection::open(&path).expect("connection");
    super::removal::mark_deleted(&connection, "bad-open", std::time::Duration::ZERO)
        .expect("deleted");
    assert_eq!(super::removal::expired(&connection), Ok(Vec::new()));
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
    // The caller has the error; it is no problem of the storage
    // (NFR-REL-011).
    assert!(store.diagnostics()["problem"].is_null());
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
