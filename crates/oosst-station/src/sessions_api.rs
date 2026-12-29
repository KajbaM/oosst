//! Stored-session REST handlers (docs/17 §4.5–§4.7; FR-DATA-001,
//! FR-DATA-003, FR-DATA-007, FR-SHOT-009). Reads use read-only
//! connections; the recompute job runs on the history writer thread.
//!
//! - `GET /api/v1/sessions?shooter_id=&discipline_id=&target_id=&from=&to=&q=&limit=&cursor=`
//! - `GET /api/v1/sessions/{id}` (metadata, summary and row counts)
//! - `PATCH /api/v1/sessions/{id}` `{title?, notes?, tags?, conditions?}`
//!   (FR-SES-008)
//! - `GET /api/v1/sessions/{id}/shots?include_deleted=`, `/series`,
//!   `/phases`, `/episodes`, `/sound-events`, `/audit`, `/streams`
//! - `GET /api/v1/sessions/{id}/streams/{stream_id}/chunks?t_from_us=&t_to_us=`
//! - `GET /api/v1/sessions/{id}/attachments/{aid}`
//! - `POST /api/v1/sessions/{id}/recompute` `{params: {control_time_ms}}`
//! - `POST /api/v1/sessions/{id}/correct-shot` `{shot_number, x_mm, y_mm, scope}`
//! - `POST /api/v1/sessions/{id}/recalibrate` `{shot_number?, scope, change | version_id}`
//! - `POST /api/v1/sessions/{id}/set-kind` `{shot_number, kind}` (FR-SES-011)
//! - `DELETE /api/v1/history/sessions/{id}`, `POST …/{id}/restore` (FR-REP-008)
//!
//! The session actor runs the jobs on the ended session that it holds and
//! reloads it (A5). The history writer runs the jobs on other sessions.

use crate::access::Role;
use crate::history::metadata::{MetaUpdate, SessionShooterName};
use crate::history::{
    correction::ShotCorrection, exclusion::ShotExclusion, kind::ShotKindChange, query::Rows,
    query::SessionFilter, recalibration::Recalibration, HistoryStore,
};
use crate::json_body::JsonOrDefault;
use crate::session_actor::{Command, StoredJob};
use crate::AppState;
use axum::{
    extract::{Path, Query, State},
    http::{header, HeaderValue, StatusCode},
    response::{IntoResponse, Response},
    Extension, Json,
};
use oosst_core::session::SessionMetaPatch;
use oosst_core::stream::StreamKind;
use serde::Deserialize;
use serde_json::Value;
use std::{sync::Arc, time::Duration};

type ApiError = (StatusCode, String);

fn store(state: &AppState) -> Result<Arc<HistoryStore>, ApiError> {
    state.history.clone().ok_or((
        StatusCode::SERVICE_UNAVAILABLE,
        "History unavailable".to_owned(),
    ))
}

async fn blocking<T: Send + 'static>(
    job: impl FnOnce() -> Result<T, String> + Send + 'static,
) -> Result<T, ApiError> {
    tokio::task::spawn_blocking(job)
        .await
        .map_err(|error| (StatusCode::INTERNAL_SERVER_ERROR, error.to_string()))?
        .map_err(|error| (StatusCode::INTERNAL_SERVER_ERROR, error))
}

fn found<T>(value: Option<T>) -> Result<T, ApiError> {
    value.ok_or((StatusCode::NOT_FOUND, "Session not found".to_owned()))
}

pub async fn list(
    State(state): State<AppState>,
    Query(filter): Query<SessionFilter>,
) -> Result<Json<Value>, ApiError> {
    if !filter.has_valid_cursor() {
        return Err((
            StatusCode::BAD_REQUEST,
            "cursor must be the next_cursor of an earlier answer".to_owned(),
        ));
    }
    let store = store(&state)?;
    blocking(move || store.list_sessions(&filter))
        .await
        .map(Json)
}

pub async fn get(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<Json<Value>, ApiError> {
    let store = store(&state)?;
    found(blocking(move || store.session_meta(&id)).await?).map(Json)
}

#[derive(Default, Deserialize)]
#[serde(default)]
pub struct ShotsQuery {
    include_deleted: bool,
}

async fn rows(state: &AppState, id: String, rows: Rows) -> Result<Json<Value>, ApiError> {
    let store = store(state)?;
    found(blocking(move || store.session_rows(&id, rows)).await?).map(Json)
}

pub async fn shots(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Query(query): Query<ShotsQuery>,
) -> Result<Json<Value>, ApiError> {
    rows(
        &state,
        id,
        Rows::Shots {
            include_deleted: query.include_deleted,
        },
    )
    .await
}

pub async fn series(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<Json<Value>, ApiError> {
    rows(&state, id, Rows::Series).await
}

pub async fn phases(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<Json<Value>, ApiError> {
    rows(&state, id, Rows::Phases).await
}

pub async fn episodes(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<Json<Value>, ApiError> {
    rows(&state, id, Rows::Episodes).await
}

pub async fn sound_events(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<Json<Value>, ApiError> {
    rows(&state, id, Rows::SoundEvents).await
}

pub async fn audit(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<Json<Value>, ApiError> {
    rows(&state, id, Rows::Audit).await
}

/// True for the role `owner`. Each other role gets no physiological stream
/// (FR-SEN-040).
fn is_owner(role: Option<Extension<Role>>) -> bool {
    role.is_some_and(|Extension(role)| role == Role::Owner)
}

pub async fn streams(
    State(state): State<AppState>,
    Path(id): Path<String>,
    role: Option<Extension<Role>>,
) -> Result<Json<Value>, ApiError> {
    let Json(mut list) = rows(&state, id, Rows::Streams).await?;
    if let Some(list) = list.as_array_mut().filter(|_| !is_owner(role)) {
        list.retain(|stream| {
            let kind = stream["kind"].as_str().map(StreamKind::from_id);
            !matches!(kind, Some(Ok(kind)) if kind.is_physiology())
        });
    }
    Ok(Json(list))
}

#[derive(Default, Deserialize)]
#[serde(default)]
pub struct ChunkQuery {
    t_from_us: Option<i64>,
    t_to_us: Option<i64>,
}

pub async fn chunks(
    State(state): State<AppState>,
    Path((id, stream_id)): Path<(String, String)>,
    Query(query): Query<ChunkQuery>,
    role: Option<Extension<Role>>,
) -> Result<Response, ApiError> {
    let store = store(&state)?;
    let physiology = is_owner(role);
    let range = (query.t_from_us, query.t_to_us);
    let body = blocking(move || store.stream_chunks(&id, &stream_id, range, physiology))
        .await?
        .ok_or((StatusCode::NOT_FOUND, "Stream not found".to_owned()))?;
    Ok((
        [(header::CONTENT_TYPE, "application/vnd.oosst.chunks")],
        body,
    )
        .into_response())
}

/// The attachment types that the station writes. A session file of another
/// person can have each type and each content, for example a page with a
/// script. The browser gets such an attachment only as a download, so it
/// does not run as a page of the station (NFR-SEC-003).
const ATTACHMENT_TYPES: [&str; 1] = ["audio/wav"];

pub async fn attachment(
    State(state): State<AppState>,
    Path((id, attachment)): Path<(String, String)>,
) -> Result<Response, ApiError> {
    let store = store(&state)?;
    let (mime, data) = blocking(move || store.attachment(&id, &attachment))
        .await?
        .ok_or((StatusCode::NOT_FOUND, "Attachment not found".to_owned()))?;
    Ok(attachment_response(&mime, data))
}

fn attachment_response(mime: &str, data: Vec<u8>) -> Response {
    let mut response = data.into_response();
    let headers = response.headers_mut();
    let known = ATTACHMENT_TYPES.into_iter().find(|known| *known == mime);
    let value = HeaderValue::from_static(known.unwrap_or("application/octet-stream"));
    headers.insert(header::CONTENT_TYPE, value);
    if known.is_none() {
        let value = HeaderValue::from_static("attachment");
        headers.insert(header::CONTENT_DISPOSITION, value);
    }
    response
}

#[derive(Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct RecomputeParams {
    control_time_ms: Option<u32>,
}

/// The body of the recompute request. An unknown field gives 400
/// (NFR-SEC-003, A10).
#[derive(Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct RecomputeRequest {
    params: RecomputeParams,
}

/// `POST /api/v1/sessions/{id}/recompute` (FR-DATA-007). 404 for an
/// unknown session, 409 for an active one, 400 for an invalid control time.
pub async fn recompute(
    State(state): State<AppState>,
    Path(id): Path<String>,
    JsonOrDefault(request): JsonOrDefault<RecomputeRequest>,
) -> Result<Json<Value>, ApiError> {
    let control_ms = request
        .params
        .control_time_ms
        .unwrap_or_else(oosst_core::metrics::default_control_ms);
    oosst_core::metrics::MetricParams::default()
        .with_control_ms(control_ms)
        .map_err(|message| (StatusCode::BAD_REQUEST, message))?;
    stored_job(&state, id, StoredJob::Recompute { control_ms }).await
}

/// Runs a History job on the session actor when it holds the ended
/// session `id`, else on the history writer.
async fn stored_job(state: &AppState, id: String, job: StoredJob) -> Result<Json<Value>, ApiError> {
    let store = store(state)?;
    run_stored_job(state, &store, id, job)
        .await
        .map(Json)
        .map_err(writer_error)
}

/// Runs `job` on the session actor when it holds session `id` (A5), else on
/// the history writer.
pub(crate) async fn run_stored_job(
    state: &AppState,
    store: &HistoryStore,
    id: String,
    job: StoredJob,
) -> Result<Value, String> {
    let (reply, result) = tokio::sync::oneshot::channel();
    let command = Command::StoredJob {
        id: id.clone(),
        job: job.clone(),
        reply,
    };
    let held = match state.commands.send(command).await {
        Ok(()) => result.await.ok().flatten(),
        Err(_) => None,
    };
    match held {
        Some(result) => result,
        None => job.run(store.writer(), id).await,
    }
}

/// The status of a refused history writer job.
fn writer_error(message: String) -> ApiError {
    let status = if message.contains("not found") {
        StatusCode::NOT_FOUND
    } else if message.contains("active")
        || message.contains("discarded")
        || message.contains("no raw detections")
        || message.contains("no stored preset")
    {
        StatusCode::CONFLICT
    } else if message.starts_with("Invalid") || message.starts_with("No shot") {
        StatusCode::BAD_REQUEST
    } else {
        StatusCode::INTERNAL_SERVER_ERROR
    };
    (status, message)
}

/// `POST /api/v1/sessions/{id}/correct-shot` (FR-CAL-011, FR-CAL-014): the
/// shot correction of an ended or recovered session, on the history writer.
/// 404 for an unknown session or shot, 409 for the session that the actor
/// runs (A5: use the Live correction), 400 for an invalid correction.
pub async fn correct_shot(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Json(correction): Json<ShotCorrection>,
) -> Result<Json<Value>, ApiError> {
    let current = crate::session_api::snapshot(&state).await?;
    if current.session_id.as_deref() == Some(id.as_str())
        && matches!(current.status.as_str(), "created" | "running" | "paused")
    {
        return Err((
            StatusCode::CONFLICT,
            "Session is active: correct its last shot in Live".to_owned(),
        ));
    }
    stored_job(&state, id, StoredJob::Correct(correction)).await
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ShotDelayRequest {
    delay_us: i64,
    /// `dry` or `live`; omitted = all audio shots. Another value gives 400.
    #[serde(default)]
    fire_kind: Option<oosst_core::audio::FireKind>,
}

/// `POST /api/v1/sessions/{id}/shot-delay` (FR-PAR-014): sets the shot
/// delay of one fire kind, or of all audio shots, of an ended or recovered
/// session after the fact. 400 for a delay outside the `shot.delay_us`
/// range or another fire kind, 404 for an unknown session, 409 for an
/// active one.
pub async fn shot_delay(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Json(request): Json<ShotDelayRequest>,
) -> Result<Json<Value>, ApiError> {
    if let Some(message) = crate::history::delay::delay_error(request.delay_us) {
        return Err((StatusCode::BAD_REQUEST, message));
    }
    stored_job(
        &state,
        id,
        StoredJob::ShotDelay {
            delay_us: request.delay_us,
            fire_kind: request.fire_kind,
        },
    )
    .await
}

/// `POST /api/v1/sessions/{id}/exclude-shot` (FR-SES-005): excludes a shot
/// of an ended or recovered session from statistics, or includes it again,
/// with an audit entry. 404 for an unknown session or shot, 409 for an
/// active or discarded session, 400 for a change that the status refuses.
pub async fn exclude_shot(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Json(request): Json<ShotExclusion>,
) -> Result<Json<Value>, ApiError> {
    stored_job(&state, id, StoredJob::ExcludeShot(request)).await
}

/// `POST /api/v1/sessions/{id}/set-kind` (FR-SES-011): changes the kind of
/// a shot of an ended or recovered session. The shots get new numbers, and
/// the summary and an audit entry are written in one transaction. 404 for
/// an unknown session or shot, 409 for an active or discarded session and
/// for a session without a stored preset, 400 for an invalid body.
pub async fn set_kind(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Json(request): Json<ShotKindChange>,
) -> Result<Json<Value>, ApiError> {
    stored_job(&state, id, StoredJob::SetKind(request)).await
}

/// `PATCH /api/v1/sessions/{id}` (FR-SES-008, FR-SES-013): changes the
/// title, notes, tags, conditions and the shooter (`shooter_id`, `null`
/// removes it). The session actor changes the session that it
/// holds, also an active one (A5). The history writer changes the other
/// stored sessions. Errors use the docs/17 §4 body: 400 `invalid_args`
/// with `details.field`, 404 `not_found`, 409 `invalid_state` for a
/// discarded session.
pub async fn update(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Json(mut body): Json<serde_json::Map<String, Value>>,
) -> Response {
    use crate::shooters_api::ApiError as BodyError;
    let shooter = match body.remove("shooter_id") {
        None => None,
        Some(id) => match new_shooter(&state, &id).await {
            Ok(shooter) => Some(shooter),
            Err(refused) => return refused.into_response(),
        },
    };
    let meta: SessionMetaPatch = match serde_json::from_value(Value::Object(body)) {
        Ok(meta) => meta,
        Err(error) => {
            return BodyError::new(StatusCode::BAD_REQUEST, "invalid_args", error.to_string())
                .into_response()
        }
    };
    if let Err(error) = meta.validate() {
        return crate::session_api::meta_refused(&crate::session_actor::CommandError::meta(error));
    }
    let update = MetaUpdate { meta, shooter };
    match stored_job(&state, id, StoredJob::Meta(update)).await {
        Ok(result) => result.into_response(),
        Err((status, message)) => {
            let code = match status {
                StatusCode::NOT_FOUND => "not_found",
                StatusCode::CONFLICT => "invalid_state",
                StatusCode::SERVICE_UNAVAILABLE => "unavailable",
                _ => "internal",
            };
            BodyError::new(status, code, message).into_response()
        }
    }
}

/// The shooter of a changed session. An archived shooter is correct: an old
/// session can belong to a person who does not shoot here any more.
async fn new_shooter(
    state: &AppState,
    id: &Value,
) -> Result<Option<SessionShooterName>, crate::shooters_api::ApiError> {
    use crate::shooters_api::ApiError as BodyError;
    let refused = |message: &str| {
        BodyError::new(StatusCode::BAD_REQUEST, "invalid_args", message)
            .with_details(serde_json::json!({ "field": "shooter_id" }))
    };
    let id = match id {
        Value::Null => return Ok(None),
        Value::String(id) => id.clone(),
        _ => return Err(refused("shooter_id must be a text or null")),
    };
    let lookup = id.clone();
    let row = crate::session_api::library_row(state, move |history| history.shooter(&lookup))
        .await
        .map_err(|(status, message)| BodyError::new(status, "unavailable", message))?
        .ok_or_else(|| refused("Unknown shooter id"))?;
    let name = row["name"].as_str().unwrap_or_default().to_owned();
    Ok(Some(SessionShooterName { id, name }))
}

/// `POST /api/v1/sessions/{id}/recalibrate` (FR-CAL-014, FR-DATA-007): a
/// scale, roll or orientation change, or an earlier version, for the
/// samples and shots of an ended or recovered session in `scope`. 404 for
/// an unknown session or shot, 409 for an active or discarded session and
/// for a session without raw detections, 400 for an invalid request.
pub async fn recalibrate(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Json(request): Json<Recalibration>,
) -> Result<Json<Value>, ApiError> {
    stored_job(&state, id, StoredJob::Recalibrate(request)).await
}

/// `DELETE /api/v1/history/sessions/{id}` (FR-REP-008): deletes an ended or
/// recovered session after the undo window `session.discard_undo_s`. The
/// session leaves the History lists at once. Returns `{id,
/// discard_after_utc, undo_ms}`. 404 for an unknown or deleted session,
/// 409 for a created, running or paused session.
pub async fn delete(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<Json<Value>, ApiError> {
    let window = Duration::from_secs(u64::from(
        state.app_settings.current().session.discard_undo_s,
    ));
    stored_job(&state, id, StoredJob::Delete { window }).await
}

/// `POST /api/v1/history/sessions/{id}/restore` (FR-REP-008): undoes a
/// History delete in the undo window. Returns `{id, status}`. 404 when the
/// session is not deleted or the window has expired.
pub async fn restore(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<Json<Value>, ApiError> {
    let store = store(&state)?;
    store
        .writer()
        .restore_to_history(id)
        .await
        .map(Json)
        .map_err(writer_error)
}

#[cfg(test)]
mod tests {
    use super::{attachment_response, RecomputeRequest};
    use axum::http::header;

    fn parse(body: &str) -> Result<RecomputeRequest, serde_json::Error> {
        serde_json::from_str(body)
    }

    /// NFR-SEC-003, A10: the recompute request refuses an unknown field,
    /// at the top and in `params`, so a misspelled field is not ignored.
    #[test]
    fn nfr_sec_003_recompute_request_refuses_unknown_fields() {
        let request = parse(r#"{"params":{"control_time_ms":1000}}"#).expect("valid");
        assert_eq!(request.params.control_time_ms, Some(1000));
        assert!(parse("{}").is_ok());
        assert!(parse(r#"{"params":{}}"#).is_ok());
        assert!(parse(r#"{"param":{"control_time_ms":1000}}"#).is_err());
        assert!(parse(r#"{"params":{"control_ms":1000}}"#).is_err());
    }

    /// NFR-SEC-003 "Attachment of an imported session": an attachment with
    /// a type that the station does not write is only a download.
    #[test]
    fn nfr_sec_003_an_attachment_never_runs_as_a_page() {
        let head = |mime: &str| {
            let response = attachment_response(mime, vec![1]);
            let get = |name| {
                let value = response.headers().get(name)?;
                Some(value.to_str().expect("text").to_owned())
            };
            (
                get(header::CONTENT_TYPE).expect("type"),
                get(header::CONTENT_DISPOSITION),
            )
        };
        assert_eq!(head("audio/wav"), ("audio/wav".to_owned(), None));
        for mime in ["text/html", "text/javascript", "image/svg+xml", "a\r\nb: c"] {
            let download = Some("attachment".to_owned());
            let expected = ("application/octet-stream".to_owned(), download);
            assert_eq!(head(mime), expected, "{mime}");
        }
    }
}
