//! Change the kind of a shot of a stored session (FR-SES-011; docs/12 §4,
//! docs/17 §4.4). The history writer applies it in one transaction. The
//! session actor owns an active session (A5), so the writer refuses a
//! session that is not ended or recovered.
//!
//! The core numbers the shots again (`renumber_shots`) and derives the
//! summary. The writer adds the `change_kind` audit entry and writes the
//! session, the summary and the rows.

use super::{correction, error, exclusion, recompute, rows};
use crate::session_actor::view::{unix_ms, AuditRecord};
use oosst_core::session::{renumber_shots, AuditAction, NumberingRule, ShotKind};
use rusqlite::Connection;
use serde::Deserialize;
use serde_json::{json, Value};
use std::sync::Arc;

/// `POST /api/v1/sessions/{id}/set-kind` (docs/17 §4.4).
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ShotKindChange {
    /// The shot (`ShotView::number`, the record number).
    pub shot_number: usize,
    /// The new kind.
    pub kind: ShotKind,
}

/// Applies `request` to the stored session `id`. Returns `{session_id,
/// shot_number, kind}`.
pub(super) fn run(
    connection: &mut Connection,
    id: &str,
    request: &ShotKindChange,
) -> Result<Value, String> {
    let transaction = connection.transaction().map_err(error)?;
    let (mut snapshot, faces) = correction::ended_session(&transaction, id).map_err(|message| {
        if message.starts_with("Session is active") {
            "Session is active: change the kind with shot.set_kind".to_owned()
        } else {
            message
        }
    })?;
    let index = snapshot
        .shots
        .iter()
        .position(|shot| shot.number == request.shot_number)
        .ok_or_else(|| format!("Shot {} not found", request.shot_number))?;
    let preset = exclusion::StoredPreset::read(&transaction, id)?;
    if preset.preset.is_none() {
        // Without the series sizes, a new numbering can change the series.
        return Err("Session has no stored preset: the kind cannot change".to_owned());
    }
    let mut shots: Vec<_> = snapshot
        .shots
        .iter()
        .map(|view| recompute::core_shot(view, rows::shot_run(&snapshot, view)))
        .collect();
    let rules: Vec<NumberingRule> = shots
        .iter()
        .map(|shot| NumberingRule {
            capacity: None,
            quota: None,
            series_size: preset.series_size(shot.phase_index),
            policy: preset.policy(shot.phase_index),
        })
        .collect();
    shots[index].kind = request.kind;
    renumber_shots(&mut shots, &rules);
    for (view, shot) in snapshot.shots.iter_mut().map(Arc::make_mut).zip(&shots) {
        view.kind = shot.kind;
        view.display_number = shot.number;
        view.series_index = shot.series_index;
        view.number_in_series = shot.number_in_series;
        view.counted_int = shot.counted_int;
        view.counted_tenths = shot.counted_tenths;
    }
    snapshot.audit.push(AuditRecord {
        action: AuditAction::ChangeKind,
        shot_id: snapshot.shots[index].id,
        t_us: snapshot.now_us.max(snapshot.elapsed_us),
        applied_unix_ms: unix_ms(),
    });
    recompute::refresh_metrics(&transaction, id, &mut snapshot, &faces)?;
    exclusion::save(&transaction, id, &mut snapshot)?;
    transaction.commit().map_err(error)?;
    Ok(json!({
        "session_id": id,
        "shot_number": request.shot_number,
        "kind": request.kind,
    }))
}
