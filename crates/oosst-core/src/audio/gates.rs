//! Classification gates G1–G7 (FR-SHOT-004, docs/09 §5), rejection reasons
//! (docs/09 §5.3) and audio presets (docs/09 §5.1a).
//!
//! Every enabled stage is evaluated in order; the first failing stage is
//! the rejection reason. All stages are evaluated (and reported) even after
//! a failure, so the event log and a what-if replay can show them.
//! G1 (session state), G4 (aiming context) and G7 (motion) are inputs the
//! station derives from the session and camera history with the pure
//! helpers in [`super::context`]. One gate set `shot.gates.*` applies to all
//! shots; G7 checks only a candidate with the fire mode `cartridge`. G6 uses
//! the best similarity of the live or dry label ([`super::classify`]).

use super::onset::Candidate;
use crate::settings::{AudioPreset, FireKind, GateSet, Settings};
use serde::{Deserialize, Serialize};

/// Fire mode of a shot (docs/16 `session.fire_mode`): `dry` for a dry
/// shot, else the fire mode of the equipment profile (FR-SHOT-015).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FireMode {
    #[default]
    Dry,
    Air,
    Cartridge,
}

impl FireMode {
    pub const ALL: [FireMode; 3] = [FireMode::Dry, FireMode::Air, FireMode::Cartridge];

    pub fn as_str(self) -> &'static str {
        match self {
            FireMode::Dry => "dry",
            FireMode::Air => "air",
            FireMode::Cartridge => "cartridge",
        }
    }

    /// `shot.delay_us.<fire_kind>` of the fire kind of this fire mode
    /// (FR-SHOT-007): `dry` for `dry`, else `live`.
    pub fn delay_us(self, settings: &Settings) -> i64 {
        i64::from(settings.shot.delay_us.get(self.fire_kind()))
    }
}

/// Rejection reasons, the normative enum of `sound_event.reason`
/// (docs/09 §5.3).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RejectReason {
    NoSession,
    Paused,
    Preview,
    PhaseClosed,
    Level,
    Rise,
    Refractory,
    NotAiming,
    RelativeLevel,
    Fingerprint,
    NoRecoil,
    OutOfWindow,
    DeviceLost,
    ManualReject,
}

impl RejectReason {
    pub fn as_str(self) -> &'static str {
        match self {
            RejectReason::NoSession => "no_session",
            RejectReason::Paused => "paused",
            RejectReason::Preview => "preview",
            RejectReason::PhaseClosed => "phase_closed",
            RejectReason::Level => "level",
            RejectReason::Rise => "rise",
            RejectReason::Refractory => "refractory",
            RejectReason::NotAiming => "not_aiming",
            RejectReason::RelativeLevel => "relative_level",
            RejectReason::Fingerprint => "fingerprint",
            RejectReason::NoRecoil => "no_recoil",
            RejectReason::OutOfWindow => "out_of_window",
            RejectReason::DeviceLost => "device_lost",
            RejectReason::ManualReject => "manual_reject",
        }
    }
}

/// Outcome of one stage.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GateStatus {
    Pass,
    Fail,
    /// Switched off.
    Off,
    /// On but not applicable (G5 before 3 accepted shots, G6 without a
    /// fingerprint, G7 for a candidate that is not `cartridge`).
    Skipped,
}

/// G1 input: what the session allows at the shot time.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SessionGate {
    Accepting,
    NoSession,
    Paused,
    Preview,
    PhaseClosed,
}

/// G4 input: the aiming context at the shot time (see
/// [`super::context::aiming_context`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AimingContext {
    Aiming,
    NotAiming,
    /// No camera data at decision time (`device_lost`).
    DeviceLost,
}

/// G7 input: recoil evidence after the shot (see
/// [`super::context::motion_evidence`]).
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum MotionEvidence {
    /// (a) raw detection speed above `shot.confirm_speed_mm_s`.
    Speed { mm_s: f64 },
    /// (b) consecutive rejected or lost frames after ≥ 100 ms tracking.
    LostAfterTracking { frames: u32 },
    /// Neither; `max_speed_mm_s` is the fastest raw motion seen.
    None { max_speed_mm_s: f64 },
}

impl MotionEvidence {
    pub fn confirmed(&self) -> bool {
        !matches!(self, MotionEvidence::None { .. })
    }
}

/// Gate parameters for a candidate of one fire mode (docs/09 §5,
/// appendix A).
#[derive(Clone, Debug, PartialEq)]
pub struct GateParams {
    /// The fire mode of the candidate (G7 checks only `cartridge`).
    pub fire_mode: FireMode,
    pub gates: GateSet,
    pub max_rise_ms: f64,
    pub refractory_us: i64,
    /// The longest refractory time in a rapid-fire window: the default of
    /// `audio.refractory_ms` (FR-TRK-006).
    pub rapid_refractory_us: i64,
    pub rel_margin_db: f64,
    pub fingerprint_min: f64,
}

impl GateParams {
    /// Parameters of a candidate of `mode`. Presets force stages on
    /// (docs/09 §5.1a): `ultra_sensitive` G4 and G6, `live_cartridge` G7.
    pub fn from_settings(settings: &Settings, mode: FireMode) -> Self {
        let mut gates = settings.shot.gates.clone();
        match settings.audio.preset {
            AudioPreset::UltraSensitive => {
                gates.aiming = true;
                gates.fingerprint = true;
            }
            AudioPreset::LiveCartridge => gates.recoil = true,
            AudioPreset::Standard | AudioPreset::Custom => {}
        }
        Self {
            fire_mode: mode,
            gates,
            max_rise_ms: settings.audio.max_rise_ms,
            refractory_us: i64::from(settings.audio.refractory_ms) * 1000,
            rapid_refractory_us: i64::from(Settings::default().audio.refractory_ms) * 1000,
            rel_margin_db: settings.audio.rel_margin_db,
            fingerprint_min: settings.audio.fingerprint_min,
        }
    }

    /// True when G7 checks the candidate: G7 is on and the fire mode is
    /// `cartridge`. The decision timing waits for the confirmation window
    /// only then (FR-SHOT-006).
    pub fn checks_recoil(&self) -> bool {
        self.gates.recoil && self.fire_mode == FireMode::Cartridge
    }
}

/// The level of one accepted shot.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Level {
    onset_us: i64,
    kind: FireKind,
    peak_db: f64,
}

/// What the user says about the sound of a decision: a deleted shot is not
/// an own shot, and a rejected sound that the user counts as a shot is one.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SoundVerdict {
    /// The onset of the sound, on the clock of [`GateInputs::onset_us`].
    pub onset_us: i64,
    pub kind: FireKind,
    pub peak_db: f64,
    /// The sound is a shot of the user.
    pub own_shot: bool,
}

/// Accepted shots of the current session, for G3 and G5.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct AcceptedHistory {
    last_onset_us: Option<i64>,
    /// In onset order.
    levels: Vec<Level>,
    /// The first sound of the current microphone, when the microphone
    /// changed in the session.
    levels_from_us: Option<i64>,
}

impl AcceptedHistory {
    /// G5 needs this many accepted shots.
    pub const MIN_SHOTS: usize = 3;
    /// G5 compares with this many shots at most.
    const LAST_SHOTS: usize = 5;

    pub fn record(&mut self, onset_us: i64, kind: FireKind, peak_db: f64) {
        self.last_onset_us = Some(onset_us);
        self.add_level(Level {
            onset_us,
            kind,
            peak_db,
        });
    }

    fn add_level(&mut self, level: Level) {
        let at = self
            .levels
            .partition_point(|other| other.onset_us <= level.onset_us);
        self.levels.insert(at, level);
    }

    /// Applies a verdict of the user to the levels of G5. A verdict can come
    /// two times. A sound of an earlier microphone does not come back. G3
    /// keeps its last onset: the sound was there.
    pub fn judge(&mut self, verdict: &SoundVerdict) {
        self.levels
            .retain(|level| level.onset_us != verdict.onset_us);
        let this_microphone = self
            .levels_from_us
            .is_none_or(|from_us| verdict.onset_us >= from_us);
        if verdict.own_shot && this_microphone {
            self.add_level(Level {
                onset_us: verdict.onset_us,
                kind: verdict.kind,
                peak_db: verdict.peak_db,
            });
        }
    }

    pub fn last_onset_us(&self) -> Option<i64> {
        self.last_onset_us
    }

    /// The median of the last 5 levels of `levels`, once 3 exist.
    fn median(levels: impl DoubleEndedIterator<Item = f64>) -> Option<f64> {
        let mut values: Vec<f64> = levels.rev().take(Self::LAST_SHOTS).collect();
        if values.len() < Self::MIN_SHOTS {
            return None;
        }
        values.sort_unstable_by(f64::total_cmp);
        let mid = values.len() / 2;
        Some(if values.len() % 2 == 1 {
            values[mid]
        } else {
            (values[mid - 1] + values[mid]) / 2.0
        })
    }

    /// The median `peak_db` that G5 compares a candidate of the fire kind
    /// `kind` with (docs/09 §5):
    ///
    /// - the last 5 accepted shots of this fire kind, once 3 exist;
    /// - else `None` for a candidate that matches a taught fingerprint
    ///   (`taught`): a dry click is much quieter than the live shots before
    ///   it;
    /// - else the last 5 accepted shots, once 3 exist. A quiet neighbour
    ///   shot can have the label of the other fire kind.
    pub fn reference_peak_db(&self, kind: FireKind, taught: bool) -> Option<f64> {
        let own = self.levels.iter().filter(|level| level.kind == kind);
        Self::median(own.map(|level| level.peak_db)).or_else(|| {
            if taught {
                return None;
            }
            Self::median(self.levels.iter().map(|level| level.peak_db))
        })
    }

    /// Forgets the levels of the accepted shots, because the sound at
    /// `from_us` came from another microphone, which gives other levels. G5
    /// is `skipped` until 3 new shots are accepted. The onset of the last
    /// shot stays for G3.
    pub fn forget_levels(&mut self, from_us: i64) {
        *self = Self {
            last_onset_us: self.last_onset_us,
            levels: Vec::new(),
            levels_from_us: Some(from_us),
        };
    }

    pub fn reset(&mut self) {
        *self = Self::default();
    }
}

/// Inputs of one gate evaluation.
#[derive(Clone, Copy, Debug)]
pub struct GateInputs<'a> {
    pub session: SessionGate,
    pub candidate: &'a Candidate,
    /// Onset on the session or station clock, µs (G3 compares onsets).
    pub onset_us: i64,
    /// The shot is in a rapid-fire window (FR-TRK-006): G3 waits at most
    /// [`GateParams::rapid_refractory_us`].
    pub rapid_fire: bool,
    pub history: &'a AcceptedHistory,
    /// The best similarity of the taught fingerprints
    /// ([`super::classify::Label::best_similarity`]); `None` without a
    /// fingerprint.
    pub similarity: Option<f64>,
    pub aiming: AimingContext,
    /// `None` when G7 could not be evaluated (no camera data).
    pub motion: Option<MotionEvidence>,
}

/// Result of [`evaluate`].
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct GateDecision {
    /// G1..G7 in order.
    pub statuses: [GateStatus; 7],
    /// First failing stage's reason; `None` = accepted.
    pub reason: Option<RejectReason>,
    /// The best fingerprint similarity, whenever a fingerprint exists.
    pub similarity: Option<f64>,
    /// Human-readable explanation of the reason (English, for logs).
    pub detail: String,
}

impl GateDecision {
    pub const NAMES: [&'static str; 7] = ["G1", "G2", "G3", "G4", "G5", "G6", "G7"];

    pub fn accepted(&self) -> bool {
        self.reason.is_none()
    }

    /// Replaces an accepted decision with a later rejection (for example
    /// by the session actor) without changing the stage statuses.
    pub fn reject(&mut self, reason: RejectReason, detail: impl Into<String>) {
        self.reason = Some(reason);
        self.detail = detail.into();
    }
}

/// Evaluates G1–G7 (docs/09 §5).
pub fn evaluate(params: &GateParams, inputs: &GateInputs<'_>) -> GateDecision {
    let gates = &params.gates;
    let features = &inputs.candidate.features;
    let mut statuses = [GateStatus::Off; 7];
    let mut failures: [Option<(RejectReason, String)>; 7] = Default::default();
    let mut set =
        |stage: usize, enabled: bool, outcome: Option<Result<(), (RejectReason, String)>>| {
            statuses[stage] = match (enabled, outcome) {
                (false, _) => GateStatus::Off,
                (true, None) => GateStatus::Skipped,
                (true, Some(Ok(()))) => GateStatus::Pass,
                (true, Some(Err(failure))) => {
                    failures[stage] = Some(failure);
                    GateStatus::Fail
                }
            };
        };

    // G1 session state.
    set(
        0,
        gates.session,
        Some(match inputs.session {
            SessionGate::Accepting => Ok(()),
            SessionGate::NoSession => {
                Err((RejectReason::NoSession, "No running camera session".into()))
            }
            SessionGate::Paused => Err((RejectReason::Paused, "Session is paused".into())),
            SessionGate::Preview => Err((RejectReason::Preview, "Preview mode".into())),
            SessionGate::PhaseClosed => Err((
                RejectReason::PhaseClosed,
                "The current phase does not accept shots".into(),
            )),
        }),
    );

    // G2 level and rise.
    let level = if features.peak_db + 1e-9 < inputs.candidate.threshold_db {
        Err((
            RejectReason::Level,
            format!(
                "Peak {:.1} dBFS below the trigger level {:.1} dBFS",
                features.peak_db, inputs.candidate.threshold_db
            ),
        ))
    } else if features.rise_ms > params.max_rise_ms {
        Err((
            RejectReason::Rise,
            format!(
                "Rise {:.2} ms is slower than {:.2} ms (not impulsive)",
                features.rise_ms, params.max_rise_ms
            ),
        ))
    } else {
        Ok(())
    };
    set(1, gates.level, Some(level));

    // G3 refractory.
    let refractory_us = if inputs.rapid_fire {
        params.refractory_us.min(params.rapid_refractory_us)
    } else {
        params.refractory_us
    };
    let refractory = match inputs.history.last_onset_us() {
        Some(last) if inputs.onset_us - last < refractory_us => Err((
            RejectReason::Refractory,
            format!(
                "{:.0} ms after the last accepted shot (refractory {} ms)",
                (inputs.onset_us - last) as f64 / 1000.0,
                refractory_us / 1000
            ),
        )),
        _ => Ok(()),
    };
    set(2, gates.refractory, Some(refractory));

    // G4 aiming context.
    set(
        3,
        gates.aiming,
        Some(match inputs.aiming {
            AimingContext::Aiming => Ok(()),
            AimingContext::NotAiming => Err((
                RejectReason::NotAiming,
                "Not aiming at the target at the shot".into(),
            )),
            AimingContext::DeviceLost => Err((
                RejectReason::DeviceLost,
                "No camera data at decision time".into(),
            )),
        }),
    );

    // G5 relative level.
    let taught = inputs
        .similarity
        .is_some_and(|value| value >= params.fingerprint_min);
    let reference = inputs
        .history
        .reference_peak_db(params.fire_mode.fire_kind(), taught);
    let relative = reference.map(|median| {
        if features.peak_db >= median - params.rel_margin_db {
            Ok(())
        } else {
            Err((
                RejectReason::RelativeLevel,
                format!(
                    "Peak {:.1} dBFS is {:.1} dB below the recent shots' median {:.1} dBFS",
                    features.peak_db,
                    median - features.peak_db,
                    median
                ),
            ))
        }
    });
    set(4, gates.relative_level, relative);

    // G6 fingerprint: the best similarity of the taught fire kinds.
    let similarity = inputs.similarity;
    let fingerprint = similarity.map(|value| {
        if value >= params.fingerprint_min {
            Ok(())
        } else {
            Err((
                RejectReason::Fingerprint,
                format!(
                    "Fingerprint similarity {value:.2} below {:.2}",
                    params.fingerprint_min
                ),
            ))
        }
    });
    set(5, gates.fingerprint, fingerprint);

    // G7 motion confirmation, only for a `cartridge` candidate.
    let motion = match inputs.motion {
        Some(evidence) if evidence.confirmed() => Ok(()),
        Some(MotionEvidence::None { max_speed_mm_s }) => Err((
            RejectReason::NoRecoil,
            format!("No recoil motion after the shot (max {max_speed_mm_s:.0} mm/s)"),
        )),
        _ => Err((
            RejectReason::NoRecoil,
            "No camera motion data after the shot".into(),
        )),
    };
    set(
        6,
        gates.recoil,
        (params.fire_mode == FireMode::Cartridge).then_some(motion),
    );

    let (reason, detail) = failures
        .into_iter()
        .flatten()
        .next()
        .map_or((None, "Shot accepted".to_owned()), |(reason, detail)| {
            (Some(reason), detail)
        });
    GateDecision {
        statuses,
        reason,
        similarity,
        detail,
    }
}

/// Merge patch that selects `preset` and writes its bundle (docs/09
/// §5.1a). `standard` restores the §10 values; `custom` only switches the
/// label. Apply it with [`Settings::apply_patch`].
pub fn preset_patch(preset: AudioPreset) -> serde_json::Value {
    let defaults = Settings::default();
    let name = serde_json::to_value(preset).unwrap_or(serde_json::Value::Null);
    if preset == AudioPreset::Custom {
        return serde_json::json!({"audio": {"preset": name}});
    }
    let mut gates = defaults.shot.gates.clone();
    let (abs, snr, rise, refractory) = match preset {
        AudioPreset::UltraSensitive => {
            gates.aiming = true;
            gates.fingerprint = true;
            (-50.0, 12.0, 5.0, defaults.audio.refractory_ms)
        }
        AudioPreset::LiveCartridge => {
            gates.recoil = true;
            (
                -20.0,
                defaults.audio.snr_margin_db,
                defaults.audio.max_rise_ms,
                800,
            )
        }
        AudioPreset::Standard | AudioPreset::Custom => (
            defaults.audio.abs_threshold_db,
            defaults.audio.snr_margin_db,
            defaults.audio.max_rise_ms,
            defaults.audio.refractory_ms,
        ),
    };
    serde_json::json!({
        "audio": {
            "preset": name,
            "abs_threshold_db": abs,
            "snr_margin_db": snr,
            "max_rise_ms": rise,
            "refractory_ms": refractory,
        },
        "shot": {"gates": gates},
    })
}

/// If the change from `current` to `next` leaves the audio preset: a value
/// of its bundle ([`preset_patch`]) changes, and the preset does not. The
/// preset is then `custom` (FR-PAR-009, docs/09 §5.1a).
pub fn leaves_preset(current: &Settings, next: &Settings) -> bool {
    let bundle = |settings: &Settings| {
        let audio = &settings.audio;
        (
            audio.abs_threshold_db,
            audio.snr_margin_db,
            audio.max_rise_ms,
            audio.refractory_ms,
            settings.shot.gates.clone(),
        )
    };
    next.audio.preset == current.audio.preset
        && next.audio.preset != AudioPreset::Custom
        && bundle(current) != bundle(next)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::audio::features::Features;

    pub(crate) fn candidate(peak_db: f64, rise_ms: f64) -> Candidate {
        Candidate {
            trigger_index: 0,
            onset_index: 0,
            peak_index: 0,
            noise_floor_db: Some(-70.0),
            threshold_db: -30.0,
            features: Features {
                peak_db,
                rise_ms,
                decay_ms: 10.0,
                crest: 5.0,
                bands_db: [
                    Some(-20.0),
                    Some(-10.0),
                    Some(-3.0),
                    Some(-6.0),
                    Some(-15.0),
                ],
                centroid_hz: 3000.0,
                zcr: 5.0,
                snr_db: peak_db + 70.0,
            },
        }
    }

    fn inputs<'a>(candidate: &'a Candidate, history: &'a AcceptedHistory) -> GateInputs<'a> {
        GateInputs {
            session: SessionGate::Accepting,
            candidate,
            onset_us: 10_000_000,
            rapid_fire: false,
            history,
            similarity: None,
            aiming: AimingContext::Aiming,
            motion: None,
        }
    }

    fn params(mode: FireMode) -> GateParams {
        GateParams::from_settings(&Settings::default(), mode)
    }

    /// "Clean shot": a dry candidate, then a live candidate with the fire
    /// mode `air`, with the default gates and no accepted shots.
    #[test]
    fn fr_shot_004_clean_shot_passes_and_unapplicable_stages_are_skipped() {
        let candidate = candidate(-10.0, 0.5);
        let history = AcceptedHistory::default();
        use GateStatus::*;
        for mode in [FireMode::Dry, FireMode::Air] {
            let decision = evaluate(&params(mode), &inputs(&candidate, &history));
            assert!(decision.accepted(), "{decision:?}");
            assert_eq!(decision.detail, "Shot accepted");
            assert_eq!(
                decision.statuses,
                [Pass, Pass, Pass, Pass, Skipped, Off, Skipped],
                "{mode:?}"
            );
            assert_eq!(decision.similarity, None);
        }
    }

    /// One gate set with plain names and the defaults of 2026-12-16.
    #[test]
    fn fr_shot_004_one_gate_set_with_the_new_defaults() {
        let settings = Settings::default();
        let gates = &settings.shot.gates;
        assert!(gates.session && gates.level && gates.refractory);
        assert!(gates.aiming && gates.relative_level);
        assert!(!gates.fingerprint);
        assert!(gates.recoil);
        assert_eq!(
            serde_json::to_value(gates).expect("json"),
            serde_json::json!({
                "session": true, "level": true, "refractory": true, "aiming": true,
                "relative_level": true, "fingerprint": false, "recoil": true
            })
        );
        // Each fire mode uses the same gate set; G7 checks only cartridge.
        for mode in FireMode::ALL {
            let params = GateParams::from_settings(&settings, mode);
            assert_eq!(&params.gates, gates);
            assert_eq!(params.checks_recoil(), mode == FireMode::Cartridge);
        }
        // The schema gives the stage code of each key, in field order.
        let schema = Settings::schema();
        let codes: Vec<(String, String)> = ["session", "level", "refractory", "aiming"]
            .into_iter()
            .chain(["relative_level", "fingerprint", "recoil"])
            .map(|key| {
                let node = Settings::leaf_schema(&format!("shot.gates.{key}")).expect("leaf");
                let code = node["x-oosst-gate"].as_str().unwrap_or_default().to_owned();
                (key.to_owned(), code)
            })
            .collect();
        assert!(schema.to_string().contains("x-oosst-gate"));
        for (index, (key, code)) in codes.iter().enumerate() {
            assert_eq!(code, GateDecision::NAMES[index], "{key}");
        }
        // The old per-fire-mode keys are refused (deny_unknown_fields).
        let old = serde_json::json!({"shot": {"gates": {"dry": {"G1": true}}}});
        assert!(settings.apply_patch(&old).is_err());
    }

    #[test]
    fn fr_shot_004_first_failing_stage_is_the_reason() {
        let candidate = candidate(-10.0, 6.0);
        let history = AcceptedHistory::default();
        let mut input = inputs(&candidate, &history);
        input.session = SessionGate::Paused;
        input.aiming = AimingContext::NotAiming;
        let decision = evaluate(&params(FireMode::Air), &input);
        assert_eq!(decision.reason, Some(RejectReason::Paused));
        // Every stage is still reported.
        assert_eq!(decision.statuses[1], GateStatus::Fail);
        assert_eq!(decision.statuses[3], GateStatus::Fail);
        // With G1 off the next failure (rise) is the reason.
        let mut settings = Settings::default();
        settings.shot.gates.session = false;
        let decision = evaluate(&GateParams::from_settings(&settings, FireMode::Air), &input);
        assert_eq!(decision.reason, Some(RejectReason::Rise));
        assert_eq!(decision.statuses[0], GateStatus::Off);
        assert!(
            decision.detail.contains("Rise 6.00 ms"),
            "{}",
            decision.detail
        );
        for (session, reason) in [
            (SessionGate::NoSession, RejectReason::NoSession),
            (SessionGate::Preview, RejectReason::Preview),
            (SessionGate::PhaseClosed, RejectReason::PhaseClosed),
        ] {
            input.session = session;
            assert_eq!(
                evaluate(&params(FireMode::Air), &input).reason,
                Some(reason)
            );
        }
    }

    #[test]
    fn fr_shot_004_level_gate_checks_peak_against_the_trigger_level() {
        let candidate = candidate(-31.0, 0.5);
        let history = AcceptedHistory::default();
        let decision = evaluate(&params(FireMode::Dry), &inputs(&candidate, &history));
        assert_eq!(decision.reason, Some(RejectReason::Level));
    }

    /// AT-SHOT-03 at gate level: aiming state NO_TARGET.
    #[test]
    fn fr_shot_004_at_shot_03_not_aiming_and_device_lost() {
        let candidate = candidate(-10.0, 0.5);
        let history = AcceptedHistory::default();
        let mut input = inputs(&candidate, &history);
        input.aiming = AimingContext::NotAiming;
        assert_eq!(
            evaluate(&params(FireMode::Dry), &input).reason,
            Some(RejectReason::NotAiming)
        );
        input.aiming = AimingContext::DeviceLost;
        assert_eq!(
            evaluate(&params(FireMode::Dry), &input).reason,
            Some(RejectReason::DeviceLost)
        );
    }

    /// A value at the limit of a gate passes.
    #[test]
    fn fr_shot_004_the_limits_of_the_gates_pass() {
        let params = params(FireMode::Dry);
        let mut history = AcceptedHistory::default();
        let judge = |sound: &Candidate, history: &AcceptedHistory| {
            evaluate(&params, &inputs(sound, history)).reason
        };
        // G2: the trigger level, and the longest rise.
        assert_eq!(judge(&candidate(-30.0, 0.5), &history), None);
        let level = Some(RejectReason::Level);
        assert_eq!(judge(&candidate(-30.001, 0.5), &history), level);
        let rise = params.max_rise_ms;
        assert_eq!(judge(&candidate(-10.0, rise), &history), None);
        let slow = Some(RejectReason::Rise);
        assert_eq!(judge(&candidate(-10.0, rise + 0.001), &history), slow);
        // G3: the sound is at 10 s.
        let sound = candidate(-10.0, 0.5);
        history.record(10_000_000 - params.refractory_us, FireKind::Dry, -10.0);
        assert_eq!(judge(&sound, &history), None);
        history.record(10_000_001 - params.refractory_us, FireKind::Dry, -10.0);
        let early = Some(RejectReason::Refractory);
        assert_eq!(judge(&sound, &history), early);
        // G5: the quietest level.
        history.reset();
        for onset_us in 1..=3 {
            history.record(onset_us, FireKind::Dry, -8.0);
        }
        let quietest = -8.0 - params.rel_margin_db;
        assert_eq!(judge(&candidate(quietest, 0.5), &history), None);
        let quiet = Some(RejectReason::RelativeLevel);
        assert_eq!(judge(&candidate(quietest - 0.001, 0.5), &history), quiet);
        // G6: the least similarity. A later rejection keeps the statuses.
        let mut input = inputs(&sound, &history);
        input.similarity = Some(params.fingerprint_min);
        let mut decision = evaluate(&params, &input);
        assert!(decision.accepted());
        decision.reject(RejectReason::NoRecoil, "later");
        assert_eq!(decision.reason, Some(RejectReason::NoRecoil));
        assert_eq!(decision.detail, "later");
    }

    /// G5 compares with the median of the last 5 levels, once 3 exist. An
    /// even number has the mean of its two middle levels.
    #[test]
    fn fr_shot_004_the_median_of_the_accepted_levels() {
        let mut history = AcceptedHistory::default();
        let mut add = |onset_us, peak_db| {
            history.record(onset_us, FireKind::Live, peak_db);
            history.reference_peak_db(FireKind::Live, false)
        };
        assert_eq!(add(1, -10.0), None);
        assert_eq!(add(2, -2.0), None);
        assert_eq!(add(3, -6.0), Some(-6.0));
        assert_eq!(add(4, -3.0), Some(-4.5));
        assert_eq!(add(5, -20.0), Some(-6.0));
        // The level of -10 dB is not one of the last 5.
        assert_eq!(add(6, -1.0), Some(-3.0));
    }

    /// AT-SHOT-04: neighbour 15 dB below the median of the last 5.
    #[test]
    fn fr_shot_004_at_shot_04_quieter_neighbour_is_relative_level() {
        let mut history = AcceptedHistory::default();
        let quiet = candidate(-25.0, 0.5);
        assert_eq!(history.reference_peak_db(FireKind::Dry, false), None);
        for (index, peak) in [-12.0, -40.0, -9.0, -11.0, -10.0, -10.5].iter().enumerate() {
            history.record(index as i64 * 1_000_000, FireKind::Dry, *peak);
        }
        // Last five: -40, -9, -11, -10, -10.5 → median -10.5.
        assert_eq!(history.reference_peak_db(FireKind::Dry, false), Some(-10.5));
        let decision = evaluate(&params(FireMode::Dry), &inputs(&quiet, &history));
        assert_eq!(decision.reason, Some(RejectReason::RelativeLevel));
        assert!(
            decision.detail.contains("14.5 dB below"),
            "{}",
            decision.detail
        );
        // 11 dB below passes with the 12 dB margin.
        let ok = candidate(-21.5, 0.5);
        assert!(evaluate(&params(FireMode::Dry), &inputs(&ok, &history)).accepted());
        // With G5 off the quiet one passes too.
        let mut settings = Settings::default();
        settings.shot.gates.relative_level = false;
        let decision = evaluate(
            &GateParams::from_settings(&settings, FireMode::Dry),
            &inputs(&quiet, &history),
        );
        assert!(decision.accepted());
        // Another microphone: no reference level, but G3 still applies.
        history.forget_levels(6_000_000);
        let decision = evaluate(&params(FireMode::Dry), &inputs(&quiet, &history));
        assert_eq!(decision.statuses[4], GateStatus::Skipped);
        assert!(history.last_onset_us().is_some());
        history.reset();
        assert_eq!(history.last_onset_us(), None);
    }

    /// FR-SHOT-004 "Deleted loud sounds": two loud sounds of a neighbour
    /// were accepted. After the user deletes them, they do not reject the
    /// quieter own shots.
    #[test]
    fn fr_shot_004_the_verdict_of_the_user_changes_the_levels() {
        let verdict = |onset_us, peak_db, own_shot| SoundVerdict {
            onset_us,
            kind: FireKind::Dry,
            peak_db,
            own_shot,
        };
        let median = |history: &AcceptedHistory| history.reference_peak_db(FireKind::Dry, false);
        let mut history = AcceptedHistory::default();
        for (onset_us, peak) in [(1, -5.0), (2, -6.0), (3, -22.0)] {
            history.record(onset_us, FireKind::Dry, peak);
        }
        assert_eq!(median(&history), Some(-6.0));
        for _ in 0..2 {
            history.judge(&verdict(1, -5.0, false));
            history.judge(&verdict(2, -6.0, false));
        }
        assert_eq!(median(&history), None);
        assert_eq!(history.last_onset_us(), Some(3));
        // Two rejected own shots count as shots now, each one time.
        for _ in 0..2 {
            history.judge(&verdict(4, -23.0, true));
            history.judge(&verdict(5, -21.0, true));
        }
        assert_eq!(median(&history), Some(-22.0));
        // The restore of a shot of an earlier microphone adds no level.
        history.forget_levels(6);
        for (onset_us, peak) in [(6, -30.0), (7, -31.0)] {
            history.record(onset_us, FireKind::Dry, peak);
        }
        history.judge(&verdict(1, -5.0, true));
        assert_eq!(median(&history), None);
        history.record(8, FireKind::Dry, -32.0);
        assert_eq!(median(&history), Some(-31.0));
    }

    /// FR-SHOT-004 "Dry clicks after live shots": a taught dry click is
    /// compared with the dry clicks. A quiet sound that matches no taught
    /// shot is still compared with all accepted shots.
    #[test]
    fn fr_shot_004_fr_shot_015_g5_compares_shots_of_the_same_fire_kind() {
        let mut history = AcceptedHistory::default();
        for index in 0..5 {
            history.record(index * 1_000_000, FireKind::Live, -2.0);
        }
        let click = candidate(-16.0, 0.5);
        let mut input = inputs(&click, &history);
        input.similarity = Some(0.9);
        let decision = evaluate(&params(FireMode::Dry), &input);
        assert!(decision.accepted(), "{decision:?}");
        assert_eq!(decision.statuses[4], GateStatus::Skipped);
        // The neighbour shot: it is nearer to the dry click than to the own
        // live shot, but it matches none.
        for similarity in [None, Some(0.2)] {
            input.similarity = similarity;
            let decision = evaluate(&params(FireMode::Dry), &input);
            assert_eq!(decision.reason, Some(RejectReason::RelativeLevel));
        }
        input.similarity = Some(0.9);
        let decision = evaluate(&params(FireMode::Air), &input);
        assert_eq!(decision.reason, Some(RejectReason::RelativeLevel));
        // With 3 dry clicks, a much quieter sound is below their level.
        let mut history = history.clone();
        for index in 5..8 {
            history.record(index * 1_000_000, FireKind::Dry, -16.0);
        }
        let mut input = inputs(&click, &history);
        input.similarity = Some(0.2);
        let decision = evaluate(&params(FireMode::Dry), &input);
        assert_eq!(decision.statuses[4], GateStatus::Pass);
        let quieter = candidate(-29.0, 0.5);
        let mut input = inputs(&quieter, &history);
        input.similarity = Some(0.9);
        let decision = evaluate(&params(FireMode::Dry), &input);
        assert_eq!(decision.reason, Some(RejectReason::RelativeLevel));
    }

    /// AT-SHOT-05: a second click 120 ms after an accepted shot.
    #[test]
    fn fr_shot_004_at_shot_05_echo_within_refractory() {
        let mut history = AcceptedHistory::default();
        history.record(10_000_000 - 120_000, FireKind::Dry, -10.0);
        let candidate = candidate(-10.0, 0.5);
        let decision = evaluate(&params(FireMode::Dry), &inputs(&candidate, &history));
        assert_eq!(decision.reason, Some(RejectReason::Refractory));
        assert!(decision.detail.starts_with("120 ms"), "{}", decision.detail);
        history.record(10_000_000 - 500_000, FireKind::Dry, -10.0);
        assert!(evaluate(&params(FireMode::Dry), &inputs(&candidate, &history)).accepted());
    }

    /// FR-TRK-006: the shots of a rapid-fire window can come faster than the
    /// refractory time of the preset `live_cartridge`. A shorter setting
    /// stays.
    #[test]
    fn fr_trk_006_rapid_fire_limits_the_refractory_time() {
        let candidate = candidate(-10.0, 0.5);
        for (setting_ms, rapid_fire, after_ms, accepted) in [
            (800, false, 700, false),
            (800, true, 700, true),
            (800, true, 499, false),
            (300, true, 400, true),
            (300, true, 299, false),
        ] {
            let mut settings = Settings::default();
            settings.audio.refractory_ms = setting_ms;
            let params = GateParams::from_settings(&settings, FireMode::Dry);
            let mut history = AcceptedHistory::default();
            history.record(10_000_000 - after_ms * 1000, FireKind::Dry, -10.0);
            let input = GateInputs {
                rapid_fire,
                ..inputs(&candidate, &history)
            };
            assert_eq!(
                evaluate(&params, &input).accepted(),
                accepted,
                "{setting_ms} ms, rapid fire {rapid_fire}, {after_ms} ms after a shot"
            );
        }
    }

    /// "Motion confirmation G7": G7 checks only a live `cartridge`
    /// candidate; a dry and an air candidate get G7 `skipped`.
    #[test]
    fn fr_shot_004_g7_checks_only_cartridge_and_needs_motion() {
        let candidate = candidate(-10.0, 0.5);
        let history = AcceptedHistory::default();
        let mut input = inputs(&candidate, &history);
        // No camera motion data.
        let decision = evaluate(&params(FireMode::Cartridge), &input);
        assert_eq!(decision.reason, Some(RejectReason::NoRecoil));
        // Steady aim (AT-SHOT-09).
        input.motion = Some(MotionEvidence::None {
            max_speed_mm_s: 40.0,
        });
        let decision = evaluate(&params(FireMode::Cartridge), &input);
        assert_eq!(decision.reason, Some(RejectReason::NoRecoil));
        assert_eq!(decision.statuses[6], GateStatus::Fail);
        assert!(decision.detail.contains("40 mm/s"));
        for mode in [FireMode::Dry, FireMode::Air] {
            let decision = evaluate(&params(mode), &input);
            assert!(decision.accepted(), "{mode:?} {decision:?}");
            assert_eq!(decision.statuses[6], GateStatus::Skipped);
        }
        // With `shot.gates.recoil` off the cartridge candidate passes.
        let mut settings = Settings::default();
        settings.shot.gates.recoil = false;
        let off = GateParams::from_settings(&settings, FireMode::Cartridge);
        assert!(!off.checks_recoil());
        let decision = evaluate(&off, &input);
        assert!(decision.accepted(), "{decision:?}");
        assert_eq!(decision.statuses[6], GateStatus::Off);
        // The target leaves the frame (AT-SHOT-10) or jumps fast.
        input.motion = Some(MotionEvidence::LostAfterTracking { frames: 3 });
        let decision = evaluate(&params(FireMode::Cartridge), &input);
        assert!(decision.accepted());
        assert_eq!(decision.statuses[6], GateStatus::Pass);
        input.motion = Some(MotionEvidence::Speed { mm_s: 5_000.0 });
        assert!(evaluate(&params(FireMode::Cartridge), &input).accepted());
    }

    #[test]
    fn fr_shot_004_presets_force_stages_and_write_their_bundle() {
        let mut settings = Settings::default();
        settings.shot.gates.aiming = false;
        settings.shot.gates.fingerprint = false;
        settings.shot.gates.recoil = false;
        settings.audio.preset = AudioPreset::UltraSensitive;
        let params = GateParams::from_settings(&settings, FireMode::Dry);
        assert!(params.gates.aiming && params.gates.fingerprint);
        settings.audio.preset = AudioPreset::LiveCartridge;
        assert!(GateParams::from_settings(&settings, FireMode::Cartridge).checks_recoil());

        let base = Settings::default();
        let ultra = base
            .apply_patch(&preset_patch(AudioPreset::UltraSensitive))
            .expect("ultra");
        assert_eq!(ultra.audio.preset, AudioPreset::UltraSensitive);
        assert!(ultra.shot.gates.aiming && ultra.shot.gates.fingerprint);
        assert_eq!(ultra.audio.abs_threshold_db, -50.0);
        assert_eq!(ultra.audio.snr_margin_db, 12.0);
        assert_eq!(ultra.audio.max_rise_ms, 5.0);
        let live = ultra
            .apply_patch(&preset_patch(AudioPreset::LiveCartridge))
            .expect("live");
        assert_eq!(live.audio.abs_threshold_db, -20.0);
        assert_eq!(live.audio.refractory_ms, 800);
        assert!(live.shot.gates.recoil);
        let standard = live
            .apply_patch(&preset_patch(AudioPreset::Standard))
            .expect("standard");
        assert_eq!(standard.audio, base.audio);
        assert_eq!(standard.shot, base.shot);
        let custom = live
            .apply_patch(&preset_patch(AudioPreset::Custom))
            .expect("custom");
        assert_eq!(custom.audio.preset, AudioPreset::Custom);
        assert_eq!(custom.audio.abs_threshold_db, -20.0);
    }

    #[test]
    fn fr_par_009_a_change_of_a_bundle_value_leaves_the_preset() {
        let change = |settings: &Settings, patch: serde_json::Value| {
            leaves_preset(settings, &settings.apply_patch(&patch).expect("patch"))
        };
        let standard = Settings::default();
        for patch in [
            serde_json::json!({"audio": {"abs_threshold_db": -45.0}}),
            serde_json::json!({"audio": {"refractory_ms": 700}}),
            serde_json::json!({"shot": {"gates": {"aiming": !standard.shot.gates.aiming}}}),
        ] {
            assert!(change(&standard, patch.clone()), "{patch}");
            let custom = standard
                .apply_patch(&preset_patch(AudioPreset::Custom))
                .expect("custom");
            assert!(!change(&custom, patch));
        }
        // The same value, and a value that is not in the bundle.
        let same =
            serde_json::json!({"audio": {"abs_threshold_db": standard.audio.abs_threshold_db}});
        assert!(!change(&standard, same));
        assert!(!change(
            &standard,
            serde_json::json!({"shot": {"confirm_window_ms": 80}})
        ));
        assert!(!change(
            &standard,
            preset_patch(AudioPreset::UltraSensitive)
        ));
    }

    /// "Core shot time" with the delay of the fire kind (FR-SHOT-007).
    #[test]
    fn fr_shot_007_core_shot_time_uses_the_delay_of_the_fire_kind() {
        use crate::geometry::shot_time_us;
        use crate::settings::FireKind;
        assert_eq!(shot_time_us(1_000_000, 12_050, -500), 1_011_550);
        assert_eq!(shot_time_us(i64::MAX - 10, 12_050, 0), i64::MAX);
        let mut settings = Settings::default();
        settings.shot.delay_us.dry = 1000;
        settings.shot.delay_us.live = 3000;
        assert_eq!(settings.shot.delay_us.get(FireKind::Dry), 1000);
        assert_eq!(settings.shot.delay_us.get(FireKind::Live), 3000);
        // A dry candidate, then a live candidate, with an offset of 14 ms.
        let onset = 5_000_000;
        let dry = shot_time_us(onset, 14_000, FireMode::Dry.delay_us(&settings));
        assert_eq!(dry - onset, 15_000);
        for live in [FireMode::Air, FireMode::Cartridge] {
            let at = shot_time_us(onset, 14_000, live.delay_us(&settings));
            assert_eq!(at - onset, 17_000);
        }
    }

    #[test]
    fn fr_shot_007_fire_mode_names_and_delays() {
        let mut settings = Settings::default();
        settings.shot.delay_us.live = 1500;
        assert_eq!(FireMode::Cartridge.delay_us(&settings), 1500);
        assert_eq!(FireMode::Dry.delay_us(&settings), 0);
        assert_eq!(FireMode::Air.as_str(), "air");
        assert_eq!(
            serde_json::to_value(FireMode::Cartridge).expect("json"),
            "cartridge"
        );
        assert_eq!(RejectReason::RelativeLevel.as_str(), "relative_level");
        assert_eq!(
            serde_json::to_value(RejectReason::NoRecoil).expect("json"),
            "no_recoil"
        );
    }
}
