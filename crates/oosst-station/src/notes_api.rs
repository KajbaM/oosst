//! Annotations over the API (FR-COACH-005; docs/17 §3.7, §3.9, §4.4).
//!
//! - The WebSocket commands `annotation.add {shot_id?, t_us?, text}`,
//!   `annotation.edit {id, text}` and `annotation.delete {id}` change the
//!   session that the session actor holds. `shot_id` is the shot id of the
//!   session state (docs/17 §3.6).
//! - `GET /api/v1/sessions/{id}/annotations` lists the annotations.
//! - `POST /api/v1/sessions/{id}/annotations` `{shot_number?, t_us?,
//!   text}` adds one. `shot_number` is the shot number in the session.
//! - `PATCH …/annotations/{annotation_id}` `{text}` and `DELETE
//!   …/annotations/{annotation_id}` edit and delete one.
//!
//! The session actor runs each change of the session that it holds (A5).
//! The history writer runs the changes of the other stored sessions. Each
//! change goes to every client on the `notes` channel. The stored
//! `author_role` comes from the role of the client: `owner` gives
//! `shooter`, `coach` gives `coach`. A `viewer` cannot write
//! (`crate::access`).

use crate::access::Role;
use crate::history::annotations::{AnnotationChange, NewAnnotation, ShotRef};
use crate::paired_clients::Paired;
use crate::session_actor::{notes::writer_error, Command, CommandError};
use crate::shooters_api::ApiError as BodyError;
use crate::{AppState, ServerEvent};
use axum::{
    body::Bytes,
    extract::{Path, State},
    http::StatusCode,
    response::{IntoResponse, Response},
    Extension, Json,
};
use serde::{de::DeserializeOwned, Deserialize};
use serde_json::{json, Value};

/// The stored author role of a client role (docs/16 §4.3).
fn author_role(role: Role) -> &'static str {
    match role {
        Role::Owner => "shooter",
        Role::Coach => "coach",
        Role::Viewer => "viewer",
    }
}

/// The args of `annotation.add`. `shot_id` is the shot id of the session
/// state (docs/17 §3.6).
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct AddArgs {
    #[serde(default)]
    shot_id: Option<u32>,
    #[serde(default)]
    t_us: Option<i64>,
    text: String,
}

/// The body of `POST …/annotations`. `shot_number` is the shot number in
/// the session, as in the other stored-session routes.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct AddBody {
    #[serde(default)]
    shot_number: Option<u32>,
    #[serde(default)]
    t_us: Option<i64>,
    text: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct EditArgs {
    id: String,
    text: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct DeleteArgs {
    id: String,
}

fn parse<T: DeserializeOwned>(value: Value) -> Result<T, CommandError> {
    let value = if value.is_null() { json!({}) } else { value };
    serde_json::from_value(value).map_err(|error| CommandError::args(error.to_string()))
}

/// The change of an `annotation.<verb>` command, checked by the core
/// validator (A2).
fn command_change(
    verb: &str,
    args: Value,
    role: Role,
    client_name: &str,
) -> Result<AnnotationChange, CommandError> {
    let change = match verb {
        "add" => {
            let args: AddArgs = parse(args)?;
            AnnotationChange::Add(NewAnnotation {
                shot: args.shot_id.map(ShotRef::Live),
                t_us: args.t_us,
                text: args.text,
                author_role: author_role(role),
                client_name: client_name.to_owned(),
            })
        }
        "edit" => {
            let args: EditArgs = parse(args)?;
            AnnotationChange::Edit {
                id: args.id,
                text: args.text,
            }
        }
        "delete" => AnnotationChange::Delete {
            id: parse::<DeleteArgs>(args)?.id,
        },
        _ => {
            return Err(CommandError::new(
                "unknown_command",
                format!("unknown command annotation.{verb}"),
            ))
        }
    };
    change.validate().map_err(CommandError::meta)?;
    Ok(change)
}

/// Runs `change` on session `session_id` (`None`: the session that the
/// actor holds). The actor runs it when it holds the session. Else the
/// history writer runs it, and the station sends the change on `notes`.
async fn run(
    state: &AppState,
    session_id: Option<String>,
    change: AnnotationChange,
) -> Result<Value, CommandError> {
    let (reply, result) = tokio::sync::oneshot::channel();
    let command = Command::Annotation {
        session_id: session_id.clone(),
        change: change.clone(),
        reply,
    };
    let held = match state.commands.send(command).await {
        Ok(()) => result.await.ok().flatten(),
        Err(_) => None,
    };
    if let Some(result) = held {
        return result;
    }
    let (Some(id), Some(store)) = (session_id, state.history.as_ref()) else {
        return Err(CommandError::new(
            "unavailable",
            "The session actor or the history library is not available",
        ));
    };
    let kind = change.kind();
    let data = store
        .writer()
        .annotate(id, change)
        .await
        .map_err(writer_error)?;
    let _ = state.events.send(ServerEvent {
        kind,
        ch: "notes",
        seq: 0,
        t_us: 0,
        data: data.clone(),
        audience: crate::access::Class::Public,
        text: None,
        frame: None,
        session_id: None,
    });
    Ok(data)
}

/// An `annotation.add`, `.edit` or `.delete` command from the WebSocket
/// (docs/17 §3.7). The ack result is the row, or `{id, session_id}` after
/// a delete.
pub(crate) async fn command(
    state: &AppState,
    role: Role,
    client_name: &str,
    verb: &str,
    args: Value,
) -> Result<Value, CommandError> {
    let change = command_change(verb, args, role, client_name)?;
    run(state, None, change).await
}

/// The docs/17 §4 error body of a refused change.
fn refused(error: &CommandError) -> Response {
    if error.field.is_some() {
        return crate::session_api::meta_refused(error);
    }
    let status = match error.code {
        "invalid_args" => StatusCode::BAD_REQUEST,
        "not_found" => StatusCode::NOT_FOUND,
        "invalid_state" => StatusCode::CONFLICT,
        "unavailable" => StatusCode::SERVICE_UNAVAILABLE,
        _ => StatusCode::INTERNAL_SERVER_ERROR,
    };
    BodyError::new(status, error.code, error.message.clone()).into_response()
}

async fn respond(
    state: &AppState,
    id: String,
    change: Result<AnnotationChange, CommandError>,
    status: StatusCode,
) -> Response {
    let change = match change.and_then(|change| {
        change.validate().map_err(CommandError::meta)?;
        Ok(change)
    }) {
        Ok(change) => change,
        Err(error) => return refused(&error),
    };
    match run(state, Some(id), change).await {
        Ok(data) => (status, Json(data)).into_response(),
        Err(error) => refused(&error),
    }
}

fn body<T: DeserializeOwned>(bytes: &Bytes) -> Result<T, CommandError> {
    serde_json::from_slice(bytes).map_err(|error| CommandError::args(error.to_string()))
}

/// `GET /api/v1/sessions/{id}/annotations`: the annotations in the order
/// of creation. 404 for an unknown session.
pub async fn list(State(state): State<AppState>, Path(id): Path<String>) -> Response {
    let Some(store) = state.history.clone() else {
        return refused(&CommandError::new("unavailable", "History unavailable"));
    };
    let rows = tokio::task::spawn_blocking(move || {
        store.session_rows(&id, crate::history::query::Rows::Annotations)
    })
    .await;
    match rows {
        Ok(Ok(Some(rows))) => Json(rows).into_response(),
        Ok(Ok(None)) => refused(&CommandError::new("not_found", "Session not found")),
        Ok(Err(message)) => refused(&CommandError::new("internal_error", message)),
        Err(error) => refused(&CommandError::new("internal_error", error.to_string())),
    }
}

/// `POST /api/v1/sessions/{id}/annotations` `{shot_number?, t_us?,
/// text}`: 201 with the new row. 404 for an unknown shot number. The client name is the name of the paired
/// client, else the lane name of the station.
pub async fn add(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Extension(role): Extension<Role>,
    paired: Option<Extension<Paired>>,
    bytes: Bytes,
) -> Response {
    let client_name = match paired {
        Some(Extension(client)) => client.client_name,
        None => crate::network::lane(&state.app_settings.current().station).name,
    };
    let change = body::<AddBody>(&bytes).map(|args| {
        AnnotationChange::Add(NewAnnotation {
            shot: args.shot_number.map(ShotRef::Number),
            t_us: args.t_us,
            text: args.text,
            author_role: author_role(role),
            client_name,
        })
    });
    respond(&state, id, change, StatusCode::CREATED).await
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct EditBody {
    text: String,
}

/// `PATCH /api/v1/sessions/{id}/annotations/{annotation_id}` `{text}`.
pub async fn edit(
    State(state): State<AppState>,
    Path((id, annotation_id)): Path<(String, String)>,
    bytes: Bytes,
) -> Response {
    let change = body::<EditBody>(&bytes).map(|edit| AnnotationChange::Edit {
        id: annotation_id,
        text: edit.text,
    });
    respond(&state, id, change, StatusCode::OK).await
}

/// `DELETE /api/v1/sessions/{id}/annotations/{annotation_id}`: 200 with
/// `{id, session_id}`.
pub async fn delete(
    State(state): State<AppState>,
    Path((id, annotation_id)): Path<(String, String)>,
) -> Response {
    let change = AnnotationChange::Delete { id: annotation_id };
    respond(&state, id, Ok(change), StatusCode::OK).await
}
