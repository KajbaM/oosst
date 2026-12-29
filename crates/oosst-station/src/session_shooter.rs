//! The shooter of a new session (FR-PRO-001, FR-HUB-008, docs/17 §4.4).
//!
//! `session.new` gives the shooter in one of two forms:
//!
//! - `shooter_id`: a shooter that this station has.
//! - `shooter` `{id, name}`: a shooter of a hub. The station uses its own
//!   shooter with this id, and the session gets the name of the hub. If it
//!   has none, it makes one with this id and this name. Thus one person is one shooter on all lanes, and also in
//!   the library of the hub after the collection (FR-HUB-007).
//!
//! [`check`] refuses a wrong shooter before the other parts of the setup
//! change something. [`store`] makes the new shooter at the end, so a
//! refused setup leaves no shooter behind (FR-SES-001).

use crate::history::shooters::ShooterPatch;
use crate::session_api::{bad_request, library_row, refuse_active, ApiError};
use crate::AppState;
use axum::http::StatusCode;
use serde::Deserialize;

/// The most characters of a shooter id of a hub.
const ID_MAX: usize = 64;

/// The field `shooter` of `session.new`: the shooter of a hub.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SentShooter {
    id: String,
    name: String,
}

/// The checked shooter of a new session.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SessionShooter {
    pub id: String,
    pub name: String,
    /// The station does not have this shooter yet.
    new: bool,
}

/// Checks the shooter: it exists and is not archived, or it is a valid
/// new shooter of a hub.
pub async fn check(
    state: &AppState,
    id: Option<String>,
    sent: Option<SentShooter>,
) -> Result<Option<SessionShooter>, ApiError> {
    let (id, name) = match (id, sent) {
        (None, None) => return Ok(None),
        (Some(_), Some(_)) => {
            return Err(bad_request("Send shooter_id or shooter, not both"));
        }
        (Some(id), None) => (id, None),
        (None, Some(sent)) => {
            let (id, name) = valid(sent).map_err(|message| bad_request(&message))?;
            (id, Some(name))
        }
    };
    let lookup = id.clone();
    let row = library_row(state, move |history| history.shooter(&lookup)).await?;
    match (row, name) {
        (Some(row), _) if row["archived"].as_bool() == Some(true) => Err(bad_request(
            "The shooter is archived. Restore the shooter first",
        )),
        (Some(row), name) => Ok(Some(SessionShooter {
            id,
            // The results board of the hub shows the name of its shooter.
            name: name.unwrap_or_else(|| row["name"].as_str().unwrap_or_default().to_owned()),
            new: false,
        })),
        (None, Some(name)) => {
            // The session actor refuses the new session later. The check
            // here makes no shooter for it.
            refuse_active(state).await?;
            Ok(Some(SessionShooter {
                id,
                name,
                new: true,
            }))
        }
        (None, None) => Err(bad_request("Unknown shooter id")),
    }
}

/// Makes the shooter when the station does not have it.
pub async fn store(state: &AppState, shooter: Option<&SessionShooter>) -> Result<(), ApiError> {
    let Some(shooter) = shooter.filter(|shooter| shooter.new) else {
        return Ok(());
    };
    let history = state.history.as_ref().ok_or_else(|| {
        (
            StatusCode::SERVICE_UNAVAILABLE,
            "History unavailable".to_owned(),
        )
    })?;
    history
        .writer()
        .shooter_with_id(shooter.id.clone(), shooter.name.clone())
        .await
        .map(|_| ())
        .map_err(|error| (StatusCode::INTERNAL_SERVER_ERROR, error))
}

/// The id and the trimmed name of a shooter of a hub.
fn valid(sent: SentShooter) -> Result<(String, String), String> {
    let good = |c: char| c.is_ascii_alphanumeric() || c == '-' || c == '_';
    if sent.id.is_empty() || sent.id.len() > ID_MAX || !sent.id.chars().all(good) {
        return Err("The shooter id of the hub is not valid".to_owned());
    }
    let name = ShooterPatch::named(&sent.name).map_err(|invalid| invalid.message)?;
    Ok((sent.id, name))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fr_hub_008_the_shooter_of_a_hub_is_checked() {
        let sent = |id: &str, name: &str| {
            valid(SentShooter {
                id: id.to_owned(),
                name: name.to_owned(),
            })
        };
        let good = sent("0199-ab_C", "  Ana ").expect("valid");
        assert_eq!(good, ("0199-ab_C".to_owned(), "Ana".to_owned()));
        for (id, name) in [
            ("", "Ana"),
            ("a b", "Ana"),
            ("id'", "Ana"),
            (&"a".repeat(65), "Ana"),
            ("a", "  "),
            ("a", &"x".repeat(81)),
        ] {
            assert!(sent(id, name).is_err(), "{id:?} {name:?}");
        }
    }
}
