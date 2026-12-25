//! The History writer thread beside a session that records (NFR-REL-017).

use super::{
    tests::{legacy_shot, snapshot},
    tests_backup::{library, save},
    HistoryStore, Op,
};
use rusqlite::Connection;
use std::time::Duration;

/// The ended sessions of the test library.
const SESSIONS: u64 = 40;

fn recomputed(store: &HistoryStore) -> u64 {
    store.diagnostics()["recomputed_sessions"]
        .as_u64()
        .expect("count")
}

/// NFR-REL-017 "Update with an old library": after an update, the
/// recompute of the stored sessions waits for the end of the session.
#[tokio::test]
async fn nfr_rel_017_the_background_recompute_waits_for_the_session() {
    let (path, store, writer) = library("recompute-waits");
    for index in 0..SESSIONS {
        let shots = (1..=10)
            .map(|number| legacy_shot(number, number as i64 * 1_000_000, 1.0, 95))
            .collect();
        writer
            .save(
                snapshot(&format!("old-{index}"), "ended", shots),
                Vec::new(),
            )
            .await
            .expect("saved");
    }
    writer.close().await.expect("closed");
    drop((store, writer));
    Connection::open(&path)
        .expect("library")
        .execute("UPDATE session SET computed_with='0.0.0-older'", [])
        .expect("older core version");

    let (store, writer) = HistoryStore::open(path.clone()).expect("library");
    save(&writer, "live", "running").await;
    let at_start = recomputed(&store);
    for status in ["running", "paused", "running"] {
        save(&writer, "live", status).await;
        tokio::time::sleep(Duration::from_millis(100)).await;
        assert_eq!(recomputed(&store), at_start, "recompute while {status}");
    }
    save(&writer, "live", "ended").await;
    for _ in 0..600 {
        if recomputed(&store) == SESSIONS {
            break;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    assert_eq!(recomputed(&store), SESSIONS, "after the end");
    writer.close().await.expect("closed");
    drop((store, writer));
    let _ = std::fs::remove_dir_all(path.parent().expect("folder"));
}

/// NFR-REL-017 "Defect in one operation": the operation gets an error, and
/// the session that records continues in the same streams.
#[tokio::test]
async fn nfr_rel_017_a_panic_does_not_stop_the_writer() {
    let (path, store, writer) = library("writer-panic");
    save(&writer, "live", "running").await;
    let error = writer.send(Op::Panic).await.expect_err("panic");
    assert!(error.contains("Internal error"), "{error}");
    assert_eq!(store.diagnostics()["errors"], 1);
    save(&writer, "live", "ended").await;
    let sessions = store.sessions().expect("sessions");
    assert_eq!(sessions[0]["status"], "ended");
    writer.close().await.expect("closed");
    drop((store, writer));
    let _ = std::fs::remove_dir_all(path.parent().expect("folder"));
}

/// FR-SES-005: when the settings of a session cannot be read, an exclusion
/// gives an error and changes nothing. The default out-of-window policy in
/// place of them could count a shot in a different way without a message.
#[tokio::test]
async fn fr_ses_005_unreadable_settings_stop_the_exclusion() {
    let (path, store, writer) = library("unreadable-settings");
    writer
        .save(
            snapshot("old", "ended", vec![legacy_shot(1, 1_000_000, 1.0, 95)]),
            Vec::new(),
        )
        .await
        .expect("saved");
    let stored = || store.session("old").expect("read").expect("session")["snapshot"].clone();
    let before = stored();
    Connection::open(&path)
        .expect("library")
        .execute("UPDATE session SET settings_json=x'00'", [])
        .expect("not a text");
    let request = super::exclusion::ShotExclusion {
        shot_number: 1,
        excluded: true,
    };
    let excluded = writer.exclude_shot("old".into(), request).await;
    assert!(excluded.is_err(), "{excluded:?}");
    assert_eq!(before, stored());
    writer.close().await.expect("closed");
    drop((store, writer));
    let _ = std::fs::remove_dir_all(path.parent().expect("folder"));
}
