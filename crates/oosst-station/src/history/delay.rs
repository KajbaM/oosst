//! The shot delay of a stored session after the fact (FR-PAR-014, docs/09
//! §6.1): `t_shot = t_onset + av_offset_us + shot_delay_us`. Each audio
//! shot moves by the change of the delay of its fire kind and gets its
//! position from the stored samples at the new time; the recompute job
//! rescores the shots and derives the totals and metrics again, with the
//! audit entries.

use super::{aim, correction, error, exclusion, read_points, recompute};
use crate::session_actor::view::ShotDelays;
use oosst_core::audio::FireKind;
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

/// The delays that the stored session used: its stored override (one
/// value for both fire kinds in a session stored before the shot labels),
/// else the stored `shot.delay_us` of each fire kind, else 0.
pub(super) fn stored_delays(
    connection: &Connection,
    id: &str,
    snapshot: &crate::Snapshot,
) -> ShotDelays {
    if let Some(delays) = snapshot.stored_shot_delays() {
        return delays;
    }
    super::stored_session_settings(connection, id)
        .ok()
        .flatten()
        .map(|settings| ShotDelays {
            dry: i64::from(settings.shot.delay_us.dry),
            live: i64::from(settings.shot.delay_us.live),
        })
        .unwrap_or_default()
}

/// Applies the delay `delay_us` to the audio shots of the fire kind
/// `fire_kind`, or to all audio shots, of the stored session `id`. A shot
/// without a fire mode in a session without one counts as live. Returns
/// `{delay_us, fire_kind, moved, skipped, recompute}`; the shots of the
/// other fire kind are not in the answer.
pub(super) fn run(
    connection: &mut Connection,
    id: &str,
    delay_us: i64,
    fire_kind: Option<FireKind>,
) -> Result<Value, String> {
    if let Some(message) = delay_error(delay_us) {
        return Err(message);
    }
    let transaction = connection.transaction().map_err(error)?;
    let (mut snapshot, _) = correction::ended_session(&transaction, id)?;
    let stored = stored_delays(&transaction, id, &snapshot);
    let correct_recoil = super::stored_session_settings(&transaction, id)?
        .is_some_and(|settings| settings.trace.recoil_correction);
    let samples = aim::SampleReader::new(&transaction, id)?;
    let (mut moved, mut skipped) = (Vec::new(), Vec::new());
    for index in 0..snapshot.shots.len() {
        let view = snapshot.shots[index].clone();
        let kind = snapshot.shot_fire_kind(&view);
        if fire_kind.is_some_and(|scope| scope != kind) {
            continue;
        }
        if view.source.as_deref() != Some("audio") {
            skipped.push(view.number);
            continue;
        }
        // Each shot has its own old delay: a shot that an earlier change
        // skipped does not have the stored delay of the session.
        let used = view.used_delay_us().unwrap_or_else(|| stored.get(kind));
        let t_us = view.t_us + delay_us - used;
        if view.t_onset_us.is_none() {
            Arc::make_mut(&mut snapshot.shots[index]).delay_us = Some(used);
        }
        if t_us == view.t_us {
            continue;
        }
        let points = read_points(&samples, &view)?;
        match oosst_core::live::position_at(&points, t_us, correct_recoil && kind == FireKind::Live)
        {
            Some((x_mm, y_mm)) => {
                let shot = Arc::make_mut(&mut snapshot.shots[index]);
                shot.t_us = t_us;
                shot.x_mm = x_mm;
                shot.y_mm = y_mm;
                shot.delay_us = shot.delay_us.map(|_| delay_us);
                moved.push(view.number);
            }
            None => skipped.push(view.number),
        }
    }
    let mut delays = stored;
    match fire_kind {
        Some(kind) => delays.set(kind, delay_us),
        None => {
            delays = ShotDelays {
                dry: delay_us,
                live: delay_us,
            }
        }
    }
    snapshot.shot_delays_us = Some(delays);
    exclusion::save(&transaction, id, &mut snapshot)?;
    let recompute =
        recompute::rederive(&transaction, id, correction::stored_control_ms(&snapshot))?;
    transaction.commit().map_err(error)?;
    moved.sort_unstable();
    skipped.sort_unstable();
    Ok(json!({
        "delay_us": delay_us, "fire_kind": fire_kind, "moved": moved, "skipped": skipped,
        "recompute": recompute
    }))
}
