//! The user changes the copy of a session on the hub while the hub
//! downloads the session again (FR-HUB-007). The download can need minutes,
//! so the decision before it can be old at the import.

use super::*;
use crate::history::{archive, collected::Entry, HistoryStore, HistoryWriter};
use crate::hub_collect::{collect, CollectStats};
use axum::{response::IntoResponse, routing::get, Router};
use oosst_core::session::SessionMetaPatch;
use std::path::Path;

/// The version-1 library of the first station release, and its session.
const V1_FIXTURE: &[u8] = include_bytes!("../../../testdata/storage/history-v1.db");
const SESSION: &str = "01a1b256-0762-7213-94cc-9b31fb14ea9c";
/// The `updated_utc` of the session on the lane after its correction.
const LISTED: &str = "2027-01-01T10:00:00.000Z";

/// What the user of the hub does during the download.
#[derive(Clone, Copy, Debug, PartialEq)]
enum During {
    Nothing,
    Edit,
    /// The user deletes the copy and can still restore it.
    Delete,
    /// The user deletes the copy, and the undo time ends.
    DeleteForEver,
}

/// The copy on the hub after the collection: its title, and if it is
/// deleted. `None` without a row.
fn copy(library: &Path) -> Option<(String, bool)> {
    rusqlite::Connection::open(library)
        .expect("library")
        .query_row(
            "SELECT title,status='discarded' FROM session WHERE id=?1",
            [SESSION],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .ok()
}

async fn act(store: &HistoryStore, writer: &HistoryWriter, during: During) {
    let id = || SESSION.to_owned();
    match during {
        During::Nothing => {}
        During::Edit => {
            let title = SessionMetaPatch {
                title: Some("Hub title".to_owned()),
                ..SessionMetaPatch::default()
            };
            writer.update_meta(id(), title).await.expect("edit");
        }
        During::Delete => {
            let window = Duration::from_secs(600);
            let deleted = writer.delete_from_history(id(), window).await;
            deleted.expect("delete");
        }
        During::DeleteForEver => {
            let deleted = writer.delete_from_history(id(), Duration::ZERO).await;
            deleted.expect("delete");
            let deadline = Instant::now() + Duration::from_secs(20);
            while store.stored_version(SESSION).expect("version").is_some() {
                assert!(Instant::now() < deadline, "the session stays");
                tokio::time::sleep(Duration::from_millis(10)).await;
            }
        }
    }
}

/// Collects the corrected session of a lane one time. `same` is false when
/// the user changed the copy also before the download. Gives the journal
/// entry with the status, and the copy.
async fn collect_during(
    during: During,
    same: bool,
) -> (Option<(Entry, String)>, Option<(String, bool)>) {
    let folder = std::env::temp_dir().join(format!("oosst-collect-{}", uuid::Uuid::now_v7()));
    std::fs::create_dir_all(&folder).expect("folder");
    let library = folder.join("oosst.db");
    std::fs::write(&library, V1_FIXTURE).expect("fixture");
    let (store, writer) = HistoryStore::open(library.clone()).expect("library");
    let file = folder.join("session.oosst");
    let bytes = archive::export(&library, SESSION, false).expect("export");
    std::fs::write(&file, bytes).expect("file");
    rusqlite::Connection::open(&file)
        .and_then(|file| file.execute("UPDATE session SET title='Lane title'", []))
        .expect("corrected on the lane");
    let bytes = std::fs::read(&file).expect("file");

    let lane = Router::new().route(
        "/api/v1/history/sessions/{id}/export.oosst",
        get({
            let (store, writer) = (Arc::clone(&store), writer.clone());
            move || async move {
                act(&store, &writer, during).await;
                bytes.into_response()
            }
        }),
    );
    let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
    let address = listener.local_addr().expect("address");
    tokio::spawn(async move { axum::serve(listener, lane).await });

    let hub = station_build(
        HubConfig::default(),
        None,
        Arc::new(camera::CameraSettingsStore::with_test_frames(&[])),
        None,
        TcpListener::bind("127.0.0.1:0").await.expect("bind"),
        None,
        Some((Arc::clone(&store), writer)),
    )
    .await;
    let (_, stored) = store.stored_version(SESSION).expect("read").expect("copy");
    let journal = Entry {
        station_utc: "2026-12-31T10:00:00.000Z".to_owned(),
        hub_utc: Some(if same { stored } else { "older".to_owned() }),
    };
    let authority = address.to_string();
    let collected = collect(
        &hub.state,
        &CollectStats::default(),
        &store,
        (address, authority.as_str(), "token"),
        (SESSION, LISTED),
        Some(&journal),
    )
    .await
    .expect("collected");
    let copy = copy(&library);
    drop((hub, store));
    let _ = std::fs::remove_dir_all(folder);
    (collected, copy)
}

#[tokio::test]
async fn fr_hub_007_a_correction_of_the_lane_replaces_the_copy() {
    let (collected, copy) = collect_during(During::Nothing, true).await;
    let (entry, status) = collected.expect("entry");
    assert_eq!(status, "replaced");
    assert_eq!(entry.station_utc, LISTED);
    assert!(entry.hub_utc.is_some());
    assert_eq!(copy, Some(("Lane title".to_owned(), false)));
}

#[tokio::test]
async fn fr_hub_007_an_edit_during_the_download_stays() {
    let (collected, copy) = collect_during(During::Edit, true).await;
    assert_eq!(copy, Some(("Hub title".to_owned(), false)));
    let (entry, status) = collected.expect("entry");
    assert_eq!((status.as_str(), entry.hub_utc), ("conflict", None));
}

/// The journal stays as it is. Thus the next pass knows that the user
/// deleted the copy, and it takes the correction after an undo.
#[tokio::test]
async fn fr_hub_007_a_copy_deleted_during_the_download_does_not_come_back() {
    for same in [true, false] {
        for during in [During::Delete, During::DeleteForEver] {
            let (collected, copy) = collect_during(during, same).await;
            assert!(
                copy.as_ref().is_none_or(|(_, deleted)| *deleted),
                "{during:?}, same {same}: {copy:?}"
            );
            assert_eq!(collected, None, "{during:?}, same {same}");
        }
    }
}
