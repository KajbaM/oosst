//! The write outbox of the actor (NFR-LAT-001, NFR-REL-001, FR-DATA-002,
//! OpenSpec change `history-write-outbox`). A gated History writer holds
//! each save until the test lets it go on or fail.

use super::tests_flush::{camera_actor, feed, library};
use super::tests_runtime::camera_shot;
use super::*;

/// A store, a gated writer on it, and the gate.
fn gated_store(
    name: &str,
) -> (
    Arc<history::HistoryStore>,
    history::HistoryWriter,
    history::SaveGate,
) {
    let (store, inner) = history::HistoryStore::open(library(name)).expect("library");
    let (writer, gate) = history::HistoryWriter::gated(&inner);
    (store, writer, gate)
}

/// NFR-REL-001: a commit does not end before the writer stored the
/// session, and a failed save gives its error.
#[tokio::test]
async fn nfr_rel_001_commit_waits_for_the_writer() {
    let (_store, writer, mut gate) = gated_store("outbox-gate");
    let (mut actor, origin) = camera_actor();
    let mut saved = Saved::default();
    feed(&mut actor, origin, 0, 400_000);
    {
        let commit = commit_history(&mut actor, Some(&writer), &mut saved);
        tokio::pin!(commit);
        assert!(
            time::timeout(Duration::from_millis(50), &mut commit)
                .await
                .is_err(),
            "the commit waits for the gate"
        );
        assert!(!gate.arrived().await, "a full write");
        gate.release();
        commit.await.expect("commit");
    }
    assert_eq!(saved.snapshot.session_id, actor.snapshot.session_id);
    feed(&mut actor, origin, 400_000, 800_000);
    gate.fail();
    let error = commit_history(&mut actor, Some(&writer), &mut saved)
        .await
        .expect_err("failed save");
    assert!(error.starts_with("History write failed"), "{error}");
    assert_eq!(actor.input_view().status, "paused");
}

/// NFR-REL-001: the rollback state is the state at the start of the write,
/// also when the actor changes during the write. After a failed write, its
/// samples come before the later samples.
#[tokio::test]
async fn nfr_rel_001_write_stores_the_state_of_its_start() {
    let (_store, writer, mut gate) = gated_store("outbox-start");
    let (mut actor, origin) = camera_actor();
    let mut saved = Saved::default();
    feed(&mut actor, origin, 0, 2_000_000);
    let mut write = outbox::start_full(&mut actor, &writer);
    assert!(!gate.arrived().await, "a full write");
    assert!(!actor.dirty && actor.recorded_points.is_empty());
    camera_shot(&mut actor, 2_000_000, 1.0).expect("shot");
    assert!(actor.dirty, "the shot belongs to the next write");
    gate.release();
    let result = write.answer().await;
    write.end(&mut actor, &mut saved, result).expect("write");
    assert!(actor.dirty, "the shot is not stored yet");
    assert!(saved.snapshot.shots.is_empty());
    assert_eq!(actor.snapshot.shots.len(), 1);

    feed(&mut actor, origin, 2_000_000, 2_200_000);
    let mut write = outbox::start_full(&mut actor, &writer);
    feed(&mut actor, origin, 2_200_000, 2_400_000);
    gate.fail();
    let result = write.answer().await;
    write
        .end(&mut actor, &mut saved, result)
        .expect_err("failed write");
    assert!(actor.snapshot.shots.is_empty(), "the shot is rolled back");
    let times: Vec<i64> = actor
        .recorded_points
        .iter()
        .map(|recorded| recorded.point.t_us)
        .collect();
    assert!(times.windows(2).all(|pair| pair[0] < pair[1]), "{times:?}");
    assert_eq!(times.first(), Some(&2_004_000));
    assert_eq!(times.last(), Some(&2_400_000));
    assert_eq!(times.len(), 100);
}
