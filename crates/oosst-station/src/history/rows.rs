//! Normalised session rows (docs/16 §4.3; FR-DATA-001, FR-TRK-003,
//! FR-SES-007, FR-SHOT-009). The session actor sends its snapshot; this
//! module keeps the `phase`, `pause_interval`, `series`, `shot`,
//! `shot_metric`, `episode`, `sound_event` and `audit_entry` rows equal to
//! it. Rows are upserted by their station key, so a repeated save changes
//! nothing. A per-writer cache skips rows whose content did not change.

use crate::session_actor::view::{EpisodeView, ShotView, SoundEventView, SoundSource};
use crate::Snapshot;
use oosst_core::session::ShotKind;
use rusqlite::{params, Transaction};
use serde_json::{json, Value};
use std::{
    collections::{hash_map::DefaultHasher, BTreeMap, BTreeSet},
    hash::{Hash, Hasher},
    sync::Arc,
};

use super::schema::NOW_UTC;

/// One executed plan step from the session engine (docs/16 §4.3 `phase`).
#[derive(Clone, Debug)]
pub struct RunRow {
    pub run: usize,
    /// Phase kind (docs/12 §3.1) or `target_swap`.
    pub kind: String,
    pub phase_index: Option<usize>,
    pub label: String,
    pub target_id: Option<String>,
    pub t_start_us: i64,
    pub t_end_us: Option<i64>,
}

/// Session data that is not in the snapshot: engine runs and pauses.
#[derive(Clone, Debug, Default)]
pub struct Extra {
    pub runs: Vec<RunRow>,
    pub pauses: Vec<(i64, Option<i64>)>,
}

/// Content hashes of the rows written last, per row key.
#[derive(Default)]
pub struct RowCache {
    session: Option<String>,
    rows: BTreeMap<String, u64>,
    /// The shot record, run and source of each shot row written last. The
    /// actor changes a shot with `Arc::make_mut`, and this cache holds the
    /// old record, so a changed shot has a new pointer. The same pointer
    /// gives the same row text, so the writer skips it without a format
    /// (NFR-REL-002, `shot-work-flat` D5).
    shots: BTreeMap<usize, (Arc<ShotView>, usize, String)>,
    /// The JSON text of each shot, made from the record that the cache
    /// holds. The same pointer gives the same text, so a full write
    /// serialises only the changed shots (NFR-REL-002, `shot-work-flat`
    /// task 4.1).
    texts: BTreeMap<usize, (Arc<ShotView>, Arc<str>)>,
    /// The episodes written last, by number. An equal episode gives the
    /// same row text, so the writer skips it without a format.
    episodes: BTreeMap<u64, EpisodeView>,
    /// The shot rows of the session that wait for an episode or sound
    /// event link after the last sync. `None` when the writer does not
    /// know them: the next sync then checks all shot rows of the session.
    unlinked: Option<BTreeSet<usize>>,
    /// The shot rows that the current sync wrote.
    written: Vec<usize>,
    /// The shot rows formatted since the start, for the tests.
    #[cfg(test)]
    pub(crate) shot_formats: usize,
}

impl RowCache {
    /// Starts a sync of `session`: forgets the rows of the last session
    /// when `session` is another one.
    fn enter(&mut self, session: &str) {
        if self.session.as_deref() != Some(session) {
            self.session = Some(session.to_owned());
            self.rows.clear();
            self.shots.clear();
            self.episodes.clear();
            self.unlinked = None;
        }
        self.written.clear();
    }

    fn changed(&mut self, session: &str, key: String, text: &str) -> bool {
        debug_assert_eq!(self.session.as_deref(), Some(session), "sync enters first");
        let mut hasher = DefaultHasher::new();
        text.hash(&mut hasher);
        let hash = hasher.finish();
        self.rows.insert(key, hash) != Some(hash)
    }

    /// Forgets every row (after a failed transaction or a delete).
    pub fn clear(&mut self) {
        self.session = None;
        self.rows.clear();
        self.shots.clear();
        self.texts.clear();
        self.episodes.clear();
        self.unlinked = None;
        self.written.clear();
    }

    /// The number of shot rows that wait for a link, for the tests.
    #[cfg(test)]
    pub(crate) fn unlinked_count(&self) -> usize {
        self.unlinked.as_ref().map_or(usize::MAX, BTreeSet::len)
    }

    /// The JSON text of `shot`: from the cache when the cache holds the
    /// same record (by pointer), else serialised and kept.
    fn shot_text(&mut self, shot: &Arc<ShotView>) -> Result<Arc<str>, String> {
        if let Some((last, text)) = self.texts.get(&shot.number) {
            if Arc::ptr_eq(last, shot) {
                return Ok(Arc::clone(text));
            }
        }
        let text: Arc<str> = self::text(&**shot)?.into();
        self.texts
            .insert(shot.number, (Arc::clone(shot), Arc::clone(&text)));
        Ok(text)
    }

    /// True when the shot row `number` was written last with the same
    /// record (by pointer), run and source.
    fn same_shot(
        &self,
        session: &str,
        number: usize,
        shot: &Arc<ShotView>,
        run: usize,
        source: &str,
    ) -> bool {
        self.session.as_deref() == Some(session)
            && self
                .shots
                .get(&number)
                .is_some_and(|(last, last_run, last_source)| {
                    Arc::ptr_eq(last, shot) && *last_run == run && last_source == source
                })
    }
}

fn error(error: impl std::fmt::Display) -> String {
    error.to_string()
}

fn text(value: &impl serde::Serialize) -> Result<String, String> {
    serde_json::to_string(value).map_err(error)
}

/// The `kind` text of a serde enum (`snake_case`).
fn name(value: &impl serde::Serialize) -> String {
    json!(value).as_str().unwrap_or_default().to_owned()
}

/// ISO-8601 UTC text with milliseconds (docs/16 §4).
pub fn utc_from_unix_ms(ms: u128) -> String {
    let ms = i64::try_from(ms).unwrap_or(i64::MAX);
    let seconds = ms.div_euclid(1000);
    let days = seconds.div_euclid(86_400);
    let rest = seconds.rem_euclid(86_400);
    // Civil date from days since 1970-01-01 (H. Hinnant's algorithm).
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    format!(
        "{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}.{:03}Z",
        rest / 3600,
        rest % 3600 / 60,
        rest % 60,
        ms.rem_euclid(1000)
    )
}

/// The engine run of a shot. Shots stored before `run` existed use the
/// first run of their preset phase.
pub fn shot_run(snapshot: &Snapshot, shot: &ShotView) -> usize {
    shot.run.unwrap_or_else(|| {
        snapshot
            .summary
            .as_ref()
            .and_then(|summary| {
                summary
                    .phases
                    .iter()
                    .find(|phase| phase.phase_index == shot.phase_index)
            })
            .map_or(0, |phase| phase.run)
    })
}

/// `shot.source` (docs/16 §4.3): `audio`, `promoted`, `manual`, plus
/// `simulator` for simulated triggers (docs/21 Q-DATA-6).
fn shot_source(snapshot: &Snapshot, shot: &ShotView) -> String {
    if let Some(source) = &shot.source {
        return source.clone();
    }
    let event = shot
        .sound_event_id
        .and_then(|id| snapshot.sound_events.iter().find(|event| event.id == id));
    match event {
        Some(event) if event.promoted => "promoted".to_owned(),
        Some(event) => source_name(event.source).to_owned(),
        None if snapshot.input_mode == "simulator" => "simulator".to_owned(),
        None => "manual".to_owned(),
    }
}

/// `shot.source` of a decision source.
pub fn source_name(source: SoundSource) -> &'static str {
    match source {
        SoundSource::Simulator => "simulator",
        SoundSource::Camera => "manual",
        SoundSource::Audio => "audio",
    }
}

/// The `session.snapshot_json` text of a full write: the snapshot with an
/// empty shot list (`session-shots-from-rows` design D4, ADR-024). The
/// shot rows hold the shot texts. The row cache keeps the text of each
/// shot of `snapshot` for `upsert_shot`: an unchanged shot (same record by
/// pointer as at the last write) keeps its text, so the work does not grow
/// with the unchanged shots (NFR-REL-002, `shot-work-flat` task 4.1).
pub fn snapshot_json(snapshot: &Snapshot, cache: &mut RowCache) -> Result<String, String> {
    let mut kept = std::mem::take(&mut cache.texts);
    for shot in &snapshot.shots {
        if let Some(entry) = kept
            .remove(&shot.number)
            .filter(|(last, _)| Arc::ptr_eq(last, shot))
        {
            cache.texts.insert(shot.number, entry);
        }
        cache.shot_text(shot)?;
    }
    drop(kept);
    session_text(snapshot)
}

/// The stored text of the session row (ADR-024): the snapshot with an
/// empty shot list. When the shots are not in the order of the read
/// (`shots_in_read_order`), the text keeps the shot list, so the read gives
/// the same list (`session-shots-from-rows` design D2 and D6).
pub fn session_text(snapshot: &Snapshot) -> Result<String, String> {
    if !shots_in_read_order(&snapshot.shots) {
        return text(snapshot);
    }
    text(&Snapshot {
        shots: Vec::new(),
        ..snapshot.clone()
    })
}

/// True when `shots` are in the order in which the read puts the shot
/// rows: by time, then by number. The actor keeps this order (late and
/// promoted shots go in at their time).
pub fn shots_in_read_order(shots: &[Arc<ShotView>]) -> bool {
    shots
        .windows(2)
        .all(|pair| (pair[0].t_us, pair[0].number) < (pair[1].t_us, pair[1].number))
}

/// Writes every normalised row of one session (see the module doc).
pub fn sync(
    transaction: &Transaction<'_>,
    id: &str,
    snapshot: &Snapshot,
    extra: &Extra,
    cache: &mut RowCache,
) -> Result<(), String> {
    cache.enter(id);
    phases(transaction, id, snapshot, extra, cache)?;
    pauses(transaction, id, extra, cache)?;
    series(transaction, id, snapshot, cache)?;
    for shot in &snapshot.shots {
        upsert_shot(transaction, id, snapshot, shot, cache)?;
    }
    for episode in &snapshot.episodes {
        if cache.episodes.get(&episode.id) == Some(episode) {
            continue;
        }
        cache.episodes.insert(episode.id, episode.clone());
        let quality = json!({
            "valid_samples": episode.valid_samples,
            "end_reason": episode.end_reason,
            "preview": episode.preview,
            "shot_numbers": episode.shot_ids.iter().map(|id| id + 1).collect::<Vec<_>>(),
        });
        let quality = text(&quality)?;
        let row = format!("{}|{}|{quality}", episode.t_start_us, episode.t_end_us);
        if !cache.changed(id, format!("episode:{}", episode.id), &row) {
            continue;
        }
        transaction
            .execute(
                "INSERT INTO episode(id,session_id,number,t_start_us,t_end_us,shot_id,kind,stored,quality_json)
                VALUES(?1,?2,?3,?4,?5,(SELECT id FROM shot WHERE session_id=?2 AND number=?6),?7,1,?8)
                ON CONFLICT(session_id,number) DO UPDATE SET t_start_us=excluded.t_start_us,
                t_end_us=excluded.t_end_us,shot_id=excluded.shot_id,kind=excluded.kind,
                quality_json=excluded.quality_json",
                params![
                    uuid::Uuid::now_v7().to_string(),
                    id,
                    episode.id as i64,
                    episode.t_start_us,
                    episode.t_end_us,
                    episode.shot_ids.first().map(|shot| i64::from(*shot) + 1),
                    name(&episode.kind),
                    quality
                ],
            )
            .map_err(error)?;
    }
    for event in &snapshot.sound_events {
        upsert_sound_event(transaction, id, event, cache)?;
    }
    audit(transaction, id, snapshot, cache)?;
    link(transaction, id, cache)?;
    Ok(())
}

/// The shot rows that wait for a link: the shot has an episode or a sound
/// event, and the row does not have its id yet.
const UNLINKED: &str =
    "((episode_id IS NULL AND json_extract(snapshot_json,'$.episode_id') IS NOT NULL)
    OR (sound_event_id IS NULL AND json_extract(snapshot_json,'$.sound_event_id') IS NOT NULL))";

/// Links the shot rows to the rows that are written after the shot: the
/// episode ends after the post-shot window, and the decision is logged
/// after the shot. A row gets a link only once (`coalesce`), and only a
/// write of the shot row changes its `snapshot_json`. So only the rows that
/// waited after the last sync and the rows of this sync can get a link.
/// The writer checks only these rows, not all shot rows of the session
/// (NFR-REL-002, `shot-work-flat` task 4.1). Without a known list (first
/// sync, after a failed write) it checks all shot rows.
fn link(transaction: &Transaction<'_>, id: &str, cache: &mut RowCache) -> Result<(), String> {
    let written = std::mem::take(&mut cache.written);
    let check = cache.unlinked.take().map(|mut unlinked| {
        unlinked.extend(written);
        unlinked
    });
    if check.as_ref().is_some_and(BTreeSet::is_empty) {
        cache.unlinked = check;
        return Ok(());
    }
    let (filter, numbers) = match &check {
        Some(numbers) => (
            " AND number IN (SELECT value FROM json_each(?2))",
            Some(text(numbers)?),
        ),
        None => ("", None),
    };
    let update = format!(
        "UPDATE shot SET
            episode_id=coalesce(episode_id,(SELECT e.id FROM episode e WHERE e.session_id=shot.session_id
                AND e.number=json_extract(shot.snapshot_json,'$.episode_id'))),
            sound_event_id=coalesce(sound_event_id,(SELECT e.id FROM sound_event e WHERE e.session_id=shot.session_id
                AND e.number=json_extract(shot.snapshot_json,'$.sound_event_id')))
        WHERE session_id=?1{filter} AND {UNLINKED}"
    );
    let select = format!("SELECT number FROM shot WHERE session_id=?1{filter} AND {UNLINKED}");
    let mut values: Vec<&dyn rusqlite::ToSql> = vec![&id];
    if let Some(numbers) = &numbers {
        values.push(numbers);
    }
    transaction
        .execute(&update, values.as_slice())
        .map_err(error)?;
    let mut statement = transaction.prepare(&select).map_err(error)?;
    let waiting = statement
        .query_map(values.as_slice(), |row| row.get::<_, i64>(0))
        .map_err(error)?
        .map(|row| row.map(|number| number as usize))
        .collect::<Result<BTreeSet<_>, _>>()
        .map_err(error)?;
    cache.unlinked = Some(waiting);
    Ok(())
}

fn phases(
    transaction: &Transaction<'_>,
    id: &str,
    snapshot: &Snapshot,
    extra: &Extra,
    cache: &mut RowCache,
) -> Result<(), String> {
    let runs = if extra.runs.is_empty() {
        // Without the engine (migration, tests): the runs of the summary.
        snapshot
            .summary
            .iter()
            .flat_map(|summary| &summary.phases)
            .map(|phase| RunRow {
                run: phase.run,
                kind: snapshot
                    .phases
                    .get(phase.phase_index)
                    .and_then(|info| info.kind)
                    .map_or_else(|| "free".to_owned(), |kind| name(&kind)),
                phase_index: Some(phase.phase_index),
                label: phase.label.clone(),
                target_id: None,
                t_start_us: 0,
                t_end_us: None,
            })
            .collect()
    } else {
        extra.runs.clone()
    };
    let have_times = !extra.runs.is_empty();
    for run in runs {
        let params_json = text(&json!({"phase_index": run.phase_index, "label": run.label}))?;
        let row = format!(
            "{}|{:?}|{}|{:?}|{params_json}",
            run.kind, run.target_id, run.t_start_us, run.t_end_us
        );
        if !cache.changed(id, format!("phase:{}", run.run), &row) {
            continue;
        }
        transaction
            .execute(
                "INSERT INTO phase(id,session_id,kind,\"index\",target_id,t_start_us,t_end_us,params_json)
                VALUES(?1,?2,?3,?4,?5,?6,?7,?8) ON CONFLICT(session_id,\"index\") DO UPDATE SET
                kind=excluded.kind,target_id=coalesce(excluded.target_id,target_id),
                t_start_us=coalesce(excluded.t_start_us,t_start_us),t_end_us=coalesce(excluded.t_end_us,t_end_us),
                params_json=excluded.params_json",
                params![
                    uuid::Uuid::now_v7().to_string(),
                    id,
                    run.kind,
                    run.run as i64,
                    run.target_id,
                    have_times.then_some(run.t_start_us),
                    run.t_end_us,
                    params_json
                ],
            )
            .map_err(error)?;
    }
    Ok(())
}

fn pauses(
    transaction: &Transaction<'_>,
    id: &str,
    extra: &Extra,
    cache: &mut RowCache,
) -> Result<(), String> {
    for (start, end) in &extra.pauses {
        if !cache.changed(id, format!("pause:{start}"), &format!("{end:?}")) {
            continue;
        }
        transaction
            .execute(
                "INSERT INTO pause_interval(id,session_id,t_start_us,t_end_us) VALUES(?1,?2,?3,?4)
                ON CONFLICT(session_id,t_start_us) DO UPDATE SET t_end_us=excluded.t_end_us",
                params![uuid::Uuid::now_v7().to_string(), id, start, end],
            )
            .map_err(error)?;
    }
    Ok(())
}

fn series(
    transaction: &Transaction<'_>,
    id: &str,
    snapshot: &Snapshot,
    cache: &mut RowCache,
) -> Result<(), String> {
    let Some(summary) = snapshot.summary.as_ref() else {
        return Ok(());
    };
    // Time span of each series from its shots.
    let mut spans: BTreeMap<(usize, ShotKind, u32), (i64, i64)> = BTreeMap::new();
    for shot in &snapshot.shots {
        let key = (shot_run(snapshot, shot), shot.kind, shot.series_index);
        let span = spans.entry(key).or_insert((shot.t_us, shot.t_us));
        span.0 = span.0.min(shot.t_us);
        span.1 = span.1.max(shot.t_us);
    }
    let mut keep = Vec::new();
    for row in &summary.series {
        let kind = name(&row.kind);
        let span = spans.get(&(row.run, row.kind, row.series_index)).copied();
        let totals = text(&row.totals)?;
        keep.push(format!("{}|{kind}|{}", row.run, row.series_index));
        let content = format!("{:?}|{:?}|{totals}", row.window_index, span);
        if !cache.changed(
            id,
            format!("series:{}:{kind}:{}", row.run, row.series_index),
            &content,
        ) {
            continue;
        }
        transaction
            .execute(
                "INSERT INTO series(id,session_id,phase_id,run,\"index\",kind,window_index,t_start_us,t_end_us,summary_json)
                VALUES(?1,?2,(SELECT id FROM phase WHERE session_id=?2 AND \"index\"=?3),?3,?4,?5,?6,?7,?8,?9)
                ON CONFLICT(session_id,run,kind,\"index\") DO UPDATE SET phase_id=excluded.phase_id,
                window_index=excluded.window_index,t_start_us=excluded.t_start_us,
                t_end_us=excluded.t_end_us,summary_json=excluded.summary_json",
                params![
                    uuid::Uuid::now_v7().to_string(),
                    id,
                    row.run as i64,
                    row.series_index,
                    kind,
                    row.window_index,
                    span.map(|s| s.0),
                    span.map(|s| s.1),
                    totals
                ],
            )
            .map_err(error)?;
    }
    // A series without shots left (undo) is no longer derived.
    let stored: Vec<(String, String)> = transaction
        .prepare("SELECT id,run||'|'||kind||'|'||\"index\" FROM series WHERE session_id=?1")
        .map_err(error)?
        .query_map([id], |row| Ok((row.get(0)?, row.get(1)?)))
        .map_err(error)?
        .collect::<Result<_, _>>()
        .map_err(error)?;
    for (row_id, key) in stored {
        if !keep.contains(&key) {
            transaction
                .execute("DELETE FROM series WHERE id=?1", [&row_id])
                .map_err(error)?;
            cache
                .rows
                .remove(&format!("series:{}", key.replacen('|', ":", 2)));
        }
    }
    Ok(())
}

fn upsert_shot(
    transaction: &Transaction<'_>,
    id: &str,
    snapshot: &Snapshot,
    shot: &Arc<ShotView>,
    cache: &mut RowCache,
) -> Result<(), String> {
    let run = shot_run(snapshot, shot);
    let source = shot_source(snapshot, shot);
    let number = shot.number;
    if cache.same_shot(id, number, shot, run, &source) {
        return Ok(());
    }
    #[cfg(test)]
    {
        cache.shot_formats += 1;
    }
    let json = cache.shot_text(shot)?;
    let changed = cache.changed(
        id,
        format!("shot:{}", shot.number),
        &format!("{run}|{source}|{json}"),
    );
    cache
        .shots
        .insert(number, (Arc::clone(shot), run, source.clone()));
    if !changed {
        return Ok(());
    }
    cache.written.push(number);
    let event = shot.sound_event_id.and_then(|event_id| {
        snapshot
            .sound_events
            .iter()
            .find(|event| event.id == event_id)
    });
    // The session state keeps only the last sound events, so a later write
    // of an older shot does not have its event. An unknown value does not
    // replace the stored one.
    let onset = shot
        .t_onset_us
        .or_else(|| event.and_then(|event| event.t_onset_us));
    let av_offset = shot
        .av_offset_us
        .or_else(|| event.and_then(|event| event.av_offset_us));
    // docs/16 §4.3 `interp_json` (FR-SHOT-008, docs/09 §7 step 5).
    let interp = text(&json!({
        "pos_approx": shot.pos_approx,
        "timing_approx": shot.timing_approx,
        "seq_a": shot.interp.map(|interp| interp.seq_a),
        "seq_b": shot.interp.map(|interp| interp.seq_b),
        "weight": shot.interp.map(|interp| interp.weight),
    }))?;
    let kind = name(&shot.kind);
    let shot_id: String = transaction
        .query_row(
            &format!(
                "INSERT INTO shot(id,session_id,series_id,number,number_in_series,display_number,kind,status,
                    out_of_window,target_id,source,t_shot_us,t_onset_us,av_offset_us,interp_json,x_mm,y_mm,
                    score_int,score_tenths,counted_tenths,counted_int,inner_ten,ring,direction_deg,dist_mm,
                    created_utc,episode_start_us,snapshot_json,fire_mode)
                VALUES(?1,?2,(SELECT id FROM series WHERE session_id=?2 AND run=?3 AND kind=?7 AND \"index\"=?4),
                    ?5,?6,?8,?7,?9,?10,?11,?12,?13,COALESCE(?14,?13),COALESCE(?15,0),?16,?17,?18,?19,?20,?21,?22,?23,?24,?25,?26,{NOW_UTC},?27,?28,?29)
                ON CONFLICT(session_id,number) DO UPDATE SET series_id=excluded.series_id,
                    number_in_series=excluded.number_in_series,display_number=excluded.display_number,
                    kind=excluded.kind,status=excluded.status,out_of_window=excluded.out_of_window,
                    target_id=excluded.target_id,source=excluded.source,t_shot_us=excluded.t_shot_us,
                    t_onset_us=COALESCE(?14,t_onset_us),
                    av_offset_us=COALESCE(?15,av_offset_us),
                    interp_json=excluded.interp_json,x_mm=excluded.x_mm,y_mm=excluded.y_mm,
                    score_int=excluded.score_int,score_tenths=excluded.score_tenths,
                    counted_tenths=excluded.counted_tenths,counted_int=excluded.counted_int,
                    inner_ten=excluded.inner_ten,ring=excluded.ring,direction_deg=excluded.direction_deg,
                    dist_mm=excluded.dist_mm,snapshot_json=excluded.snapshot_json,
                    fire_mode=excluded.fire_mode
                RETURNING id"
            ),
            params![
                uuid::Uuid::now_v7().to_string(),
                id,
                run as i64,
                shot.series_index,
                shot.number as i64,
                shot.number_in_series,
                kind,
                shot.display_number,
                name(&shot.status),
                shot.out_of_window,
                if shot.target_id.is_empty() { snapshot.target_id.as_str() } else { shot.target_id.as_str() },
                source,
                shot.t_us,
                onset,
                av_offset,
                interp,
                shot.x_mm,
                shot.y_mm,
                shot.score_int,
                shot.score_tenths,
                shot.counted_tenths,
                shot.counted_int,
                shot.inner_ten,
                shot.score_int,
                oosst_core::geometry::direction_deg(shot.x_mm, shot.y_mm),
                libm::hypot(shot.x_mm, shot.y_mm),
                shot.episode_start_us,
                &*json,
                shot.fire_mode.map(oosst_core::audio::FireMode::as_str)
            ],
            |row| row.get(0),
        )
        .map_err(error)?;
    transaction
        .execute("DELETE FROM shot_metric WHERE shot_id=?1", [&shot_id])
        .map_err(error)?;
    if let Some(Value::Object(metrics)) = &shot.metrics {
        let computed_with = metrics
            .get("computed_with")
            .and_then(Value::as_str)
            .unwrap_or(oosst_core::VERSION);
        let mut insert = transaction
            .prepare_cached(
                "INSERT INTO shot_metric(shot_id,key,value,computed_with) VALUES(?1,?2,?3,?4)",
            )
            .map_err(error)?;
        for (key, value) in metrics {
            if let Some(value) = value.as_f64().filter(|v| v.is_finite()) {
                insert
                    .execute(params![shot_id, key, value, computed_with])
                    .map_err(error)?;
            }
        }
    }
    Ok(())
}

fn upsert_sound_event(
    transaction: &Transaction<'_>,
    id: &str,
    event: &SoundEventView,
    cache: &mut RowCache,
) -> Result<(), String> {
    let detail = json!({
        "t_us": event.t_us,
        "source": event.source,
        "message": event.message,
        "x_mm": event.x_mm,
        "y_mm": event.y_mm,
        "pos_approx": event.pos_approx,
        "promoted": event.promoted,
        "candidate_id": event.candidate_id,
        "shot_number": event.shot_id.map(|shot| shot + 1),
        "fire_kind": event.fire_kind,
        "fire_mode": event.fire_mode,
        "similarity_dry": event.similarity_dry,
        "similarity_live": event.similarity_live,
    });
    let detail = text(&detail)?;
    // FR-SHOT-010: `features_json` also keeps the envelope window. The
    // session state has no envelopes, so a recovered session has none in
    // memory: the update then keeps the stored envelope.
    let mut features = event.features.clone().unwrap_or_else(|| json!({}));
    if let (Some(envelope), Some(map)) = (&event.envelope, features.as_object_mut()) {
        map.insert("envelope".to_owned(), json!(envelope));
    }
    let features = text(&features)?;
    let row = format!(
        "{detail}|{features}|{:?}|{:?}",
        event.similarity, event.reason
    );
    if !cache.changed(id, format!("sound:{}", event.id), &row) {
        return Ok(());
    }
    transaction
        .execute(
            "INSERT INTO sound_event(id,session_id,number,t_onset_us,features_json,similarity,decision,reason,
                shot_id,snippet_attachment_id,detail_json)
            VALUES(?1,?2,?3,?4,?5,?6,?7,?8,(SELECT id FROM shot WHERE session_id=?2 AND number=?9),NULL,?10)
            ON CONFLICT(session_id,number) DO UPDATE SET features_json=CASE
                    WHEN json_type(excluded.features_json,'$.envelope') IS NULL
                        AND json_type(sound_event.features_json,'$.envelope') IS NOT NULL
                    THEN json_set(excluded.features_json,'$.envelope',
                        json(json_extract(sound_event.features_json,'$.envelope')))
                    ELSE excluded.features_json END,
                similarity=excluded.similarity,decision=excluded.decision,reason=excluded.reason,
                shot_id=excluded.shot_id,
                detail_json=excluded.detail_json",
            params![
                uuid::Uuid::now_v7().to_string(),
                id,
                event.id as i64,
                event.t_onset_us.unwrap_or(event.t_us),
                features,
                event.similarity,
                if event.accepted { "accepted" } else { "rejected" },
                event.reason,
                event.shot_id.map(|shot| i64::from(shot) + 1),
                detail
            ],
        )
        .map_err(error)?;
    Ok(())
}

fn audit(
    transaction: &Transaction<'_>,
    id: &str,
    snapshot: &Snapshot,
    cache: &mut RowCache,
) -> Result<(), String> {
    let entries = snapshot
        .audit
        .iter()
        .enumerate()
        .map(|(index, entry)| {
            (
                format!("audit:{index}"),
                name(&entry.action),
                entry.applied_unix_ms,
                json!({"shot_number": entry.shot_id + 1, "t_us": entry.t_us}),
            )
        })
        .chain(
            snapshot
                .corrections
                .iter()
                .enumerate()
                .map(|(index, correction)| {
                    (
                        format!("correction:{index}"),
                        "recalibrate".to_owned(),
                        correction.applied_unix_ms,
                        json!(correction),
                    )
                }),
        );
    for (reference, action, applied_ms, payload) in entries {
        let payload = text(&payload)?;
        if !cache.changed(id, reference.clone(), &format!("{action}|{payload}")) {
            continue;
        }
        transaction
            .execute(
                "INSERT INTO audit_entry(id,session_id,ref,created_utc,actor,action,payload_json)
                VALUES(?1,?2,?3,?4,'station',?5,?6) ON CONFLICT(session_id,ref) DO UPDATE SET
                action=excluded.action,payload_json=excluded.payload_json",
                params![
                    uuid::Uuid::now_v7().to_string(),
                    id,
                    reference,
                    utc_from_unix_ms(applied_ms),
                    action,
                    payload
                ],
            )
            .map_err(error)?;
    }
    Ok(())
}

/// Stores one audio snippet as an `attachment` (docs/16 §4.4) and links it
/// to its sound event. Returns the attachment id.
pub fn insert_snippet(
    transaction: &Transaction<'_>,
    id: &str,
    snippet: &super::SnippetAttachment,
) -> Result<String, String> {
    let attachment = uuid::Uuid::now_v7().to_string();
    let meta = text(&json!({
        "candidate_id": snippet.candidate_id,
        "sound_event": snippet.sound_event,
        "accepted": snippet.accepted,
        "rate_hz": snippet.rate,
        "samples": snippet.pcm.len(),
        "window_ms": [-200, 400],
    }))?;
    transaction
        .execute(
            "INSERT INTO attachment(id,session_id,kind,t_us,mime,meta_json,data)
            VALUES(?1,?2,'audio_snippet',?3,'audio/wav',?4,?5)",
            params![
                attachment,
                id,
                snippet.t_us,
                meta,
                crate::audio::wav_pcm16(snippet.rate, &snippet.pcm)
            ],
        )
        .map_err(error)?;
    transaction
        .execute(
            "UPDATE sound_event SET snippet_attachment_id=?1 WHERE session_id=?2 AND number=?3",
            params![attachment, id, snippet.sound_event as i64],
        )
        .map_err(error)?;
    Ok(attachment)
}

#[cfg(test)]
mod tests {
    #[test]
    fn audit_times_are_iso_utc() {
        assert_eq!(super::utc_from_unix_ms(0), "1970-01-01T00:00:00.000Z");
        assert_eq!(
            super::utc_from_unix_ms(1_793_712_345_678),
            "2026-11-03T13:25:45.678Z"
        );
    }
}
