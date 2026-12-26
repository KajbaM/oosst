//! The JSON body of a route that also accepts a request without a body.

use crate::router::API_BODY_LIMIT;
use axum::{
    body::Body,
    extract::{FromRequest, Request},
    http::StatusCode,
    response::{IntoResponse, Response},
    Json,
};
use serde::de::DeserializeOwned;

/// Reads the body as [`Json`] does. An empty body gives the default value
/// of `T`, with each content type: the web page also names the JSON content
/// type on a request without a body (NFR-SEC-003).
pub struct JsonOrDefault<T>(pub T);

impl<S, T> FromRequest<S> for JsonOrDefault<T>
where
    S: Send + Sync,
    T: DeserializeOwned + Default,
{
    type Rejection = Response;

    async fn from_request(request: Request, state: &S) -> Result<Self, Self::Rejection> {
        let (parts, body) = request.into_parts();
        let bytes = axum::body::to_bytes(body, API_BODY_LIMIT)
            .await
            .map_err(|_| StatusCode::PAYLOAD_TOO_LARGE.into_response())?;
        if bytes.is_empty() {
            return Ok(Self(T::default()));
        }
        Json::from_request(Request::from_parts(parts, Body::from(bytes)), state)
            .await
            .map(|Json(value)| Self(value))
            .map_err(IntoResponse::into_response)
    }
}
