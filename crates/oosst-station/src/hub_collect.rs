//! Collection of the finished sessions of the stations (FR-HUB-007,
//! docs/17 §4.9).
//!
//! Every [`INTERVAL`] the hub reads the session list of each paired station
//! (`GET /api/v1/sessions`, a list without the session content) with its
//! station token: the newest page, and one older page in turn. It downloads
//! the `.oosst` file (`GET /api/v1/history/sessions/{id}/export.oosst`) of
//! an `ended` or `recovered` session and imports it with the import of
//! FR-DATA-005. The station keeps its own copy.
//!
//! [`plan`] decides with the collection journal (`history::collected`) what
//! the hub does with a session:
//!
//! - A session that the hub does not know: collect it.
//! - A session that changed on the station, for example after a correction:
//!   collect it again. It replaces the copy of the hub.
//! - A copy that the user changed on the hub: do not replace it. The hub
//!   counts and shows the conflict (A10).
//! - A copy that the user deleted on the hub: do not collect it again.
//! - A conflict whose session the user deleted on the station: it ends, and
//!   the copy of the hub stays ([`end_conflicts`]).
//!
//! The hub collects at most [`PER_PASS`] sessions of one station in one
//! pass, so a station with a long history does not hold the others. It asks
//! up to [`LANES`] stations at the same time and does not wait for a station
//! that is still busy, so a slow station does not hold the others. After a failure, a session waits longer
//! before each next try, so it does not hold the other sessions.

use crate::history::archive::{OnConflict, MAX_FILE_BYTES};
use crate::history::{collected::Entry, HistoryStore};
use crate::hub_client::{self, Call, Failure, Limits};
use crate::hub_discovery::{self, Discovery};
use crate::session_upload::{receive, ImportFolder};
use crate::shooters_api::ApiError;
use crate::{task_guard::TaskGuard, AppState};
use futures_util::stream::{FuturesUnordered, StreamExt as _, TryStreamExt as _};
use http_body_util::BodyStream;
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};
use std::future::Future;
use std::net::SocketAddr;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tokio::sync::Semaphore;

/// The time between two collection passes.
pub const INTERVAL: Duration = Duration::from_secs(10);

/// The most sessions of one station in one pass.
pub const PER_PASS: usize = 4;

/// The most stations that the hub collects from at the same time.
const LANES: usize = 8;

/// The most session files that the hub downloads and imports at the same
/// time. A hub can be a small computer.
const FILES: usize = 2;

/// The most bytes of one page of the session list of a station.
const MAX_LIST_BYTES: usize = 16 * 1024 * 1024;

/// The sessions of one page of the session list.
const PAGE: usize = 100;

/// The time limit of one page of the session list. A small computer with a
/// long history needs more time than for the other requests of the hub.
const LIST_TIME: Duration = Duration::from_secs(30);

/// The time limit of the connection for a session file.
const CONNECT_TIME: Duration = Duration::from_secs(3);

/// The time limit of the download of one session file.
const FILE_TIME: Duration = Duration::from_secs(300);

/// The error of a session file that needs more time.
const LATE: &str = "the station did not send the file in time";

/// The longest time between two tries of a session that fails.
const MAX_WAIT: Duration = Duration::from_secs(600);

/// A failed session that the station lists no more, for example after a
/// delete on the station, leaves the failures after this time. The hub
/// reads each page of the list of a long history in this time.
const GONE: Duration = Duration::from_secs(3600);

/// The session states that are finished.
const FINISHED: [&str; 2] = ["ended", "recovered"];

/// A session that the hub could not collect.
#[derive(Debug)]
struct Retry {
    tries: u32,
    next: Instant,
    error: String,
}

/// The state of the collection from one station.
#[derive(Debug, Default)]
struct Lane {
    /// The cursor of the next older page. `None`: start again after the
    /// newest page.
    cursor: Option<String>,
    /// The error of the last list request.
    list_error: Option<String>,
    failed: BTreeMap<String, Retry>,
    /// The sessions of the journal that are in conflict.
    conflicts: usize,
    /// The last conflict that [`end_conflicts`] asked the station for.
    asked: String,
}

impl Lane {
    fn due(&self, id: &str, now: Instant) -> bool {
        self.failed.get(id).is_none_or(|retry| retry.next <= now)
    }

    /// Forgets the failures that no pass tried again for [`GONE`].
    fn forget_gone(&mut self, now: Instant) {
        self.failed.retain(|_, retry| now < retry.next + GONE);
    }

    fn fail(&mut self, id: &str, error: String, now: Instant) {
        let tries = self.failed.get(id).map_or(1, |retry| retry.tries + 1);
        let wait = INTERVAL.saturating_mul(1 << tries.min(6)).min(MAX_WAIT);
        let next = now + wait;
        self.failed
            .insert(id.to_owned(), Retry { tries, next, error });
    }
}

/// The collection counters of `GET /api/v1/hub/stations` (A10).
#[derive(Debug)]
pub struct CollectStats {
    /// A permit for each session file that arrives ([`FILES`]).
    files: Semaphore,
    /// Sessions that the hub imported or replaced.
    imported: AtomicU64,
    /// Sessions that the user changed on the hub and that changed on the
    /// station too.
    conflicts: AtomicU64,
    /// Lists, downloads or imports that failed.
    failed: AtomicU64,
    lanes: Mutex<BTreeMap<String, Lane>>,
}

impl Default for CollectStats {
    fn default() -> Self {
        Self {
            files: Semaphore::new(FILES),
            imported: AtomicU64::default(),
            conflicts: AtomicU64::default(),
            failed: AtomicU64::default(),
            lanes: Mutex::default(),
        }
    }
}

impl CollectStats {
    /// The `collect` object of `GET /api/v1/hub/stations`.
    pub fn json(&self) -> Value {
        json!({
            "imported": self.imported.load(Ordering::Relaxed),
            "conflicts": self.conflicts.load(Ordering::Relaxed),
            "failed": self.failed.load(Ordering::Relaxed),
        })
    }

    /// The `collect` object of one station of the list: the sessions that
    /// wait for a new try, the conflicts and the last error.
    pub fn lane_json(&self, station_id: &str) -> Value {
        let lanes = hub_discovery::lock(&self.lanes);
        let Some(lane) = lanes.get(station_id) else {
            return json!({"failed": 0, "conflicts": 0, "error": null});
        };
        let newest = lane.failed.values().max_by_key(|retry| retry.next);
        let error = lane.list_error.as_ref();
        json!({
            "failed": lane.failed.len(),
            "conflicts": lane.conflicts,
            "error": error.or(newest.map(|retry| &retry.error)),
        })
    }

    fn lane<T>(&self, station_id: &str, change: impl FnOnce(&mut Lane) -> T) -> T {
        change(
            hub_discovery::lock(&self.lanes)
                .entry(station_id.to_owned())
                .or_default(),
        )
    }

    /// Forgets the state of a station that left the list. The journal of
    /// the collected sessions stays, so a station that comes back does not
    /// give a session two times.
    pub fn forget(&self, station_id: &str) {
        hub_discovery::lock(&self.lanes).remove(station_id);
    }

    /// Counts and logs a failure of the list of `station_id`. A failure
    /// that stays gives one warning.
    fn list_failed(&self, station_id: &str, error: String) {
        self.failed.fetch_add(1, Ordering::Relaxed);
        let new = self.lane(station_id, |lane| {
            let new = lane.list_error.as_ref() != Some(&error);
            lane.list_error = Some(error.clone());
            new
        });
        if new {
            tracing::warn!(%station_id, %error, "no session list from the station");
        }
    }
}

/// The address, the `Host` header and the token of a paired station that
/// answers at its listed address.
async fn station(discovery: &Discovery, station_id: &str) -> Option<(SocketAddr, String, String)> {
    let token = discovery.tokens.token(station_id)?;
    let (address, authority) = crate::hub_identity::address(discovery, station_id)
        .await
        .ok()?;
    Some((address, authority, token))
}

/// The id and `updated_utc` of the finished sessions of a list page.
fn finished(page: &Value) -> Vec<(String, String)> {
    page["sessions"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|session| {
            session["status"]
                .as_str()
                .is_some_and(|status| FINISHED.contains(&status))
        })
        .filter_map(|session| {
            let text = |name: &str| session[name].as_str().map(str::to_owned);
            Some((text("id")?, text("updated_utc")?))
        })
        .collect()
}

/// The copy of a session in the library of the hub.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Copy {
    /// No copy, or the user deleted it.
    None,
    /// The user deleted it, and can still restore it (FR-REP-008).
    Deleted,
    /// The `updated_utc` of the copy.
    Stored(String),
}

/// What the hub does with a listed session.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Step {
    /// The hub has this state of the session, or the user deleted it.
    Skip,
    /// The copy is this state of the session already: only write the
    /// journal (a session that an older version of the hub collected).
    Adopt,
    /// Download and import the session.
    Import(OnConflict),
}

/// Decides the step for a session with `updated_utc` = `listed` on the
/// station.
fn plan(listed: &str, journal: Option<&Entry>, copy: &Copy) -> Step {
    let journal = match (copy, journal) {
        (Copy::Deleted, _) => return Step::Skip,
        (Copy::None, None) => return Step::Import(OnConflict::Ask),
        // The user deleted the copy. After a conflict, this is the choice
        // for the session of the station.
        (Copy::None, Some(entry)) if entry.hub_utc.is_some() => return Step::Skip,
        (Copy::None, Some(_)) => return Step::Import(OnConflict::Ask),
        (Copy::Stored(stored), None) if stored == listed => return Step::Adopt,
        (Copy::Stored(_), None) => return Step::Import(OnConflict::Ask),
        (Copy::Stored(_), Some(entry)) => entry,
    };
    if journal.station_utc == listed {
        return Step::Skip;
    }
    // The import compares the copy with the journal, because the user can
    // change or delete the copy during the download.
    Step::Import(match &journal.hub_utc {
        Some(known) => OnConflict::Update(known.clone()),
        None => OnConflict::Ask,
    })
}

/// Runs `read` on the library of the hub in a blocking task.
async fn library<T: Send + 'static>(
    history: &Arc<HistoryStore>,
    read: impl FnOnce(&HistoryStore) -> Result<T, String> + Send + 'static,
) -> Result<T, String> {
    let history = Arc::clone(history);
    tokio::task::spawn_blocking(move || read(&history))
        .await
        .map_err(|error| error.to_string())?
}

async fn copy_of(history: &Arc<HistoryStore>, id: &str) -> Result<Copy, String> {
    let id = id.to_owned();
    let version = library(history, move |history| history.stored_version(&id)).await?;
    Ok(match version {
        None => Copy::None,
        Some((status, _)) if status == "discarded" => Copy::Deleted,
        Some((_, updated)) => Copy::Stored(updated),
    })
}

/// Runs `work` for each station of `paired` at each tick, for up to
/// [`LANES`] stations at the same time. A station whose last `work` still
/// runs waits for a later tick, so a slow station holds only itself.
async fn each_lane<F: Future<Output = ()>>(
    mut ticks: tokio::time::Interval,
    paired: impl Fn() -> Vec<String>,
    work: impl Fn(String) -> F,
) {
    let free = Semaphore::new(LANES);
    let mut busy = BTreeSet::new();
    let mut running = FuturesUnordered::new();
    loop {
        tokio::select! {
            _ = ticks.tick() => {
                for id in paired() {
                    if busy.insert(id.clone()) {
                        running.push(async {
                            let _lane = free.acquire().await;
                            work(id.clone()).await;
                            id
                        });
                    }
                }
            }
            Some(id) = running.next() => {
                busy.remove(&id);
            }
        }
    }
}

/// The newest page of the session list and one older page. The pages take
/// turns, so each pass has at most two requests and the hub still sees a
/// correction of an old session.
async fn listed(
    stats: &CollectStats,
    station_id: &str,
    (address, authority, token): (SocketAddr, &str, &str),
    connect: Duration,
) -> Result<Vec<(String, String)>, String> {
    let page = |cursor: Option<String>| async move {
        let mut path = format!("/api/v1/sessions?limit={PAGE}");
        if let Some(cursor) = cursor {
            path.push_str("&cursor=");
            path.push_str(&cursor.replace('|', "%7C").replace('+', "%2B"));
        }
        let call = Call {
            bearer: Some(token),
            ..Call::get(&path)
        };
        let limits = Limits {
            connect,
            total: LIST_TIME,
            body_bytes: MAX_LIST_BYTES,
        };
        match hub_client::call(address, authority, call, limits).await {
            Ok((200, page)) => Ok(page),
            Ok((status, _)) => Err(format!("the station answered {status} to the session list")),
            Err(failure) => Err(format!("no session list from the station: {failure:?}")),
        }
    };
    let next = |page: &Value| page["next_cursor"].as_str().map(str::to_owned);
    let newest = page(None).await?;
    let mut sessions = finished(&newest);
    let turn = stats.lane(station_id, |lane| lane.cursor.take());
    if let Some(cursor) = turn.or_else(|| next(&newest)) {
        let older = page(Some(cursor)).await?;
        sessions.extend(finished(&older));
        stats.lane(station_id, |lane| lane.cursor = next(&older));
    }
    Ok(sessions)
}

async fn collect_station(state: &AppState, discovery: &Discovery, station_id: &str) {
    let stats = &discovery.collect;
    let Some((address, authority, token)) = station(discovery, station_id).await else {
        return;
    };
    let station = (address, authority.as_str(), token.as_str());
    let Some(history) = state.history.clone() else {
        stats.list_failed(station_id, "the hub has no library".to_owned());
        return;
    };
    let connect = discovery.limits.connect;
    let sessions = match listed(stats, station_id, station, connect).await {
        Ok(sessions) => sessions,
        Err(error) => {
            stats.list_failed(station_id, error);
            return;
        }
    };
    let id = station_id.to_owned();
    let mut journal = match library(&history, move |history| history.collected(&id)).await {
        Ok(journal) => journal,
        Err(error) => {
            stats.list_failed(
                station_id,
                format!("the hub cannot read its library: {error}"),
            );
            return;
        }
    };
    stats.lane(station_id, |lane| lane.list_error = None);
    let seen: BTreeSet<String> = sessions.iter().map(|(id, _)| id.clone()).collect();
    let mut tried = 0;
    for (id, updated) in sessions {
        if tried == PER_PASS {
            break;
        }
        if !stats.lane(station_id, |lane| lane.due(&id, Instant::now())) {
            continue;
        }
        let listed = (id.as_str(), updated.as_str());
        match collect(state, stats, &history, station, listed, journal.get(&id)).await {
            Ok(None) => {
                stats.lane(station_id, |lane| lane.failed.remove(&id));
            }
            Ok(Some((entry, status))) => {
                tried += usize::from(status != "adopted");
                if status == "conflict" {
                    stats.conflicts.fetch_add(1, Ordering::Relaxed);
                    tracing::warn!(%station_id, session_id = %id,
                        "the user changed this session on the hub: the change of the station is not collected");
                } else {
                    let new = matches!(status.as_str(), "imported" | "replaced");
                    stats.imported.fetch_add(u64::from(new), Ordering::Relaxed);
                    tracing::info!(%station_id, session_id = %id, %status, "hub collected a session");
                }
                let stored = history
                    .writer()
                    .collected(station_id.to_owned(), id.clone(), entry.clone())
                    .await;
                if let Err(error) = stored {
                    tracing::warn!(%station_id, session_id = %id, %error, "collection journal not written");
                }
                journal.insert(id.clone(), entry);
                stats.lane(station_id, |lane| lane.failed.remove(&id));
            }
            Err(error) => {
                tried += 1;
                stats.failed.fetch_add(1, Ordering::Relaxed);
                tracing::warn!(%station_id, session_id = %id, %error, "hub did not collect a session");
                stats.lane(station_id, |lane| lane.fail(&id, error, Instant::now()));
            }
        }
    }
    end_conflicts(&history, stats, station_id, station, &seen, &mut journal).await;
    let conflicts = journal
        .values()
        .filter(|entry| entry.hub_utc.is_none())
        .count();
    stats.lane(station_id, |lane| {
        lane.conflicts = conflicts;
        lane.forget_gone(Instant::now());
    });
}

/// Ends the conflicts whose session the station does not have any more:
/// only the copy of the hub is left, so there is nothing to decide. The
/// pages of a pass do not have each session of the station, so the hub asks
/// for at most [`PER_PASS`] conflicts that are not in `seen`, in turn. A
/// session that comes back, for example from a backup, is a new conflict.
pub(crate) async fn end_conflicts(
    history: &Arc<HistoryStore>,
    stats: &CollectStats,
    station_id: &str,
    (address, authority, token): (SocketAddr, &str, &str),
    seen: &BTreeSet<String>,
    journal: &mut BTreeMap<String, Entry>,
) {
    let asked = stats.lane(station_id, |lane| lane.asked.clone());
    let open = |(id, entry): (&String, &Entry)| {
        (entry.hub_utc.is_none() && !seen.contains(id)).then(|| id.clone())
    };
    let (before, after): (Vec<_>, Vec<_>) =
        journal.iter().filter_map(open).partition(|id| *id <= asked);
    for id in after.into_iter().chain(before).take(PER_PASS) {
        let path = format!("/api/v1/sessions/{id}");
        let call = Call {
            bearer: Some(token),
            ..Call::get(&path)
        };
        // Another answer than 404, and no answer, leave the conflict open.
        let answer = hub_client::call(address, authority, call, Limits::default()).await;
        let gone = matches!(answer, Ok((404, _)));
        stats.lane(station_id, |lane| lane.asked.clone_from(&id));
        if answer.is_err() {
            return;
        }
        if !gone {
            continue;
        }
        let removed = history
            .writer()
            .forget_collected(station_id.to_owned(), id.clone())
            .await;
        match removed {
            Ok(_) => {
                tracing::info!(%station_id, session_id = %id,
                    "the station does not have this session any more: the conflict ends");
                journal.remove(&id);
            }
            Err(error) => {
                tracing::warn!(%station_id, session_id = %id, %error, "collection journal not written");
            }
        }
    }
}

/// Does the step of one listed session. Returns the new journal entry and
/// the import status, or `None` when nothing changed.
pub(crate) async fn collect(
    state: &AppState,
    stats: &CollectStats,
    history: &Arc<HistoryStore>,
    station: (SocketAddr, &str, &str),
    (id, updated): (&str, &str),
    journal: Option<&Entry>,
) -> Result<Option<(Entry, String)>, String> {
    // The usual case needs no read of the session row.
    if journal.is_some_and(|entry| entry.station_utc == updated && entry.hub_utc.is_some()) {
        return Ok(None);
    }
    let entry = |hub_utc: Option<String>| Entry {
        station_utc: updated.to_owned(),
        hub_utc,
    };
    let on_conflict = match plan(updated, journal, &copy_of(history, id).await?) {
        Step::Skip => return Ok(None),
        Step::Adopt => {
            return Ok(Some((
                entry(Some(updated.to_owned())),
                "adopted".to_owned(),
            )));
        }
        Step::Import(on_conflict) => on_conflict,
    };
    let status = {
        let _file = stats.files.acquire().await.map_err(|e| e.to_string())?;
        collect_session(state, station, id, on_conflict).await?
    };
    let copy = match (copy_of(history, id).await?, status.as_str()) {
        (Copy::Stored(_), "conflict") => None,
        // The user deleted the copy during the download. The journal stays,
        // so the next pass does not bring the session back.
        (_, "conflict") => return Ok(None),
        (Copy::Stored(copy), _) => Some(copy),
        _ => None,
    };
    Ok(Some((entry(copy), status)))
}

/// Downloads and imports one session. Returns the import status.
async fn collect_session(
    state: &AppState,
    (address, authority, token): (SocketAddr, &str, &str),
    id: &str,
    on_conflict: OnConflict,
) -> Result<String, String> {
    let path = format!("/api/v1/history/sessions/{id}/export.oosst");
    let call = Call {
        bearer: Some(token),
        ..Call::get(&path)
    };
    let message = |error: ApiError| error.message().to_owned();
    let library = state.history.as_ref().ok_or("History unavailable")?.path();
    let folder = ImportFolder::new(library).map_err(message)?;
    let download = async {
        let answer = hub_client::open(address, authority, call, CONNECT_TIME)
            .await
            .map_err(|failure| match failure {
                Failure::Timeout => LATE.to_owned(),
                other => format!("{other:?}"),
            })?;
        if answer.status != 200 {
            let status = answer.status;
            return Err(format!("the station answered {status} to the export"));
        }
        let parts = BodyStream::new(answer.body)
            .try_filter_map(|frame| std::future::ready(Ok(frame.into_data().ok())));
        receive(parts, &folder.file(), MAX_FILE_BYTES)
            .await
            .map_err(message)
    };
    tokio::time::timeout(FILE_TIME, download)
        .await
        .map_err(|_| LATE.to_owned())??;
    match crate::archive_api::import_file(state, &folder, Some(id), on_conflict).await {
        Ok(answer) => Ok(answer["status"].as_str().unwrap_or("imported").to_owned()),
        Err(error) if error.code() == "conflict" => Ok("conflict".to_owned()),
        Err(error) => Err(message(error)),
    }
}

/// Collects from each paired station every [`INTERVAL`] in a task
/// (NFR-REL-021).
pub fn watch(guard: &TaskGuard, state: &AppState, discovery: &Arc<Discovery>) {
    let (state, discovery) = (state.clone(), Arc::clone(discovery));
    guard.run("collection of the sessions", move || {
        let (state, discovery) = (state.clone(), Arc::clone(&discovery));
        async move {
            let mut ticks = tokio::time::interval(INTERVAL);
            ticks.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
            let (state, discovery) = (&state, &discovery);
            each_lane(
                ticks,
                || discovery.tokens.paired_ids(),
                |id| async move { collect_station(state, discovery, &id).await },
            )
            .await;
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The slow station never ends its work, and the other one gets its
    /// next rounds.
    #[tokio::test]
    async fn fr_hub_007_a_slow_station_does_not_hold_the_others() {
        let (slow, fast) = (AtomicU64::new(0), AtomicU64::new(0));
        let enough = tokio::sync::Notify::new();
        let (slow, fast, enough) = (&slow, &fast, &enough);
        let lanes = each_lane(
            tokio::time::interval(Duration::from_millis(5)),
            || vec!["slow".to_owned(), "fast".to_owned()],
            |id| async move {
                if id == "slow" {
                    slow.fetch_add(1, Ordering::Relaxed);
                    std::future::pending::<()>().await;
                } else if fast.fetch_add(1, Ordering::Relaxed) == 2 {
                    enough.notify_one();
                }
            },
        );
        let rounds = async {
            tokio::select! {
                () = lanes => {}
                () = enough.notified() => {}
            }
        };
        let end = tokio::time::timeout(Duration::from_secs(20), rounds).await;
        assert!(end.is_ok(), "the slow station holds the other one");
        assert_eq!(slow.load(Ordering::Relaxed), 1);
    }

    #[test]
    fn fr_hub_007_collects_only_finished_sessions() {
        let page = json!({"sessions": [
            {"id": "a", "status": "ended", "updated_utc": "t1"},
            {"id": "b", "status": "running", "updated_utc": "t2"},
            {"id": "c", "status": "recovered", "updated_utc": "t3"},
            {"id": "d", "status": "discarded", "updated_utc": "t4"},
            {"status": "ended", "updated_utc": "t5"}
        ], "next_cursor": null});
        let own = |id: &str, updated: &str| (id.to_owned(), updated.to_owned());
        assert_eq!(finished(&page), [own("a", "t1"), own("c", "t3")]);
        assert!(finished(&json!([])).is_empty());
    }

    #[test]
    fn fr_hub_007_the_journal_decides_what_the_hub_collects() {
        let entry = |hub: Option<&str>| Entry {
            station_utc: "s1".to_owned(),
            hub_utc: hub.map(str::to_owned),
        };
        let stored = |utc: &str| Copy::Stored(utc.to_owned());
        let ask = Step::Import(OnConflict::Ask);
        // The import refuses a copy with another version than "h1".
        let update = Step::Import(OnConflict::Update("h1".to_owned()));
        let collected = entry(Some("h1"));
        let conflict = entry(None);
        for (name, listed, journal, copy, step) in [
            ("new", "s1", None, Copy::None, ask.clone()),
            ("older hub", "s1", None, stored("s1"), Step::Adopt),
            ("own import", "s1", None, stored("h1"), ask.clone()),
            ("same", "s1", Some(&collected), stored("h1"), Step::Skip),
            (
                "corrected on the station",
                "s2",
                Some(&collected),
                stored("h1"),
                update.clone(),
            ),
            (
                "corrected on both",
                "s2",
                Some(&collected),
                stored("h2"),
                update,
            ),
            (
                "open conflict, then corrected",
                "s2",
                Some(&conflict),
                stored("h2"),
                ask.clone(),
            ),
            (
                "deleted on the hub",
                "s1",
                Some(&collected),
                Copy::None,
                Step::Skip,
            ),
            (
                "deleted, then corrected",
                "s2",
                Some(&collected),
                Copy::None,
                Step::Skip,
            ),
            (
                "undo is open",
                "s2",
                Some(&collected),
                Copy::Deleted,
                Step::Skip,
            ),
            (
                "open conflict",
                "s1",
                Some(&conflict),
                stored("h2"),
                Step::Skip,
            ),
            (
                "conflict solved",
                "s1",
                Some(&conflict),
                Copy::None,
                ask.clone(),
            ),
        ] {
            assert_eq!(plan(listed, journal, &copy), step, "{name}");
        }
    }

    #[test]
    fn fr_hub_007_a_session_that_fails_waits_longer_each_time() {
        let stats = CollectStats::default();
        let start = Instant::now();
        let after = |seconds| start + Duration::from_secs(seconds);
        stats.lane("s", |lane| {
            assert!(lane.due("a", start));
            lane.fail("a", "no file".to_owned(), start);
            assert!(!lane.due("a", after(19)));
            assert!(lane.due("a", after(20)));
            assert!(lane.due("b", start));
            for _ in 0..40 {
                lane.fail("a", "no file".to_owned(), start);
            }
            assert!(lane.due("a", after(600)));
            // The station lists the session: the hub tries it again.
            lane.forget_gone(after(600 + 3_599));
            assert_eq!(lane.failed.len(), 1);
        });
        assert_eq!(
            stats.lane_json("s"),
            json!({"failed": 1, "conflicts": 0, "error": "no file"})
        );
        stats.list_failed("s", "no list".to_owned());
        assert_eq!(stats.lane_json("s")["error"], "no list");
        assert_eq!(stats.json()["failed"], 1);
        assert_eq!(stats.lane_json("other")["failed"], 0);
        // The user deleted the session on the station.
        stats.lane("s", |lane| {
            lane.list_error = None;
            lane.forget_gone(after(600 + 3_600));
        });
        assert_eq!(
            stats.lane_json("s"),
            json!({"failed": 0, "conflicts": 0, "error": null})
        );
    }
}
