//! Built-in disciplines (`oosst-spec/data/disciplines.json`, docs/16 §4.3
//! `discipline_id`; FR-SES-001, FR-SCO-006). A discipline gives the default
//! target and the projectile diameter of a session.
//!
//! - `GET /api/v1/disciplines` returns `{disciplines}` in the file order.

use axum::Json;
use serde::Deserialize;
use serde_json::{json, Value};
use std::sync::LazyLock;

const DATA: &str = include_str!("../../../oosst-spec/data/disciplines.json");

/// The discipline fields that the station uses.
#[derive(Clone, Debug, Deserialize)]
pub struct Discipline {
    pub id: String,
    pub target_id: String,
    pub projectile_diameter_mm: f64,
}

#[derive(Deserialize)]
struct File {
    disciplines: Vec<Discipline>,
}

static ALL: LazyLock<Vec<Discipline>> = LazyLock::new(|| {
    // The file is part of the build; the test below proves that it parses.
    serde_json::from_str::<File>(DATA).map_or_else(|_| Vec::new(), |file| file.disciplines)
});

/// The discipline with this id.
pub fn get(id: &str) -> Option<&'static Discipline> {
    ALL.iter().find(|discipline| discipline.id == id)
}

/// `GET /api/v1/disciplines`: the documents of the built-in disciplines.
pub async fn list() -> Json<Value> {
    let file: Value = serde_json::from_str(DATA).unwrap_or(Value::Null);
    Json(json!({"disciplines": file["disciplines"]}))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fr_sco_006_disciplines_parse_and_use_known_targets() {
        assert_eq!(ALL.len(), 9);
        for discipline in ALL.iter() {
            assert!(
                crate::target_data(&discipline.target_id).is_some(),
                "{}",
                discipline.id
            );
        }
        let centre_fire = get("25m_center_fire_pistol").expect("discipline");
        assert_eq!(centre_fire.projectile_diameter_mm, 9.65);
        assert!(get("unknown").is_none());
    }
}
