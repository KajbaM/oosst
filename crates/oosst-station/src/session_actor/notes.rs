//! Annotations of the session that the actor holds (FR-COACH-005;
//! docs/16 §4.3, docs/17 §3.9). The actor stores each change through the
//! history writer and sends it on the `notes` channel to every client
//! (A5). The `annotation.*` commands and the `/annotations` routes of the
//! session that the actor holds come here.

use super::{commit_history, Actor, CommandError, Saved};
use crate::history::{
    annotations::{AnnotationChange, ShotRef},
    HistoryWriter,
};
use serde_json::Value;

/// The rejection code of a refused annotation write (docs/17 §3.7).
pub fn writer_error(message: String) -> CommandError {
    let code = if message.contains("not found") {
        "not_found"
    } else if message.contains("discarded") {
        "invalid_state"
    } else if message.starts_with("Invalid") {
        "invalid_args"
    } else {
        "storage_error"
    };
    CommandError::new(code, message)
}

impl Actor {
    /// True when the actor holds a session that is not discarded: the
    /// session `id`, or any session for `None`.
    fn holds(&self, id: Option<&str>) -> bool {
        let held = self.snapshot.session_id.as_deref();
        held.is_some()
            && id.is_none_or(|id| held == Some(id))
            && self.snapshot.status != "discarded"
    }
}

/// Runs one annotation change. `session_id: None` is the session that the
/// actor holds. Returns `None` when the actor does not hold `session_id`:
/// the caller then uses the history writer. A new note without a shot and
/// without a time of the held session gets the current session time.
pub(super) async fn annotate(
    actor: &mut Actor,
    writer: Option<&HistoryWriter>,
    saved: &mut Saved,
    session_id: Option<String>,
    mut change: AnnotationChange,
) -> Option<Result<Value, CommandError>> {
    if !actor.holds(session_id.as_deref()) {
        return session_id
            .is_none()
            .then(|| Err(CommandError::state("No session is active")));
    }
    let id = actor.snapshot.session_id.clone()?;
    if let AnnotationChange::Add(new) = &mut change {
        match new.shot {
            Some(ShotRef::Live(shot_id)) => {
                let Some(shot) = actor.snapshot.shots.iter().find(|shot| shot.id == shot_id) else {
                    return Some(Err(CommandError::new(
                        "not_found",
                        format!("Shot {shot_id} not found"),
                    )));
                };
                new.shot = Some(ShotRef::Number(
                    u32::try_from(shot.number).unwrap_or(u32::MAX),
                ));
            }
            None if session_id.is_none() && new.t_us.is_none() => {
                actor.refresh_clock();
                new.t_us = Some(actor.clock_us.max(0));
            }
            _ => {}
        }
    }
    let Some(writer) = writer else {
        return Some(Err(CommandError::new(
            "unavailable",
            "The history library is not open",
        )));
    };
    // The shot rows of the held session must be stored first.
    if let Err(message) = commit_history(actor, Some(writer), saved).await {
        return Some(Err(CommandError::new("storage_error", message)));
    }
    let kind = change.kind();
    let result = writer.annotate(id, change).await.map_err(writer_error);
    if let Ok(data) = &result {
        let t_us = actor.clock_us;
        actor.emit(kind, "notes", t_us, data.clone());
    }
    Some(result)
}
