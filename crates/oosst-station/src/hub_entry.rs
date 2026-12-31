//! The messages of the stream hub and the sizes of its buffers (docs/17
//! §3.3, §3.5, §6; FR-NET-002, FR-DET-009).

use super::{json_text, WITHHELD};
use crate::access::Class;
use crate::protocol::AimRecord;
use axum::{body::Bytes, extract::ws::Utf8Bytes};
use oosst_core::vision::flags;
use serde_json::{json, Value};
use std::{
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    },
    time::{Duration, Instant},
};

/// Longest hold of a provisional aim sample, ms (docs/08 §6.2).
const SPIKE_HOLD_MS: u64 = 100;

/// Buffer sizes (docs/17 §3.3, §6).
#[derive(Clone, Debug)]
pub struct HubConfig {
    /// `aim` ring: the last 120 s by hub arrival time…
    pub aim_retention: Duration,
    /// …but never more entries than this (120 s at 250 Hz).
    pub aim_max_entries: usize,
    /// Other rings: the last 1000 messages…
    pub other_max_entries: usize,
    /// …and at most this many bytes (full `state` snapshots are large).
    pub other_max_bytes: usize,
    /// Per-client send queue bound (4 MB); drop-oldest past it.
    pub client_queue_bytes: usize,
    /// Longest hold of a provisional aim sample for `spike_delay` clients.
    pub spike_hold: Duration,
}

impl HubConfig {
    /// The rings and the client queues of the settings (A3):
    /// `network.aim_replay_buffer_s` (start) and `network.client_queue_max_mb`
    /// (live, through [`Hub::set_client_queue_bytes`]). The `aim` ring holds
    /// at most 250 samples per second of retention.
    pub fn from_settings(settings: &oosst_core::settings::Settings) -> Self {
        let seconds = u64::from(settings.network.aim_replay_buffer_s);
        Self {
            aim_retention: Duration::from_secs(seconds),
            aim_max_entries: usize::try_from(seconds * 250).unwrap_or(usize::MAX),
            other_max_entries: 1000,
            other_max_bytes: 8 << 20,
            client_queue_bytes: (settings.network.client_queue_max_mb as usize) << 20,
            spike_hold: Duration::from_millis(SPIKE_HOLD_MS),
        }
    }
}

impl Default for HubConfig {
    fn default() -> Self {
        Self::from_settings(&oosst_core::settings::Settings::default())
    }
}

/// Payload of a ring entry.
pub enum Body {
    /// A live aim sample, sent in binary batches (docs/17 §3.5.1).
    Aim {
        record: AimRecord,
        episode: [u8; 16],
        /// Not yet spike-classified (docs/08 §6.2); held for `spike_delay`.
        provisional: bool,
        producer_seq: u64,
    },
    /// Any other message, serialised once as the full JSON text frame.
    Json(Utf8Bytes),
    /// A binary frame of a sensor channel (docs/17 §3.5.4).
    Frame(Bytes),
}

/// One sequenced message, shared by the ring and every client queue.
pub struct Entry {
    /// Hub arrival order across channels (merged replays keep it).
    pub gseq: u64,
    pub ch: &'static str,
    pub kind: &'static str,
    pub seq: u64,
    pub t_us: i64,
    pub arrived: Instant,
    pub body: Body,
    /// Reclassified as a spike by a later `aim.retract`.
    pub retracted: AtomicBool,
    /// The roles that receive the message.
    pub audience: Class,
}

impl Entry {
    /// The message that a client outside the audience gets in place of
    /// this one: no type and no data of the original.
    pub(super) fn withheld(&self) -> Utf8Bytes {
        json_text(&json!({"type": WITHHELD, "ch": self.ch, "seq": self.seq,
            "t_us": self.t_us, "data": {}}))
    }

    pub(super) fn wire_bytes(&self) -> usize {
        match &self.body {
            Body::Aim { .. } => crate::protocol::AIM_RECORD_BYTES,
            Body::Json(text) => text.len(),
            Body::Frame(bytes) => bytes.len(),
        }
    }

    /// The message as JSON (aim samples in the `aim_encoding: json` form).
    pub fn to_json(&self, spike_delay: bool) -> Value {
        match &self.body {
            Body::Json(text) => serde_json::from_str(text.as_str()).unwrap_or(Value::Null),
            Body::Frame(_) => Value::Null,
            Body::Aim { record, .. } => {
                let record = self.effective(*record, spike_delay);
                let coordinate = |v: f32| {
                    if v.is_finite() {
                        json!(f64::from(v))
                    } else {
                        Value::Null
                    }
                };
                let mut message = json!({"type": self.kind, "ch": self.ch, "seq": self.seq,
                    "t_us": self.t_us, "data": {"x_mm": coordinate(record.x_mm),
                    "y_mm": coordinate(record.y_mm), "flags": record.flags, "conf": record.conf,
                    "methods": record.methods}});
                if record.flags & flags::PROVISIONAL != 0 {
                    message["data"]["provisional"] = json!(true);
                }
                message
            }
        }
    }

    /// The record as the client must see it (FR-DET-009): a client without
    /// `spike_delay` gets a provisional sample with the `PROVISIONAL` flag.
    /// A `spike_delay` client gets a retracted sample without a position.
    pub fn effective(&self, record: AimRecord, spike_delay: bool) -> AimRecord {
        let record = AimRecord {
            flags: record.flags & !flags::PROVISIONAL,
            ..record
        };
        let provisional = matches!(
            self.body,
            Body::Aim {
                provisional: true,
                ..
            }
        );
        if spike_delay && self.retracted.load(Ordering::Relaxed) {
            record.retracted()
        } else if provisional && !spike_delay {
            AimRecord {
                flags: record.flags | flags::PROVISIONAL,
                ..record
            }
        } else {
            record
        }
    }
}

/// What a client socket task sends next.
pub enum Outgoing {
    Entry(Arc<Entry>),
    /// Control message (`welcome`, `gap`, `ack`, `snapshot`, `error`).
    Control(Utf8Bytes),
}
