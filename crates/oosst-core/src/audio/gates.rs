//! Classification gates G1–G7 (FR-SHOT-004, docs/09 §5), rejection reasons
//! (docs/09 §5.3) and audio presets (docs/09 §5.1a).
//!
//! Every enabled stage is evaluated in order; the first failing stage is
//! the rejection reason. All stages are evaluated (and reported) even after
//! a failure, so the event log and a what-if replay can show them.
//! G1 (session state), G4 (aiming context) and G7 (motion) are inputs the
//! station derives from the session and camera history with the pure
//! helpers in [`super::context`].

use super::fingerprint::Fingerprint;
use super::onset::Candidate;
use crate::settings::{AudioPreset, FireModeGates, GateSet, Settings};
use serde::{Deserialize, Serialize};

/// Session fire mode (docs/16 `session.fire_mode`).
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

    pub fn gates(self, gates: &FireModeGates) -> &GateSet {
        match self {
            FireMode::Dry => &gates.dry,
            FireMode::Air => &gates.air,
            FireMode::Cartridge => &gates.cartridge,
        }
    }

    fn gates_mut(self, gates: &mut FireModeGates) -> &mut GateSet {
        match self {
            FireMode::Dry => &mut gates.dry,
            FireMode::Air => &mut gates.air,
            FireMode::Cartridge => &mut gates.cartridge,
        }
    }

    /// `shot.delay_us.<fire_mode>`.
    pub fn delay_us(self, settings: &Settings) -> i64 {
        let delays = &settings.shot.delay_us;
        i64::from(match self {
            FireMode::Dry => delays.dry,
            FireMode::Air => delays.air,
            FireMode::Cartridge => delays.cartridge,
        })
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
    /// Switched off for the fire mode.
    Off,
    /// On but not applicable yet (G5 before 3 accepted shots, G6 without a
    /// trained fingerprint).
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

/// Gate parameters for one fire mode (docs/09 §5, appendix A).
#[derive(Clone, Debug, PartialEq)]
pub struct GateParams {
    pub fire_mode: FireMode,
    pub gates: GateSet,
    pub max_rise_ms: f64,
    pub refractory_us: i64,
    pub rel_margin_db: f64,
    pub fingerprint_min: f64,
}

impl GateParams {
    /// Parameters of `mode`. Presets force stages on (docs/09 §5.1a):
    /// `ultra_sensitive` G4 and G6, `live_cartridge` G7.
    pub fn from_settings(settings: &Settings, mode: FireMode) -> Self {
        let mut gates = mode.gates(&settings.shot.gates).clone();
        match settings.audio.preset {
            AudioPreset::UltraSensitive => {
                gates.g4 = true;
                gates.g6 = true;
            }
            AudioPreset::LiveCartridge => gates.g7 = true,
            AudioPreset::Standard | AudioPreset::Custom => {}
        }
        Self {
            fire_mode: mode,
            gates,
            max_rise_ms: settings.audio.max_rise_ms,
            refractory_us: i64::from(settings.audio.refractory_ms) * 1000,
            rel_margin_db: settings.audio.rel_margin_db,
            fingerprint_min: settings.audio.fingerprint_min,
        }
    }
}

/// Accepted shots of the current session, for G3 and G5.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct AcceptedHistory {
    last_onset_us: Option<i64>,
    peaks: [f64; 5],
    len: usize,
    next: usize,
    count: u64,
}

impl AcceptedHistory {
    /// G5 needs this many accepted shots.
    pub const MIN_SHOTS: u64 = 3;

    pub fn record(&mut self, onset_us: i64, peak_db: f64) {
        self.last_onset_us = Some(onset_us);
        self.peaks[self.next] = peak_db;
        self.next = (self.next + 1) % self.peaks.len();
        self.len = (self.len + 1).min(self.peaks.len());
        self.count += 1;
    }

    pub fn last_onset_us(&self) -> Option<i64> {
        self.last_onset_us
    }

    pub fn count(&self) -> u64 {
        self.count
    }

    /// Median `peak_db` of the last 5 accepted shots, once ≥ 3 exist.
    pub fn median_peak_db(&self) -> Option<f64> {
        if self.count < Self::MIN_SHOTS {
            return None;
        }
        let mut values = self.peaks;
        let values = &mut values[..self.len];
        values.sort_unstable_by(f64::total_cmp);
        let mid = values.len() / 2;
        Some(if values.len() % 2 == 1 {
            values[mid]
        } else {
            (values[mid - 1] + values[mid]) / 2.0
        })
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
    pub history: &'a AcceptedHistory,
    pub fingerprint: Option<&'a Fingerprint>,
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
    /// Fingerprint similarity, whenever a fingerprint exists.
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
        gates.g1,
        Some(match inputs.session {
            SessionGate::Accepting => Ok(()),
            SessionGate::NoSession => Err((RejectReason::NoSession, "No running session".into())),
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
    set(1, gates.g2, Some(level));

    // G3 refractory.
    let refractory = match inputs.history.last_onset_us() {
        Some(last) if inputs.onset_us - last < params.refractory_us => Err((
            RejectReason::Refractory,
            format!(
                "{:.0} ms after the last accepted shot (refractory {} ms)",
                (inputs.onset_us - last) as f64 / 1000.0,
                params.refractory_us / 1000
            ),
        )),
        _ => Ok(()),
    };
    set(2, gates.g3, Some(refractory));

    // G4 aiming context.
    set(
        3,
        gates.g4,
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
    let relative = inputs.history.median_peak_db().map(|median| {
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
    set(4, gates.g5, relative);

    // G6 fingerprint.
    let similarity = inputs.fingerprint.map(|print| print.similarity(features));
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
    set(5, gates.g6, fingerprint);

    // G7 motion confirmation.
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
    set(6, gates.g7, Some(motion));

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
            for mode in FireMode::ALL {
                let set = mode.gates_mut(&mut gates);
                set.g4 = true;
                set.g6 = true;
            }
            (-50.0, 12.0, 5.0, defaults.audio.refractory_ms)
        }
        AudioPreset::LiveCartridge => {
            for mode in FireMode::ALL {
                mode.gates_mut(&mut gates).g7 = true;
            }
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
            history,
            fingerprint: None,
            aiming: AimingContext::Aiming,
            motion: None,
        }
    }

    fn params(mode: FireMode) -> GateParams {
        GateParams::from_settings(&Settings::default(), mode)
    }

    #[test]
    fn fr_shot_004_clean_shot_passes_and_unapplicable_stages_are_skipped() {
        let candidate = candidate(-10.0, 0.5);
        let history = AcceptedHistory::default();
        let decision = evaluate(&params(FireMode::Dry), &inputs(&candidate, &history));
        assert!(decision.accepted(), "{decision:?}");
        assert_eq!(decision.detail, "Shot accepted");
        use GateStatus::*;
        assert_eq!(
            decision.statuses,
            [Pass, Pass, Pass, Pass, Skipped, Skipped, Off]
        );
        assert_eq!(decision.similarity, None);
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
        settings.shot.gates.air.g1 = false;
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

    /// AT-SHOT-04: neighbour 15 dB below the median of the last 5.
    #[test]
    fn fr_shot_004_at_shot_04_quieter_neighbour_is_relative_level() {
        let mut history = AcceptedHistory::default();
        let quiet = candidate(-25.0, 0.5);
        assert_eq!(history.median_peak_db(), None);
        for (index, peak) in [-12.0, -40.0, -9.0, -11.0, -10.0, -10.5].iter().enumerate() {
            history.record(index as i64 * 1_000_000, *peak);
        }
        // Last five: -40, -9, -11, -10, -10.5 → median -10.5.
        assert_eq!(history.median_peak_db(), Some(-10.5));
        assert_eq!(history.count(), 6);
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
        settings.shot.gates.dry.g5 = false;
        let decision = evaluate(
            &GateParams::from_settings(&settings, FireMode::Dry),
            &inputs(&quiet, &history),
        );
        assert!(decision.accepted());
        history.reset();
        assert_eq!(history.last_onset_us(), None);
    }

    /// AT-SHOT-05: a second click 120 ms after an accepted shot.
    #[test]
    fn fr_shot_004_at_shot_05_echo_within_refractory() {
        let mut history = AcceptedHistory::default();
        history.record(10_000_000 - 120_000, -10.0);
        let candidate = candidate(-10.0, 0.5);
        let decision = evaluate(&params(FireMode::Dry), &inputs(&candidate, &history));
        assert_eq!(decision.reason, Some(RejectReason::Refractory));
        assert!(decision.detail.starts_with("120 ms"), "{}", decision.detail);
        history.record(10_000_000 - 500_000, -10.0);
        assert!(evaluate(&params(FireMode::Dry), &inputs(&candidate, &history)).accepted());
    }

    #[test]
    fn fr_shot_004_g7_defaults_per_fire_mode_and_needs_motion() {
        let candidate = candidate(-10.0, 0.5);
        let history = AcceptedHistory::default();
        let mut input = inputs(&candidate, &history);
        assert!(evaluate(&params(FireMode::Dry), &input).accepted());
        assert!(evaluate(&params(FireMode::Air), &input).accepted());
        let decision = evaluate(&params(FireMode::Cartridge), &input);
        assert_eq!(decision.reason, Some(RejectReason::NoRecoil));
        input.motion = Some(MotionEvidence::None {
            max_speed_mm_s: 40.0,
        });
        let decision = evaluate(&params(FireMode::Cartridge), &input);
        assert_eq!(decision.reason, Some(RejectReason::NoRecoil));
        assert!(decision.detail.contains("40 mm/s"));
        input.motion = Some(MotionEvidence::LostAfterTracking { frames: 3 });
        assert!(evaluate(&params(FireMode::Cartridge), &input).accepted());
        input.motion = Some(MotionEvidence::Speed { mm_s: 5_000.0 });
        assert!(evaluate(&params(FireMode::Cartridge), &input).accepted());
    }

    #[test]
    fn fr_shot_004_presets_force_stages_and_write_their_bundle() {
        let mut settings = Settings::default();
        settings.shot.gates.dry.g4 = false;
        settings.shot.gates.dry.g6 = false;
        settings.audio.preset = AudioPreset::UltraSensitive;
        let params = GateParams::from_settings(&settings, FireMode::Dry);
        assert!(params.gates.g4 && params.gates.g6);
        settings.audio.preset = AudioPreset::LiveCartridge;
        assert!(GateParams::from_settings(&settings, FireMode::Dry).gates.g7);

        let base = Settings::default();
        let ultra = base
            .apply_patch(&preset_patch(AudioPreset::UltraSensitive))
            .expect("ultra");
        assert_eq!(ultra.audio.preset, AudioPreset::UltraSensitive);
        assert_eq!(ultra.audio.abs_threshold_db, -50.0);
        assert_eq!(ultra.audio.snr_margin_db, 12.0);
        assert_eq!(ultra.audio.max_rise_ms, 5.0);
        let live = ultra
            .apply_patch(&preset_patch(AudioPreset::LiveCartridge))
            .expect("live");
        assert_eq!(live.audio.abs_threshold_db, -20.0);
        assert_eq!(live.audio.refractory_ms, 800);
        assert!(live.shot.gates.dry.g7 && live.shot.gates.air.g7);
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
    fn fr_shot_007_fire_mode_names_and_delays() {
        let mut settings = Settings::default();
        settings.shot.delay_us.cartridge = 1500;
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
