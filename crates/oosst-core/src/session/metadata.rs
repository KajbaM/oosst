//! Session title, notes, tags and conditions (FR-SES-008, docs/16 §4.3),
//! and the annotation text (FR-COACH-005).
//!
//! One validator for `session.new`, `session.update` and
//! `PATCH /api/v1/sessions/{id}` (A2). One validator for the annotation
//! commands and the `/annotations` routes. The limits count Unicode scalar
//! values, not bytes.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fmt;

/// A title has 1 to 120 characters.
pub const TITLE_MAX_CHARS: usize = 120;
/// Notes have up to 2000 characters.
pub const NOTES_MAX_CHARS: usize = 2000;
/// A session has up to 20 tags.
pub const TAGS_MAX: usize = 20;
/// A tag has 1 to 40 characters.
pub const TAG_MAX_CHARS: usize = 40;
/// The conditions have up to 20 entries.
pub const CONDITIONS_MAX: usize = 20;
/// A condition name has 1 to 40 characters.
pub const CONDITION_NAME_MAX_CHARS: usize = 40;
/// A condition value has up to 200 characters.
pub const CONDITION_VALUE_MAX_CHARS: usize = 200;

/// An annotation text has 1 to 2000 characters (FR-COACH-005).
pub const ANNOTATION_TEXT_MAX_CHARS: usize = 2000;

/// A change of the session metadata. A field that is `None` does not
/// change. `session.new` gives all fields.
#[derive(Clone, Debug, Default, PartialEq, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct SessionMetaPatch {
    pub title: Option<String>,
    pub notes: Option<String>,
    pub tags: Option<Vec<String>>,
    /// Free-form conditions, for example location or temperature.
    pub conditions: Option<BTreeMap<String, String>>,
}

/// A refused metadata field (FR-SES-008). `field` is `title`, `notes`,
/// `tags` or `conditions`. The station sends it in `details.field`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MetaError {
    pub field: &'static str,
    pub message: String,
}

impl fmt::Display for MetaError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for MetaError {}

impl SessionMetaPatch {
    /// Checks each field that the patch gives (docs/16 §4.3).
    pub fn validate(&self) -> Result<(), MetaError> {
        if let Some(title) = &self.title {
            if title.trim().is_empty() || chars(title) > TITLE_MAX_CHARS {
                return Err(refuse(
                    "title",
                    format!("The title must have 1 to {TITLE_MAX_CHARS} characters"),
                ));
            }
        }
        if self
            .notes
            .as_ref()
            .is_some_and(|notes| chars(notes) > NOTES_MAX_CHARS)
        {
            return Err(refuse(
                "notes",
                format!("The notes must have {NOTES_MAX_CHARS} characters or fewer"),
            ));
        }
        if let Some(tags) = &self.tags {
            if tags.len() > TAGS_MAX {
                return Err(refuse(
                    "tags",
                    format!("A session can have {TAGS_MAX} tags or fewer"),
                ));
            }
            if tags
                .iter()
                .any(|tag| tag.trim().is_empty() || chars(tag) > TAG_MAX_CHARS)
            {
                return Err(refuse(
                    "tags",
                    format!("Each tag must have 1 to {TAG_MAX_CHARS} characters"),
                ));
            }
        }
        if let Some(conditions) = &self.conditions {
            if conditions.len() > CONDITIONS_MAX {
                return Err(refuse(
                    "conditions",
                    format!("A session can have {CONDITIONS_MAX} conditions or fewer"),
                ));
            }
            let bad = conditions.iter().any(|(name, value)| {
                name.trim().is_empty()
                    || chars(name) > CONDITION_NAME_MAX_CHARS
                    || chars(value) > CONDITION_VALUE_MAX_CHARS
            });
            if bad {
                return Err(refuse(
                    "conditions",
                    format!(
                        "Each condition must have a name of 1 to {CONDITION_NAME_MAX_CHARS} \
                         characters and a value of {CONDITION_VALUE_MAX_CHARS} characters or fewer"
                    ),
                ));
            }
        }
        Ok(())
    }
}

/// Checks an annotation (FR-COACH-005, docs/16 §4.3). The text has 1 to
/// [`ANNOTATION_TEXT_MAX_CHARS`] characters and not only white space. A
/// session time `t_us` is not negative. `field` of the error is `text` or
/// `t_us`.
pub fn validate_annotation(text: &str, t_us: Option<i64>) -> Result<(), MetaError> {
    if text.trim().is_empty() || chars(text) > ANNOTATION_TEXT_MAX_CHARS {
        return Err(refuse(
            "text",
            format!("The note must have 1 to {ANNOTATION_TEXT_MAX_CHARS} characters"),
        ));
    }
    if t_us.is_some_and(|t_us| t_us < 0) {
        return Err(refuse(
            "t_us",
            "The session time of a note must not be negative".to_owned(),
        ));
    }
    Ok(())
}

fn chars(text: &str) -> usize {
    text.chars().count()
}

fn refuse(field: &'static str, message: String) -> MetaError {
    MetaError { field, message }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tags(values: &[&str]) -> SessionMetaPatch {
        SessionMetaPatch {
            tags: Some(values.iter().map(|tag| (*tag).to_owned()).collect()),
            ..SessionMetaPatch::default()
        }
    }

    fn field(patch: &SessionMetaPatch) -> Option<&'static str> {
        patch.validate().err().map(|error| error.field)
    }

    #[test]
    fn fr_ses_008_metadata_limits() {
        let good = SessionMetaPatch {
            title: Some("t".repeat(TITLE_MAX_CHARS)),
            notes: Some("n".repeat(NOTES_MAX_CHARS)),
            tags: Some(vec!["g".repeat(TAG_MAX_CHARS); TAGS_MAX]),
            conditions: Some(
                (0..CONDITIONS_MAX)
                    .map(|i| (format!("{i:0>40}"), "v".repeat(CONDITION_VALUE_MAX_CHARS)))
                    .collect(),
            ),
        };
        assert_eq!(good.validate(), Ok(()));
        assert_eq!(SessionMetaPatch::default().validate(), Ok(()));
        // Characters, not bytes: 120 two-byte characters are a valid title.
        let wide = SessionMetaPatch {
            title: Some("č".repeat(TITLE_MAX_CHARS)),
            ..SessionMetaPatch::default()
        };
        assert_eq!(wide.validate(), Ok(()));

        let title = |text: String| SessionMetaPatch {
            title: Some(text),
            ..SessionMetaPatch::default()
        };
        assert_eq!(field(&title(String::new())), Some("title"));
        assert_eq!(field(&title("  ".into())), Some("title"));
        assert_eq!(
            field(&title("t".repeat(TITLE_MAX_CHARS + 1))),
            Some("title")
        );

        let notes = SessionMetaPatch {
            notes: Some("n".repeat(NOTES_MAX_CHARS + 1)),
            ..SessionMetaPatch::default()
        };
        assert_eq!(field(&notes), Some("notes"));
        let empty_notes = SessionMetaPatch {
            notes: Some(String::new()),
            ..SessionMetaPatch::default()
        };
        assert_eq!(empty_notes.validate(), Ok(()));

        assert_eq!(field(&tags(&[""])), Some("tags"));
        assert_eq!(field(&tags(&["ok", " "])), Some("tags"));
        assert_eq!(
            field(&tags(&[&"g".repeat(TAG_MAX_CHARS + 1)])),
            Some("tags")
        );
        assert_eq!(field(&tags(&["g"; TAGS_MAX + 1])), Some("tags"));
        assert_eq!(tags(&[]).validate(), Ok(()));

        let conditions = |pairs: Vec<(String, String)>| SessionMetaPatch {
            conditions: Some(pairs.into_iter().collect()),
            ..SessionMetaPatch::default()
        };
        let many = (0..=CONDITIONS_MAX)
            .map(|i| (format!("c{i}"), "v".into()))
            .collect();
        assert_eq!(field(&conditions(many)), Some("conditions"));
        let long_value = vec![("light".into(), "v".repeat(CONDITION_VALUE_MAX_CHARS + 1))];
        assert_eq!(field(&conditions(long_value)), Some("conditions"));
        let empty_name = vec![(String::new(), "v".into())];
        assert_eq!(field(&conditions(empty_name)), Some("conditions"));
        let long_name = vec![("k".repeat(CONDITION_NAME_MAX_CHARS + 1), "v".into())];
        assert_eq!(field(&conditions(long_name)), Some("conditions"));

        // The first refused field is reported, in the order title, notes,
        // tags, conditions.
        let both = SessionMetaPatch {
            notes: Some("n".repeat(NOTES_MAX_CHARS + 1)),
            tags: Some(vec![String::new()]),
            ..SessionMetaPatch::default()
        };
        assert_eq!(field(&both), Some("notes"));
        // An unknown field is refused at parse time.
        assert!(serde_json::from_str::<SessionMetaPatch>(r#"{"mood": "x"}"#).is_err());
    }

    #[test]
    fn fr_coach_005_annotation_limits() {
        let field = |text: &str, t_us| validate_annotation(text, t_us).err().map(|e| e.field);
        assert_eq!(validate_annotation("flinch", None), Ok(()));
        assert_eq!(validate_annotation("flinch", Some(0)), Ok(()));
        let longest = "č".repeat(ANNOTATION_TEXT_MAX_CHARS);
        assert_eq!(validate_annotation(&longest, Some(5)), Ok(()));
        assert_eq!(field("", None), Some("text"));
        assert_eq!(field(" \n", None), Some("text"));
        let long = "n".repeat(ANNOTATION_TEXT_MAX_CHARS + 1);
        assert_eq!(field(&long, None), Some("text"));
        assert_eq!(field("late", Some(-1)), Some("t_us"));
    }
}
