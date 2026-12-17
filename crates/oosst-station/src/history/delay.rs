//! The shot delay of a stored session after the fact (FR-PAR-014, docs/09
//! §6.1): `t_shot = t_onset + av_offset_us + shot_delay_us`. Each audio
//! shot moves by the change of the delay and gets its position from the
//! stored samples at the new time; the recompute job rescores the shots and
//! derives the totals and metrics again, with the audit entries.

use super::{correction, error, exclusion, read_points, recompute};
use rusqlite::Connection;
use serde_json::{json, Value};
use std::sync::Arc;

/// The range of `shot.delay_us` (appendix A).
const DELAY_LIMIT_US: i64 = 20_000;

/// The reason a delay is not valid, or `None`.
pub fn delay_error(delay_us: i64) -> Option<String> {
    (!(-DELAY_LIMIT_US..=DELAY_LIMIT_US).contains(&delay_us))
        .then(|| format!("The shot delay must be −{DELAY_LIMIT_US} to {DELAY_LIMIT_US} µs"))
}

/// The delay that the stored session used: its stored override, else the
/// stored `shot.delay_us` of its fire mode, else 0.
fn stored_delay(connection: &Connection, id: &str, snapshot: &crate::Snapshot) -> i64 {
    if let Some(delay) = snapshot.shot_delay_us {
        return delay;
    }
    let settings: Option<oosst_core::settings::Settings> = connection
        .query_row(
            "SELECT settings_json FROM session WHERE id=?1",
            [id],
            |row| row.get::<_, Option<String>>(0),
        )
        .ok()
        .flatten()
        .and_then(|text| crate::app_settings::stored_settings("session settings", &text));
    // A `mixed` session has a delay for each fire kind; this route moves
    // all audio shots, so it starts from the live delay.
    match (settings, snapshot.fire_mode) {
        (Some(settings), Some(mode)) => mode
            .single()
            .map_or(i64::from(settings.shot.delay_us.live), |mode| {
                mode.delay_us(&settings)
            }),
        _ => 0,
    }
}

/// Applies the delay `delay_us` to the stored session `id`. Returns
/// `{delay_us, moved, skipped, recompute}`.
pub(super) fn run(connection: &mut Connection, id: &str, delay_us: i64) -> Result<Value, String> {
    if let Some(message) = delay_error(delay_us) {
        return Err(message);
    }
    let transaction = connection.transaction().map_err(error)?;
    let (mut snapshot, _) = correction::ended_session(&transaction, id)?;
    let delta = delay_us - stored_delay(&transaction, id, &snapshot);
    let (mut moved, mut skipped) = (Vec::new(), Vec::new());
    for index in 0..snapshot.shots.len() {
        let view = snapshot.shots[index].clone();
        if view.source.as_deref() != Some("audio") {
            skipped.push(view.number);
            continue;
        }
        if delta == 0 {
            continue;
        }
        let t_us = view.t_us + delta;
        let points = read_points(&transaction, id, &view)?;
        match oosst_core::live::position_at(&points, t_us) {
            Some((x_mm, y_mm)) => {
                let shot = Arc::make_mut(&mut snapshot.shots[index]);
                shot.t_us = t_us;
                shot.x_mm = x_mm;
                shot.y_mm = y_mm;
                moved.push(view.number);
            }
            None => skipped.push(view.number),
        }
    }
    snapshot.shot_delay_us = Some(delay_us);
    exclusion::save(&transaction, id, &mut snapshot)?;
    let recompute =
        recompute::rederive(&transaction, id, correction::stored_control_ms(&snapshot))?;
    transaction.commit().map_err(error)?;
    moved.sort_unstable();
    skipped.sort_unstable();
    Ok(json!({"delay_us": delay_us, "moved": moved, "skipped": skipped, "recompute": recompute}))
}
