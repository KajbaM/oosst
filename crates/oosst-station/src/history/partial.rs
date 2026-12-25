//! Reads a part of a stored JSON text into its normal type (NFR-PERF-013).
//!
//! The session list and the progress view read the text of each session and
//! of each shot of the library. Most of a text is data that they do not
//! use: the metrics of a shot, the sounds and the episodes of a session.
//! [`from_str_without`] checks the syntax of these fields and does not make
//! values of them. The fields get their serde default, so the stored form
//! stays defined in one place (`Snapshot`, `ShotView`).

use serde::de::{
    value::CowStrDeserializer, DeserializeSeed, Deserializer, IgnoredAny, IntoDeserializer,
    MapAccess, Visitor,
};
use serde::Deserialize;
use std::borrow::Cow;
use std::fmt;

/// The value of the JSON object `text` without the fields `skipped`. Each
/// skipped field must have a serde default.
pub(super) fn from_str_without<'de, T: Deserialize<'de>>(
    text: &'de str,
    skipped: &'static [&'static str],
) -> serde_json::Result<T> {
    let mut json = serde_json::Deserializer::from_str(text);
    let value = T::deserialize(Without {
        inner: &mut json,
        skipped,
    })?;
    json.end()?;
    Ok(value)
}

/// A deserializer, a visitor or a map without the fields `skipped`.
struct Without<T> {
    inner: T,
    skipped: &'static [&'static str],
}

impl<'de, D: Deserializer<'de>> Deserializer<'de> for Without<D> {
    type Error = D::Error;

    fn deserialize_any<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, D::Error> {
        self.inner.deserialize_map(Without {
            inner: visitor,
            skipped: self.skipped,
        })
    }

    serde::forward_to_deserialize_any! {
        bool i8 i16 i32 i64 i128 u8 u16 u32 u64 u128 f32 f64 char str string
        bytes byte_buf option unit unit_struct newtype_struct seq tuple
        tuple_struct map struct enum identifier ignored_any
    }
}

impl<'de, V: Visitor<'de>> Visitor<'de> for Without<V> {
    type Value = V::Value;

    fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.inner.expecting(formatter)
    }

    fn visit_map<A: MapAccess<'de>>(self, map: A) -> Result<V::Value, A::Error> {
        self.inner.visit_map(Without {
            inner: map,
            skipped: self.skipped,
        })
    }
}

impl<'de, A: MapAccess<'de>> MapAccess<'de> for Without<A> {
    type Error = A::Error;

    fn next_key_seed<K: DeserializeSeed<'de>>(
        &mut self,
        seed: K,
    ) -> Result<Option<K::Value>, A::Error> {
        while let Some(Key(key)) = self.inner.next_key()? {
            if self.skipped.contains(&key.as_ref()) {
                self.inner.next_value::<IgnoredAny>()?;
                continue;
            }
            let key: CowStrDeserializer<'de, A::Error> = key.into_deserializer();
            return seed.deserialize(key).map(Some);
        }
        Ok(None)
    }

    fn next_value_seed<S: DeserializeSeed<'de>>(&mut self, seed: S) -> Result<S::Value, A::Error> {
        self.inner.next_value_seed(seed)
    }
}

/// An object key. It borrows from the text when the key has no escape.
#[derive(Deserialize)]
struct Key<'a>(#[serde(borrow)] Cow<'a, str>);

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{json, Value};

    #[derive(Debug, Default, Deserialize, PartialEq)]
    #[serde(default)]
    struct Row {
        id: u32,
        name: Option<String>,
        metrics: Option<Value>,
        nested: Value,
    }

    const SKIPPED: &[&str] = &["metrics"];

    /// NFR-PERF-013: the skipped field gets its default, all other fields
    /// have the same values as after a complete read.
    #[test]
    fn nfr_perf_013_only_the_skipped_field_is_missing() {
        let text = r#"{"metrics":{"a":[1,{"id":9}]},"id":7,"n\u0061me":"x","other":[],
            "nested":{"metrics":3}}"#;
        let row: Row = from_str_without(text, SKIPPED).expect("row");
        let full: Row = serde_json::from_str(text).expect("row");
        assert_eq!(full.metrics, Some(json!({"a": [1, {"id": 9}]})));
        assert_eq!(
            row,
            Row {
                metrics: None,
                ..full
            }
        );
        assert_eq!(row.nested, json!({"metrics": 3}));
    }

    /// FR-HIST-001: damaged data stays an error, also in a skipped field.
    #[test]
    fn fr_hist_001_damaged_text_is_an_error() {
        for text in [
            r#"{"id":7,"metrics":{"a":[1,}}"#,
            r#"{"id":7,"metrics":1"#,
            r#"{"id":7} x"#,
            r#"{"id":"seven"}"#,
            "[7]",
            "",
        ] {
            assert!(from_str_without::<Row>(text, SKIPPED).is_err(), "{text}");
        }
    }
}
