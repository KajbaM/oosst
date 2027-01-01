//! Session snapshot and record views (docs/17 §3.4, §3.6). The snapshot is
//! both the `state` message and the persisted `snapshot_json`: every field
//! added after the first schema has a serde default so older sessions stay
//! readable (A12).

use oosst_core::session::{AuditAction, PhaseKind, SessionSummary, ShotKind, TimerView};
use oosst_core::vision::AimingState;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;
use std::sync::Arc;

mod input;
mod shot;
mod sound;

pub use input::{ClosedPhase, EpisodeKind, EpisodeView, InputView};
pub use shot::{center_shots, previous_shot_us, ShotDelays, ShotEvent, ShotInterp, ShotView};
pub use sound::{SoundEnvelope, SoundEventView, SoundSource};

impl Snapshot {
    /// Moves the aim of the logged sounds in the scope of `plan`. A
    /// rejected sound that the user promotes later then becomes a shot at
    /// the same place as its trace (FR-CAL-011, docs/09 §5.3).
    pub fn move_sound_events(&mut self, plan: &oosst_core::correction::CorrectionPlan) {
        for event in &mut self.sound_events {
            if let (Some(x_mm), Some(y_mm), true) =
                (event.x_mm, event.y_mm, plan.moves_sample(event.t_us))
            {
                event.x_mm = Some(x_mm + plan.dx_mm);
                event.y_mm = Some(y_mm + plan.dy_mm);
            }
        }
    }

    /// The fire mode of `shot`: its own, else the session fire mode when
    /// it is one value (a session stored before the shot labels,
    /// FR-SHOT-015).
    pub fn shot_fire_mode(&self, shot: &ShotView) -> Option<oosst_core::audio::FireMode> {
        shot.fire_mode.or_else(|| {
            self.fire_mode
                .and_then(oosst_core::audio::SessionFireMode::single)
        })
    }

    /// The fire kind of `shot`. A shot without a fire mode in a session
    /// without one counts as live.
    pub fn shot_fire_kind(&self, shot: &ShotView) -> oosst_core::audio::FireKind {
        self.shot_fire_mode(shot)
            .map_or(oosst_core::audio::FireKind::Live, |mode| mode.fire_kind())
    }

    /// The stored shot delays: `shot_delays_us`, else the one delay
    /// `shot_delay_us` of a session stored before this change for both
    /// fire kinds (FR-PAR-014 "Older session with one delay").
    pub fn stored_shot_delays(&self) -> Option<ShotDelays> {
        self.shot_delays_us
            .or(self.shot_delay_us.map(|delay| ShotDelays {
                dry: delay,
                live: delay,
            }))
    }

    /// Gives each shot of an older stored session the values that a reader
    /// needs: the counted values of a session without a summary (its shots
    /// all count with their score, but not a shot outside its window: the
    /// policy can count it as 0), and the session fire mode of a shot
    /// without a fire mode (FR-SHOT-015).
    pub fn label_older_shots(&mut self) {
        if self.summary.is_none() {
            for shot in &mut self.shots {
                if shot.counts_in_statistics() && !shot.out_of_window && shot.counted_tenths == 0 {
                    let shot = Arc::make_mut(shot);
                    shot.counted_int = u32::from(shot.score_int);
                    shot.counted_tenths = u32::from(shot.score_tenths);
                }
            }
        }
        let Some(mode) = self
            .fire_mode
            .and_then(oosst_core::audio::SessionFireMode::single)
        else {
            return;
        };
        for shot in &mut self.shots {
            if shot.fire_mode.is_none() {
                Arc::make_mut(shot).fire_mode = Some(mode);
            }
        }
    }
}

/// Preset phase shown in the UI (label and kind only).
#[derive(Clone, Debug, Default, Deserialize, Serialize)]
pub struct PhaseInfo {
    pub label: String,
    pub kind: Option<PhaseKind>,
    pub shot_kind: Option<ShotKind>,
}

/// Commands the engine accepts right now, found by dry-running them on a
/// copy of the state, so the UI never re-implements the lifecycle rules
/// (A2).
#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(default)]
pub struct SessionActions {
    pub start: bool,
    pub cancel: bool,
    pub pause: bool,
    pub resume: bool,
    pub end: bool,
    pub preview: bool,
    pub sighter: bool,
    pub next_phase: bool,
    pub skip: bool,
    pub target_confirm: bool,
    pub undo: bool,
    /// Changes of a shot: delete, restore, exclude, include and correction.
    /// Older snapshots have no value and keep their form (A12).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub shot_edit: Option<bool>,
    pub discard: bool,
    pub discard_undo: bool,
}

/// Shot edit audit entry (FR-SES-006, FR-SES-011).
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct AuditRecord {
    pub action: AuditAction,
    pub shot_id: u32,
    pub t_us: i64,
    pub applied_unix_ms: u128,
}

#[derive(Clone, Deserialize, Serialize)]
pub struct Snapshot {
    pub session_id: Option<String>,
    pub status: String,
    pub title: String,
    pub target_id: String,
    pub input_mode: String,
    /// Active session time, excluding pauses (FR-SES-010, from the core).
    pub elapsed_us: i64,
    /// The shot delay of a stored session set after the fact (FR-PAR-014);
    /// `None` uses the session settings.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shot_delay_us: Option<i64>,
    /// The shot delay of each fire kind of a stored session set after the
    /// fact (FR-PAR-014); `None` uses the session settings.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shot_delays_us: Option<ShotDelays>,
    /// The metric settings of the session, from its creation (FR-MET-002):
    /// a later change of the station settings does not change them. `None`
    /// in a session stored before 0.8.7.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub metric_settings: Option<oosst_core::metrics::MetricSettings>,
    /// Shared rows: a copy of the snapshot copies pointers, and a changed
    /// shot gets a new allocation (`Arc::make_mut`), so the writer finds
    /// the changed rows by pointer (`shot-work-flat` D5, D6). The JSON is
    /// the same as of `Vec<ShotView>`.
    pub shots: Vec<Arc<ShotView>>,
    /// The number of earlier shots that a bounded `state` message leaves
    /// out (FR-NET-010, docs/17 §3.4). The full snapshot (REST, History)
    /// has 0.
    #[serde(default)]
    pub shots_offset: u32,
    /// The revision of the shot list (FR-NET-010). Each change of the shot
    /// list increments it and sends one `shot.*` message with the new
    /// value (`Actor::emit_shot`). A new session starts at 0.
    #[serde(default)]
    pub shots_revision: u64,
    /// Session zero offset Z added to simulated aims (docs/10 §4.6); camera
    /// sessions keep Z in the camera calibration instead.
    #[serde(default)]
    pub zero_x_mm: f64,
    #[serde(default)]
    pub zero_y_mm: f64,
    /// Audit log of shot placement corrections (FR-CAL-014).
    #[serde(default)]
    pub corrections: Vec<CorrectionRecord>,
    /// Session clock (µs since the session was created, A7): the time base
    /// of every `t_us`, including pauses.
    #[serde(default)]
    pub now_us: i64,
    #[serde(default)]
    pub preset_id: Option<String>,
    #[serde(default)]
    pub preset_name: Option<String>,
    #[serde(default)]
    pub phases: Vec<PhaseInfo>,
    /// Phase timer and windows (docs/17 §3.5 `timer`).
    #[serde(default)]
    pub timer: Option<TimerView>,
    /// Totals per kind, phase and series, ring counts and counters
    /// (FR-SCO-005, FR-SES-007, docs/12 §7).
    #[serde(default)]
    pub summary: Option<SessionSummary>,
    /// Informative final elimination points (FR-MOD-006): the match shot
    /// numbers after which the core emitted an elimination point. A client
    /// that connects late or reloads gets them here. The field is left out
    /// when it is empty, so stored snapshots keep their form (A12).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub elimination_points: Vec<u32>,
    #[serde(default)]
    pub preview: bool,
    #[serde(default)]
    pub sighter: bool,
    /// The kind that a shot gets now, also in the phases of a match. The
    /// field is left out when the session accepts no shots, so stored
    /// snapshots keep their form (A12).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shot_kind: Option<ShotKind>,
    #[serde(default)]
    pub actions: SessionActions,
    #[serde(default)]
    pub audit: Vec<AuditRecord>,
    /// The most recent shot decisions (bounded; counts are in `rejections`).
    #[serde(default)]
    pub sound_events: Vec<SoundEventView>,
    /// The number of earlier sound events that a bounded `state` message
    /// leaves out (FR-NET-011, docs/17 §3.4). The full snapshot has 0.
    #[serde(default)]
    pub sound_events_offset: u32,
    /// Rejected decisions per reason, engine and station gates (A10).
    #[serde(default)]
    pub rejections: BTreeMap<String, u32>,
    /// Shot episodes and stored non-shot episodes (FR-TRK-003).
    #[serde(default)]
    pub episodes: Vec<EpisodeView>,
    /// The number of earlier episodes that a bounded `state` message
    /// leaves out (FR-NET-011, docs/17 §3.4). The full snapshot has 0.
    #[serde(default)]
    pub episodes_offset: u32,
    /// Non-shot episodes shorter than `trace.trace_min_duration_ms`.
    #[serde(default)]
    pub episodes_discarded: u32,
    #[serde(default)]
    pub aiming_state: Option<AimingState>,
    /// The current phase accepts shots (G1 `phase_closed` when false);
    /// `None` without a session engine.
    #[serde(default)]
    pub phase_accepts_shots: Option<bool>,
    /// The zero change that the calibration shots of a quick zero propose
    /// (FR-CAL-018). Left out without a proposal (A12).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub zero_proposal: Option<super::zero_proposal::ZeroProposal>,
    /// The open aiming episode (docs/17 §3.4).
    #[serde(default)]
    pub current_episode_id: Option<u64>,
    /// Effective projectile diameter (FR-SCO-006).
    #[serde(default)]
    pub projectile_mm: Option<f64>,
    /// Shooter, equipment profile and discipline of the session (FR-SES-001).
    #[serde(default)]
    pub shooter_id: Option<String>,
    /// The shooter name at the session start (FR-HUB-006). A later rename
    /// of the shooter does not change it.
    #[serde(default)]
    pub shooter_name: Option<String>,
    #[serde(default)]
    pub equipment_id: Option<String>,
    #[serde(default)]
    pub discipline_id: Option<String>,
    /// Fire mode of the session (FR-SHOT-015): the fire mode of its shots
    /// when all have the same one, `mixed` when they differ, `None`
    /// without a shot. The session actor derives it.
    #[serde(default)]
    pub fire_mode: Option<oosst_core::audio::SessionFireMode>,
    /// Discard commits at this session time unless undone (FR-SES-002).
    #[serde(default)]
    pub discard_at_us: Option<i64>,
    /// Audio snippets stored as attachments (FR-SHOT-009).
    #[serde(default)]
    pub snippets_stored: u32,
    /// Rejected-candidate snippets not stored: the 300-per-session cap
    /// (docs/09 §8, A10).
    #[serde(default)]
    pub snippets_capped: u32,
    /// Snippets dropped because their decision was not logged in time.
    #[serde(default)]
    pub snippets_dropped: u32,
    /// The target-swap break that runs now (FR-MOD-008); left out when no
    /// break runs.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target_swap: Option<TargetSwapView>,
    /// `timer.skip` ended a target-swap break without a scale for the new
    /// target (FR-MOD-008, A10). Left out when it is 0.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub swap_skips_without_scale: u32,
    /// The library did not store the calibration profile of the new target
    /// at a target-swap break (FR-MOD-008, A10). Left out when it is 0.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub swap_profile_failures: u32,
    /// The faces of a session with a target swap, the first one first
    /// (docs/12 §3.4). Left out when the session has one face: its face is
    /// then `session.target_json`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub faces: Vec<SessionFace>,
    /// The targets of all phases of the open session. The target library
    /// refuses a change or a delete of these targets (FR-SCO-008).
    #[serde(skip)]
    pub plan_targets: Vec<String>,
    /// The warnings of the session (A10). Left out when it is empty.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub warnings: Vec<SessionWarning>,
    /// The hole detection of the session (FR-CAL-013, A10). Left out
    /// without a result.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hole_detection: Option<super::hole::HoleDetectionView>,
    /// Session notes, tags and conditions (FR-SES-008, docs/16 §4.3).
    /// Each one is left out when it is empty, so stored snapshots keep
    /// their form (A12).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub notes: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tags: Vec<String>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub conditions: BTreeMap<String, String>,
}

#[allow(clippy::trivially_copy_pass_by_ref)] // serde passes a reference.
fn is_zero(value: &u32) -> bool {
    *value == 0
}

/// A face of a session with a target swap (docs/12 §3.4). It keeps the
/// document that scored the shots, so a later change of a custom target
/// does not change the stored session (A9).
#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
pub struct SessionFace {
    pub target_id: String,
    /// Effective projectile diameter on this face (FR-SCO-006).
    pub projectile_mm: f64,
    /// The target document (docs/07 §3).
    pub target: Value,
}

/// A target-swap break (FR-MOD-008, docs/12 §3.4).
#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
pub struct TargetSwapView {
    pub from: String,
    pub to: String,
    /// The calibration profile of the equipment and the new target; `None`
    /// until it is stored, and in a session without equipment.
    pub profile_id: Option<String>,
    /// The new target has a scale: always in a simulator session, else
    /// when the selected camera has a calibration for the target. Confirm
    /// needs it.
    pub scale: bool,
}

/// A warning of the session (A10).
#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
pub struct SessionWarning {
    /// `swap_without_scale`: `timer.skip` ended a target-swap break
    /// without a scale for the new target. `swap_profile_failed`: the
    /// library did not store the calibration profile of the new target.
    /// `av_drift`: the recoil of the live shots does not start with the
    /// shot sound (FR-SHOT-014).
    pub code: String,
    pub target_id: String,
    pub t_us: i64,
    pub message: String,
    /// `av_drift`: the median time from the shot sound to the recoil, µs.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub delay_us: Option<i64>,
}

/// One applied shot placement correction (FR-CAL-011/014 audit entry).
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct CorrectionRecord {
    pub shot_number: usize,
    pub scope: oosst_core::correction::CorrectionScope,
    pub dx_mm: f64,
    pub dy_mm: f64,
    /// Samples at or after this session time moved; `None` = whole session.
    pub from_us: Option<i64>,
    /// First repositioned shot.
    pub first_shot: usize,
    /// Session time when the correction was applied.
    pub applied_us: i64,
    pub applied_unix_ms: u128,
}

impl CorrectionRecord {
    /// The record as the core uses it for the zero of a shot.
    pub fn applied(&self) -> oosst_core::correction::AppliedCorrection {
        oosst_core::correction::AppliedCorrection {
            delta: oosst_core::AimPosition {
                x_mm: self.dx_mm,
                y_mm: self.dy_mm,
            },
            from_us: self.from_us,
            first_shot: self.first_shot,
            applied_us: self.applied_us,
        }
    }
}

impl Default for Snapshot {
    fn default() -> Self {
        Self {
            session_id: None,
            status: "idle".to_owned(),
            title: String::new(),
            target_id: "issf_10m_air_pistol".to_owned(),
            input_mode: "simulator".to_owned(),
            elapsed_us: 0,
            shot_delay_us: None,
            shot_delays_us: None,
            metric_settings: None,
            shots: Vec::new(),
            shots_offset: 0,
            shots_revision: 0,
            zero_x_mm: 0.0,
            zero_y_mm: 0.0,
            corrections: Vec::new(),
            now_us: 0,
            preset_id: None,
            preset_name: None,
            phases: Vec::new(),
            timer: None,
            summary: None,
            elimination_points: Vec::new(),
            preview: false,
            sighter: false,
            shot_kind: None,
            actions: SessionActions::default(),
            audit: Vec::new(),
            sound_events: Vec::new(),
            sound_events_offset: 0,
            rejections: BTreeMap::new(),
            episodes: Vec::new(),
            episodes_offset: 0,
            episodes_discarded: 0,
            aiming_state: None,
            current_episode_id: None,
            phase_accepts_shots: None,
            zero_proposal: None,
            projectile_mm: None,
            shooter_id: None,
            shooter_name: None,
            equipment_id: None,
            discipline_id: None,
            fire_mode: None,
            discard_at_us: None,
            snippets_stored: 0,
            snippets_capped: 0,
            snippets_dropped: 0,
            target_swap: None,
            swap_skips_without_scale: 0,
            swap_profile_failures: 0,
            faces: Vec::new(),
            plan_targets: Vec::new(),
            warnings: Vec::new(),
            hole_detection: None,
            notes: String::new(),
            tags: Vec::new(),
            conditions: BTreeMap::new(),
        }
    }
}

/// The number of shots in a `state` message, the `welcome` snapshot and
/// the `snapshot` reply (docs/17 §3.4 "the last 20 shots", FR-NET-010).
/// It is not a setting: no user sees it, and docs/17 gives the number.
pub const STATE_SHOTS: usize = 20;

/// The number of episodes and of sound events in a `state` message, the
/// `welcome` snapshot and the `snapshot` reply (FR-NET-011, docs/17 §3.4).
/// It is not a setting, for the same reason as `STATE_SHOTS`.
pub const STATE_EVENTS: usize = 20;

/// Puts a copy of the last `keep` entries of `list` in its place and
/// returns the full list and the number of entries left out.
fn take_last<T: Clone>(list: &mut Vec<T>, keep: usize) -> (Vec<T>, u32) {
    let all = std::mem::take(list);
    let start = all.len().saturating_sub(keep);
    *list = all[start..].to_vec();
    (all, u32::try_from(start).unwrap_or(u32::MAX))
}

impl Snapshot {
    /// The wire form of `state` as JSON text (FR-NET-010, FR-NET-011,
    /// design D1 and D2 of the OpenSpec change `state-bounded-lists`): the
    /// last `STATE_SHOTS` shots, the last `STATE_EVENTS` episodes and sound
    /// events, and their offsets. The full lists move out and back without
    /// a copy; only the last entries are copied. The snapshot keeps all
    /// entries. One serialization, no `Value` tree.
    pub fn wire_json(&mut self) -> std::sync::Arc<str> {
        let (shots, shots_offset) = take_last(&mut self.shots, STATE_SHOTS);
        let (episodes, episodes_offset) = take_last(&mut self.episodes, STATE_EVENTS);
        let (sound_events, sound_offset) = take_last(&mut self.sound_events, STATE_EVENTS);
        self.shots_offset = shots_offset;
        self.episodes_offset = episodes_offset;
        self.sound_events_offset = sound_offset;
        let text = serde_json::to_string(&*self).unwrap_or_else(|_| "null".to_owned());
        self.shots = shots;
        self.episodes = episodes;
        self.sound_events = sound_events;
        self.shots_offset = 0;
        self.episodes_offset = 0;
        self.sound_events_offset = 0;
        text.into()
    }

    /// `wire_json` as a `Value`, for the `welcome` of a station without a
    /// `state` message yet, and for tests.
    pub fn wire_value(&mut self) -> Value {
        serde_json::from_str(&self.wire_json()).unwrap_or(Value::Null)
    }

    /// Applies a metadata change (FR-SES-008). A field that the patch
    /// does not give keeps its value. The caller validates the patch.
    pub fn apply_meta(&mut self, patch: oosst_core::session::SessionMetaPatch) {
        if let Some(title) = patch.title {
            self.title = title;
        }
        if let Some(notes) = patch.notes {
            self.notes = notes;
        }
        if let Some(tags) = patch.tags {
            self.tags = tags;
        }
        if let Some(conditions) = patch.conditions {
            self.conditions = conditions;
        }
    }

    /// The metadata fields as JSON (`PATCH /api/v1/sessions/{id}`).
    pub fn meta_json(&self) -> Value {
        serde_json::json!({"id": self.session_id, "title": self.title, "notes": self.notes,
            "tags": self.tags, "conditions": self.conditions,
            "shooter_id": self.shooter_id, "shooter_name": self.shooter_name})
    }
}

pub fn unix_ms() -> u128 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_millis())
}
