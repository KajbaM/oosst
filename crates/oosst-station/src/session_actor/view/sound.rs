//! A sound event of the session snapshot (FR-SHOT-004, FR-LIVE-011).

use super::ShotInterp;
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// Where a shot decision came from.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum SoundSource {
    Simulator,
    Camera,
    Audio,
}

/// One shot decision, accepted or rejected (docs/09 §5.3 `SoundEvent`,
/// A10: every rejection is visible with its reason).
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct SoundEventView {
    pub id: u64,
    pub t_us: i64,
    pub source: SoundSource,
    pub accepted: bool,
    /// docs/09 §5.3 code (`paused`, `preview`, `not_aiming`, …).
    pub reason: Option<String>,
    pub message: String,
    pub shot_id: Option<u32>,
    /// Aim at the decision time, kept so the event can be promoted.
    pub x_mm: Option<f64>,
    pub y_mm: Option<f64>,
    #[serde(default)]
    pub pos_approx: bool,
    /// The interpolation record of the aim (docs/09 §7 step 5).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub interp: Option<ShotInterp>,
    #[serde(default)]
    pub promoted: bool,
    /// Audio onset on the session clock (docs/16 `sound_event.t_onset_us`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub t_onset_us: Option<i64>,
    /// The A/V offset of the decision, µs (docs/09 §6.1).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub av_offset_us: Option<i64>,
    /// Audio candidate id (the snippet id, docs/09 §8).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub candidate_id: Option<u64>,
    /// docs/09 §4 features of an audio candidate.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub features: Option<Value>,
    /// Fingerprint similarity (G6), when a fingerprint exists.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub similarity: Option<f64>,
    /// The live or dry label of an audio candidate (FR-SHOT-015).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fire_kind: Option<oosst_core::audio::FireKind>,
    /// `dry` for a dry label, else the fire mode of the equipment profile.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fire_mode: Option<oosst_core::audio::FireMode>,
    /// Similarity to the dry and to the live fingerprint, when they exist
    /// (FR-SHOT-005, FR-SHOT-010).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub similarity_dry: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub similarity_live: Option<f64>,
    /// The envelope window of an audio decision (FR-SHOT-010). The `sound`
    /// message and `sound_event.features_json` carry it. The session state
    /// does not, because 200 windows make each `state` message too large.
    #[serde(skip_serializing, default)]
    pub envelope: Option<SoundEnvelope>,
    /// The gate input of an audio decision, for a what-if replay
    /// (FR-SHOT-012). It stays in the memory of the session actor.
    #[serde(skip)]
    pub gate_input: Option<oosst_core::audio::RecordedGateInput>,
    /// The result of the gates for `gate_input` (`None` is accepted). The
    /// what-if replays an event only when its recorded reason is this
    /// reason (FR-SHOT-012).
    #[serde(skip)]
    pub gate_reason: Option<oosst_core::audio::RejectReason>,
}

/// The envelope window of an audio decision (FR-SHOT-010, docs/09 §5.3):
/// the `audio.env.v1` levels at 500 Hz from 250 ms before to 250 ms after
/// the onset.
#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
pub struct SoundEnvelope {
    pub rate_hz: u32,
    /// Session time of the first value, µs.
    pub t0_us: Option<i64>,
    /// Linear full scale × 65535. A bin without a record is `null`.
    pub values: Vec<Option<u16>>,
}
