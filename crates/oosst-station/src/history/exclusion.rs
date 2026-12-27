//! Exclude a shot of a stored session from statistics, or include it again
//! (FR-SES-005; docs/12 §1, docs/17 §4.4). The history writer applies it in
//! one transaction. The session actor owns an active session (A5), so the
//! writer refuses a session that is not ended or recovered.
//!
//! The core decides the status change and the counted values. The writer
//! adds the audit entry and derives the summary and the rows again.

use super::{correction, error, recompute, rows, schema::NOW_UTC};
use crate::session_actor::view::{unix_ms, AuditRecord};
use oosst_core::{
    session::{resummarize, Phase},
    settings::OutOfWindowPolicy,
};
use rusqlite::{params, Connection, OptionalExtension, Transaction};
use serde::Deserialize;
use serde_json::{json, Value};
use std::sync::Arc;

/// `POST /api/v1/sessions/{id}/exclude-shot` (docs/17 §4.4).
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ShotExclusion {
    /// The shot (`ShotView::number`, the record number).
    pub shot_number: usize,
    /// `true` excludes the shot, `false` includes it again.
    pub excluded: bool,
}

/// The stored session settings and mode preset of a session (docs/12 §3.1).
pub(super) struct StoredPreset {
    settings: Option<Value>,
    pub(super) preset: Option<Value>,
}

impl StoredPreset {
    /// A database error is an error: with the default policy, a rescore
    /// would count shots in a different way without a message.
    pub(super) fn read(transaction: &Transaction<'_>, id: &str) -> Result<Self, String> {
        let stored: Option<(Option<String>, Option<String>)> = transaction
            .query_row(
                "SELECT settings_json,mode_preset_json FROM session WHERE id=?1",
                [id],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .optional()
            .map_err(error)?;
        let (settings, preset) = stored.unwrap_or_default();
        let parse = |text: Option<String>| serde_json::from_str(text.as_deref()?).ok();
        Ok(Self {
            settings: parse(settings),
            preset: parse(preset),
        })
    }

    /// The mode preset only, to show a session. A preset that cannot be
    /// read must not stop the user from opening the session.
    pub(super) fn for_display(connection: &Connection, id: &str) -> Self {
        let text = connection.query_row(
            "SELECT mode_preset_json FROM session WHERE id=?1",
            [id],
            |row| row.get::<_, Option<String>>(0),
        );
        let preset = text.unwrap_or_else(|problem| {
            tracing::warn!(session = id, %problem, "mode preset not read");
            None
        });
        Self {
            settings: None,
            preset: preset.and_then(|text| serde_json::from_str(&text).ok()),
        }
    }

    /// The out-of-window policy of the phase `phase_index`: the session
    /// setting, else the preset, else the default.
    pub(super) fn policy(&self, phase_index: usize) -> OutOfWindowPolicy {
        self.stored_policy(phase_index).unwrap_or_default()
    }

    /// As [`Self::policy`], but `None` when the session has no stored
    /// policy for the phase.
    pub(super) fn stored_policy(&self, phase_index: usize) -> Option<OutOfWindowPolicy> {
        let read = |value: Option<&Value>, pointer: &str| {
            serde_json::from_value::<OutOfWindowPolicy>(value?.pointer(pointer)?.clone()).ok()
        };
        read(self.settings.as_ref(), "/session/out_of_window_policy").or_else(|| {
            read(
                self.preset.as_ref(),
                &format!("/phases/{phase_index}/out_of_window_policy"),
            )
        })
    }

    /// The series size of the phase `phase_index`; 0 gives one series.
    pub(super) fn series_size(&self, phase_index: usize) -> u32 {
        self.preset
            .as_ref()
            .and_then(|preset| preset.pointer(&format!("/phases/{phase_index}/series_size")))
            .and_then(Value::as_u64)
            .and_then(|size| u32::try_from(size).ok())
            .unwrap_or(0)
    }

    /// The shots of a full series for a shot in the phase `phase_index` and
    /// the window `window_index`.
    pub(super) fn full_series(&self, phase_index: usize, window_index: Option<u32>) -> Option<u32> {
        let phase = self
            .preset
            .as_ref()?
            .pointer(&format!("/phases/{phase_index}"))?;
        match Phase::deserialize(phase) {
            Ok(phase) => phase.full_series(window_index),
            // A phase of an older preset: only its series size is known.
            Err(_) => Some(self.series_size(phase_index)).filter(|&size| size > 0),
        }
    }
}

/// Applies `request` to the stored session `id`. Returns `{session_id,
/// shot_number, status}`.
pub(super) fn run(
    connection: &mut Connection,
    id: &str,
    request: &ShotExclusion,
) -> Result<Value, String> {
    let transaction = connection.transaction().map_err(error)?;
    let (mut snapshot, faces) = correction::ended_session(&transaction, id).map_err(|message| {
        if message.starts_with("Session is active") {
            "Session is active: exclude the shot in Live".to_owned()
        } else {
            message
        }
    })?;
    let index = snapshot
        .shots
        .iter()
        .position(|shot| shot.number == request.shot_number)
        .ok_or_else(|| format!("Shot {} not found", request.shot_number))?;
    let policy = StoredPreset::read(&transaction, id)?.policy(snapshot.shots[index].phase_index);
    let run = rows::shot_run(&snapshot, &snapshot.shots[index]);
    let mut shot = recompute::core_shot(&snapshot.shots[index], run);
    let action = shot
        .set_excluded(request.excluded)
        .map_err(|e| format!("Invalid shot change: {e}"))?;
    let view = Arc::make_mut(&mut snapshot.shots[index]);
    view.status = shot.status;
    (view.counted_int, view.counted_tenths) = shot.counted_values(policy);
    snapshot.audit.push(AuditRecord {
        action,
        shot_id: view.id,
        t_us: snapshot.now_us.max(snapshot.elapsed_us),
        applied_unix_ms: unix_ms(),
    });
    recompute::refresh_metrics(&transaction, id, &mut snapshot, &faces)?;
    save(&transaction, id, &mut snapshot)?;
    transaction.commit().map_err(error)?;
    Ok(json!({
        "session_id": id,
        "shot_number": request.shot_number,
        "status": shot.status,
    }))
}

/// Derives the summary of the changed `snapshot` again from its shots and
/// writes the session, the summary and the rows in `transaction`.
pub(super) fn save(
    transaction: &Transaction<'_>,
    id: &str,
    snapshot: &mut crate::Snapshot,
) -> Result<(), String> {
    let core_shots: Vec<_> = snapshot
        .shots
        .iter()
        .map(|view| recompute::core_shot(view, rows::shot_run(snapshot, view)))
        .collect();
    if let Some(summary) = snapshot.summary.as_ref() {
        snapshot.summary = Some(resummarize(summary, &core_shots));
    }
    let summary = snapshot
        .summary
        .as_ref()
        .map(serde_json::to_string)
        .transpose()
        .map_err(error)?;
    transaction
        .execute(
            &format!(
                "UPDATE session SET snapshot_json=?2,summary_json=?3,updated_utc={NOW_UTC}
                WHERE id=?1"
            ),
            params![id, super::stored::text(snapshot)?, summary],
        )
        .map_err(error)?;
    rows::sync(
        transaction,
        id,
        snapshot,
        &rows::Extra::default(),
        &mut rows::RowCache::default(),
    )?;
    Ok(())
}
