//! A damaged library (NFR-REL-010).

use super::repair::{move_library, restore_damaged, start_error};
use super::tests_backup::{client, library, name, save};
use super::{HistoryStore, HistoryWriter};
use rusqlite::Connection;
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// A closed library with the session `before` and the clients `stays` and
/// `revoked` in its only backup. After the backup, the owner revoked
/// `revoked`, and the station stored the session `after`.
async fn closed_library(folder: &str) -> (PathBuf, String) {
    let (path, store, writer) = library(folder);
    save(&writer, "before", "ended").await;
    for (id, token) in [("stays", 1), ("revoked", 2)] {
        writer.paired_client(client(id, token)).await.expect("pair");
    }
    let backup = store.backup("manual", 7).expect("backup");
    assert!(writer
        .paired_delete("revoked".into())
        .await
        .expect("revoke"));
    save(&writer, "after", "ended").await;
    close(store, writer).await;
    (path, name(&backup))
}

async fn close(store: Arc<HistoryStore>, writer: HistoryWriter) {
    writer.close().await.expect("close");
    drop((store, writer));
}

/// The ids of the sessions and of the paired clients of the library.
async fn content(path: &Path) -> (Vec<String>, Vec<String>) {
    let (store, writer) = HistoryStore::open(path.to_owned()).expect("the library opens");
    let sessions = store.sessions().expect("sessions");
    let sessions = sessions.as_array().expect("list").iter();
    let sessions = sessions
        .filter_map(|session| session["id"].as_str().map(str::to_owned))
        .collect();
    let clients = store.paired_clients().expect("clients").into_iter();
    let clients = clients.map(|client| client.client_id).collect();
    close(store, writer).await;
    (sessions, clients)
}

fn overwrite(path: &Path, from: usize, byte: u8) -> Vec<u8> {
    let mut bytes = std::fs::read(path).expect("library");
    let to = bytes.len().min(from + 4096);
    bytes[from..to].fill(byte);
    std::fs::write(path, &bytes).expect("damage");
    bytes
}

fn remove(path: &Path) {
    std::fs::remove_dir_all(path.parent().expect("folder")).expect("cleanup");
}

#[tokio::test]
async fn nfr_rel_010_an_unreadable_library_gets_the_newest_good_backup() {
    let (path, backup) = closed_library("repair-header").await;
    let damaged = overwrite(&path, 0, 0xA5);
    let reason = HistoryStore::open(path.clone()).err().expect("damaged");
    let message = start_error(&path, &reason).to_string();
    assert!(message.contains(&path.display().to_string()), "{message}");
    assert!(
        message.contains("oosst-station restore-library"),
        "{message}"
    );
    assert_eq!(std::fs::read(&path).expect("library"), damaged);

    // A newer backup that is damaged too is not used.
    let bad = path
        .with_file_name("backups")
        .join("oosst-20991231T000000Z-auto.db");
    std::fs::write(bad, b"no library").expect("bad backup");
    // The WAL file of the damaged library must not go into the backup.
    std::fs::write(path.with_file_name("oosst.db-wal"), b"old").expect("wal");
    let restored = restore_damaged(&path).expect("restored");
    assert_eq!(restored.backup, backup);
    assert_eq!(std::fs::read(&restored.kept).expect("kept"), damaged);
    let kept_wal = path.with_file_name("oosst.damaged-1.db-wal");
    assert_eq!(std::fs::read(kept_wal).expect("kept WAL"), b"old");
    // The paired devices are not readable. A revoked one must not return.
    assert!(!restored.paired);
    let (sessions, clients) = content(&path).await;
    assert_eq!(sessions, ["before"]);
    assert!(clients.is_empty(), "{clients:?}");
    remove(&path);
}

/// A power cut can leave a library file without content. SQLite takes it as
/// a new database, so the station must not start with it.
#[tokio::test]
async fn nfr_rel_010_an_empty_library_file_with_a_backup_is_damaged() {
    let (path, backup) = closed_library("repair-empty").await;
    for content in [&b""[..], &[0; 100]] {
        std::fs::write(&path, content).expect("library");
        let reason = HistoryStore::open(path.clone()).err().expect("damaged");
        let message = start_error(&path, &reason).to_string();
        assert!(
            message.contains("is damaged: the file is empty"),
            "{message}"
        );
        assert!(message.contains("restore-library"), "{message}");
        assert_eq!(std::fs::read(&path).expect("library"), content);
    }
    let restored = restore_damaged(&path).expect("restored");
    assert_eq!(restored.backup, backup);
    assert_eq!(content(&path).await.0, ["before"]);

    // Without a backup, an empty file without a WAL file is a new library.
    // SQLite deletes the WAL file of an empty file, so the station does not
    // open an empty file with a WAL file.
    let wal = |path: &Path| PathBuf::from(format!("{}-wal", path.display()));
    let backups = path.with_file_name("backups");
    let away = path.with_file_name("away");
    std::fs::write(&path, b"").expect("library");
    std::fs::write(wal(&path), b"the newest sessions").expect("WAL");
    std::fs::rename(&backups, &away).expect("no backup");
    let reason = HistoryStore::open(path.clone()).err().expect("damaged");
    let message = start_error(&path, &reason).to_string();
    assert!(message.contains("its WAL file has content"), "{message}");
    assert!(message.contains("There is no good backup"), "{message}");
    restore_damaged(&path).expect_err("no backup");
    std::fs::rename(&away, &backups).expect("backup");
    let reason = HistoryStore::open(path.clone()).err().expect("damaged");
    assert!(start_error(&path, &reason)
        .to_string()
        .contains("restore-library"));
    assert_eq!(
        std::fs::read(wal(&path)).expect("WAL"),
        b"the newest sessions"
    );
    let restored = restore_damaged(&path).expect("restored");
    assert!(!restored.paired);
    assert_eq!(
        std::fs::read(wal(&restored.kept)).expect("WAL"),
        b"the newest sessions"
    );
    assert_eq!(content(&path).await.0, ["before"]);

    std::fs::remove_dir_all(&backups).expect("backups");
    std::fs::write(&path, b"").expect("library");
    assert!(content(&path).await.0.is_empty());
    remove(&path);
}

#[tokio::test]
async fn nfr_rel_010_fr_net_006_a_damaged_page_keeps_the_paired_devices() {
    let (path, _) = closed_library("repair-page").await;
    let page: u32 = Connection::open(&path)
        .expect("library")
        .query_row(
            "SELECT rootpage FROM sqlite_master WHERE name='session'",
            [],
            |row| row.get(0),
        )
        .expect("page");
    overwrite(&path, (page as usize - 1) * 4096, 0xFF);
    let restored = restore_damaged(&path).expect("restored");
    assert!(restored.paired);
    let (sessions, clients) = content(&path).await;
    assert_eq!(sessions, ["before"]);
    assert_eq!(clients, ["stays"]);
    remove(&path);
}

#[tokio::test]
async fn nfr_rel_010_a_good_library_or_one_in_use_does_not_change() {
    let (path, _) = closed_library("repair-good").await;
    let refused = restore_damaged(&path).expect_err("a good library");
    assert!(refused.contains("is not damaged"), "{refused}");
    let (store, writer) = HistoryStore::open(path.clone()).expect("library");
    let refused = restore_damaged(&path).expect_err("in use");
    assert!(refused.contains("Stop OOSST first"), "{refused}");
    close(store, writer).await;
    assert!(!path.with_file_name("oosst.damaged-1.db").exists());
    let (sessions, _) = content(&path).await;
    assert_eq!(sessions.len(), 2);
    remove(&path);
}

#[tokio::test]
async fn nfr_rel_010_without_a_good_backup_nothing_changes() {
    let (path, backup) = closed_library("repair-none").await;
    std::fs::remove_file(path.with_file_name("backups").join(backup)).expect("no backup");
    let damaged = overwrite(&path, 0, 0xA5);
    let refused = restore_damaged(&path).expect_err("no backup");
    assert!(refused.contains("There is no good backup"), "{refused}");
    let message = start_error(&path, "file is not a database").to_string();
    assert!(message.contains("There is no good backup"), "{message}");
    assert_eq!(std::fs::read(&path).expect("library"), damaged);
    remove(&path);
}

/// A restore that cannot move each file leaves the library as it was.
#[tokio::test]
async fn nfr_rel_010_a_failed_move_changes_nothing() {
    let (path, _) = closed_library("repair-move").await;
    let damaged = overwrite(&path, 0, 0xA5);
    let beside = |name: &str| path.with_file_name(name);
    std::fs::write(beside("oosst.db-shm"), "index").expect("index");
    std::fs::write(beside("oosst.db-wal"), "wal").expect("WAL file");
    // A folder with the new name of the WAL file stops the second move.
    std::fs::create_dir_all(beside("oosst.damaged-1.db-wal/x")).expect("folder");
    move_library(&path, &beside("oosst.damaged-1.db")).expect_err("no move");
    assert_eq!(std::fs::read(&path).expect("library"), damaged);
    assert_eq!(
        std::fs::read(beside("oosst.db-shm")).expect("index"),
        b"index"
    );
    assert_eq!(
        std::fs::read(beside("oosst.db-wal")).expect("WAL file"),
        b"wal"
    );
    assert!(!beside("oosst.damaged-1.db").exists());
    remove(&path);
}

/// A power cut between the two moves of a restore: the next start completes
/// it. A copy that is not complete is not used.
#[tokio::test]
async fn nfr_rel_010_the_next_start_completes_a_restore() {
    let (path, _) = closed_library("repair-cut").await;
    let staged = path.with_file_name("oosst.db.restore");
    std::fs::rename(&path, &staged).expect("power cut");
    let (sessions, _) = content(&path).await;
    assert_eq!(sessions.len(), 2);
    assert!(!staged.exists());
    // With a library, a copy that stayed is not used.
    std::fs::write(&staged, "half a copy").expect("copy");
    assert_eq!(content(&path).await.0.len(), 2);
    std::fs::remove_file(&path).expect("the user removed the library");
    assert_eq!(content(&path).await.0.len(), 0);
    assert!(staged.exists());
    remove(&path);
}

/// A station that starts now has the lock of the library.
#[tokio::test]
async fn nfr_rel_010_nfr_rel_013_no_restore_while_a_station_starts() {
    let (path, _) = closed_library("repair-lock").await;
    let damaged = overwrite(&path, 0, 0xA5);
    let station = crate::library_lock::hold(&path).expect("lock");
    let refused = restore_damaged(&path).expect_err("a station starts");
    assert!(refused.contains("Stop OOSST first"), "{refused}");
    assert_eq!(std::fs::read(&path).expect("library"), damaged);
    drop(station);
    restore_damaged(&path).expect("restored");
    remove(&path);
}
