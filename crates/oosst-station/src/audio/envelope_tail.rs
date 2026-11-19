//! The live envelope tail of the Microphone page (FR-SHOT-013, docs/09 §9).
//!
//! The input loop copies each `audio.env.v1` record here when it takes the
//! records for the session store. The audio callback and the worker thread
//! never touch the tail (A4). `GET /api/v1/audio/envelope` reads it.

use super::EnvelopeRecord;
use oosst_core::audio::dsp::{amplitude_db, ENVELOPE_STREAM_HZ};
use serde_json::{json, Value};
use std::{collections::VecDeque, sync::Mutex};

/// The time span of the tail: the 5 s scrolling envelope plot.
pub const TAIL_US: i64 = 5_000_000;
/// More records than 5 s at 500 Hz, for a short clock correction.
const TAIL_CAPACITY: usize = 2_600;

#[derive(Default)]
pub struct EnvelopeTail {
    records: Mutex<VecDeque<EnvelopeRecord>>,
}

/// The level of a record in dBFS, with 0.1 dB resolution.
fn record_dbfs(record: &EnvelopeRecord) -> f64 {
    let db = amplitude_db(f64::from(record.record.level) / f64::from(u16::MAX));
    libm::round(db * 10.0) / 10.0
}

impl EnvelopeTail {
    /// Adds new records and removes the records older than [`TAIL_US`]
    /// before the newest record.
    pub fn extend(&self, new: &[EnvelopeRecord]) {
        if new.is_empty() {
            return;
        }
        let mut records = self
            .records
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        records.extend(new.iter().copied());
        let excess = records.len().saturating_sub(TAIL_CAPACITY);
        records.drain(..excess);
        let newest = records.back().map_or(i64::MIN, |record| record.at_us);
        while records
            .front()
            .is_some_and(|record| record.at_us < newest - TAIL_US)
        {
            records.pop_front();
        }
    }

    /// Removes all records, for example when capture stops.
    pub fn clear(&self) {
        self.records
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clear();
    }

    /// The records after `since_us` (all records without it) as
    /// `[t_us, dbfs]` pairs (docs/17 §4).
    pub fn json(&self, since_us: Option<i64>) -> Value {
        let records = self
            .records
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let rows: Vec<Value> = records
            .iter()
            .filter(|record| since_us.is_none_or(|since| record.at_us > since))
            .map(|record| json!([record.at_us, record_dbfs(record)]))
            .collect();
        json!({"rate_hz": ENVELOPE_STREAM_HZ, "window_us": TAIL_US, "records": rows})
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use oosst_core::stream::AudioEnvRecord;

    fn record(at_us: i64, level: u16) -> EnvelopeRecord {
        EnvelopeRecord {
            at_us,
            record: AudioEnvRecord { level },
        }
    }

    #[test]
    fn fr_shot_013_tail_keeps_5_s_and_gives_dbfs_after_a_cursor() {
        let tail = EnvelopeTail::default();
        // 6 s of records at 500 Hz: only the newest 5 s stay.
        let records: Vec<_> = (0..3_000).map(|k| record(k * 2_000, 2_072)).collect();
        tail.extend(&records);
        let all = tail.json(None);
        assert_eq!(all["rate_hz"], 500);
        assert_eq!(all["window_us"], TAIL_US);
        let rows = all["records"].as_array().expect("records");
        assert_eq!(rows.len(), 2_501);
        assert_eq!(rows[0][0], 998_000);
        assert_eq!(rows[2_500][0], 5_998_000);
        // 2072 / 65535 of full scale is −30.0 dBFS.
        assert_eq!(rows[0][1], -30.0);
        let after = tail.json(Some(5_994_000));
        let after = after["records"].as_array().expect("records");
        assert_eq!(after.len(), 2);
        assert_eq!(after[0][0], 5_996_000);
        // Silence is the core floor of −120 dBFS.
        tail.extend(&[record(6_000_000, 0)]);
        assert_eq!(tail.json(Some(5_998_000))["records"][0][1], -120.0);
        tail.clear();
        assert_eq!(tail.json(None)["records"], json!([]));
    }

    #[test]
    fn fr_shot_013_tail_never_holds_more_than_its_capacity() {
        let tail = EnvelopeTail::default();
        // Records with one time cannot age out, so the capacity limits them.
        tail.extend(&vec![record(0, 1); TAIL_CAPACITY + 50]);
        assert_eq!(
            tail.json(None)["records"].as_array().map(Vec::len),
            Some(TAIL_CAPACITY)
        );
    }
}
