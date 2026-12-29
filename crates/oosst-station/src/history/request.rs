//! What the session actor gives to the History writer.

use super::{calibration, Extra};
use crate::Snapshot;
use oosst_core::{
    settings::Settings,
    stream::{AudioEnvRecord, SysPerfRecord, Timed},
    trace::TracePoint,
};
use serde::{Deserialize, Serialize};
use std::sync::Arc;

#[derive(Clone, Deserialize, Serialize)]
pub struct RecordedPoint {
    pub episode_start_us: i64,
    #[serde(flatten)]
    pub point: TracePoint,
    /// The raw detection of a camera sample (docs/16 §5.3 `aim.v1`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub raw: Option<RawPixels>,
}

/// A processed camera frame whose sample is not in a trace (A9,
/// FR-DATA-003): a rejected sample, a frame without a target, or a valid
/// sample outside each trace and held run.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RecordedFrame {
    pub t_us: i64,
    /// The calibrated aim point of a valid sample.
    pub aim_mm: Option<(f64, f64)>,
    pub raw: RawPixels,
}

/// The raw image position, the radius and the quality of a detection
/// (docs/10 §2, FR-DATA-003).
#[derive(Clone, Copy, Debug, PartialEq, Deserialize, Serialize)]
pub struct RawPixels {
    pub u_px: f32,
    pub v_px: f32,
    pub r_px: f32,
    /// Confidence × 255 of the detection (docs/08 §8.1).
    pub conf: u8,
    /// Bitmask of the detection methods (docs/08 §8.1).
    pub methods: u8,
    /// The flag bits of the tracker sample (docs/08 §8.1).
    #[serde(default)]
    pub flags: u16,
    /// The camera frame number, as in `interp_json` of a shot.
    #[serde(default)]
    pub frame_seq: u64,
}

/// The raw camera frame of the samples of a session: the image size and
/// the scale estimate of an `auto` scale (docs/10 §4.2), as the camera
/// path used them. Recompute from raw detections needs them
/// (`stream.meta_json.raw_frame`, docs/16 §5.3).
#[derive(Clone, Copy, Debug, PartialEq, Deserialize, Serialize)]
pub struct RawFrame {
    pub width_px: u32,
    pub height_px: u32,
    pub auto_px_per_mm: f64,
}

/// A retroactive zero correction of stored samples (FR-CAL-014): samples
/// at or after `from_us` (all when `None`) move by (dx, dy).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SampleShift {
    pub from_us: Option<i64>,
    pub dx_mm: f64,
    pub dy_mm: f64,
    /// Session time of the correction. The versions of the events before
    /// it get a copy with Z + Δ (docs/16 §4.7a). `None`: no copies.
    pub applied_us: Option<i64>,
}

/// An audio snippet for a logged sound event (docs/09 §8, FR-SHOT-009),
/// stored as an `audio_snippet` attachment.
#[derive(Clone, Debug)]
pub struct SnippetAttachment {
    /// Station sound event number (`SoundEventView::id`).
    pub sound_event: u64,
    /// Audio candidate id.
    pub candidate_id: u64,
    pub accepted: bool,
    /// Onset on the session clock.
    pub t_us: i64,
    pub rate: u32,
    pub pcm: Vec<i16>,
}

/// One batch of a sensor stream of a commit (FR-SEN-004).
#[derive(Clone)]
pub struct SensorRecords {
    pub stream: Arc<crate::sensors::SensorStream>,
    pub batch: crate::sensors::SensorBatch,
    /// Subtract it from a time of the batch to get session time.
    pub offset_us: i64,
    /// Samples that are lost between the batch before and this one.
    pub lost_before: u64,
}

/// `audio.env.v1`, `sys.perf.v1` and sensor records of a commit
/// (FR-DATA-003, docs/16 §5.3).
#[derive(Clone, Default)]
pub struct StreamRecords {
    pub audio_env: Vec<Timed<AudioEnvRecord>>,
    pub perf: Vec<Timed<SysPerfRecord>>,
    pub sensors: Vec<SensorRecords>,
}

/// One commit of the session actor (NFR-REL-001).
pub struct SaveRequest {
    /// Shared with the rollback state of the actor: one copy for each
    /// commit (OpenSpec change `actor-flush-load`, design D3).
    pub snapshot: Arc<Snapshot>,
    pub points: Vec<RecordedPoint>,
    /// The camera frames that are not in `points`, in time order.
    pub frames: Vec<RecordedFrame>,
    pub shifts: Vec<SampleShift>,
    pub extra: Extra,
    pub snippets: Vec<SnippetAttachment>,
    /// Calibration version changes of the session stream (FR-CAL-015).
    pub calibration_events: Vec<calibration::CalibrationEvent>,
    /// The raw frame of the camera samples (FR-DATA-007).
    pub raw_frame: Option<RawFrame>,
    /// Audio envelope and station performance records (FR-DATA-003).
    pub streams: StreamRecords,
    pub settings: Arc<Settings>,
    /// The `oosst.preset.v1` document that the session engine runs
    /// (FR-MOD-005). The first save writes it to `mode_preset_json`.
    /// `None` takes the built-in preset `snapshot.preset_id`.
    pub preset_json: Option<String>,
    /// A light periodic write (FR-DATA-002, docs/16 §5): only the new
    /// stream samples and the session duration. `None` is a full write.
    pub light: Option<LightWrite>,
}

/// The session values of a light periodic write (FR-DATA-002). The
/// snapshot of its request is the snapshot of the last full write.
#[derive(Clone, Copy, Debug)]
pub struct LightWrite {
    /// The active session time, for `session.duration_us`.
    pub duration_us: i64,
}

impl SaveRequest {
    #[cfg(test)]
    pub fn new(snapshot: Snapshot) -> Self {
        Self {
            snapshot: Arc::new(snapshot),
            points: Vec::new(),
            frames: Vec::new(),
            shifts: Vec::new(),
            extra: Extra::default(),
            snippets: Vec::new(),
            calibration_events: Vec::new(),
            raw_frame: None,
            streams: StreamRecords::default(),
            settings: Arc::new(Settings::default()),
            preset_json: None,
            light: None,
        }
    }
}
