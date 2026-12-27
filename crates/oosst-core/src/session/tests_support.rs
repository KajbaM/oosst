//! Shared helpers for the session tests: bundled presets and a small
//! time-stepped driver.

use super::*;
use crate::settings::SessionSettings;

/// Every bundled preset (docs/12 §5), loaded at compile time.
pub const PRESETS: [(&str, &str); 14] = [
    (
        "drill_duel_cycles",
        include_str!("../../../../data/presets/drill_duel_cycles.json"),
    ),
    (
        "drill_hold_no_shot",
        include_str!("../../../../data/presets/drill_hold_no_shot.json"),
    ),
    (
        "drill_shot_after_beep",
        include_str!("../../../../data/presets/drill_shot_after_beep.json"),
    ),
    (
        "free_training",
        include_str!("../../../../data/presets/free_training.json"),
    ),
    (
        "issf_10m_ap_qualification",
        include_str!("../../../../data/presets/issf_10m_ap_qualification.json"),
    ),
    (
        "issf_10m_ar_qualification",
        include_str!("../../../../data/presets/issf_10m_ar_qualification.json"),
    ),
    (
        "issf_10m_final",
        include_str!("../../../../data/presets/issf_10m_final.json"),
    ),
    (
        "issf_25m_pistol_full",
        include_str!("../../../../data/presets/issf_25m_pistol_full.json"),
    ),
    (
        "issf_25m_pistol_precision_stage",
        include_str!("../../../../data/presets/issf_25m_pistol_precision_stage.json"),
    ),
    (
        "issf_25m_pistol_rapid_stage",
        include_str!("../../../../data/presets/issf_25m_pistol_rapid_stage.json"),
    ),
    (
        "issf_25m_rapid_fire_single_target",
        include_str!("../../../../data/presets/issf_25m_rapid_fire_single_target.json"),
    ),
    (
        "issf_25m_standard_pistol",
        include_str!("../../../../data/presets/issf_25m_standard_pistol.json"),
    ),
    (
        "issf_50m_pistol_qualification",
        include_str!("../../../../data/presets/issf_50m_pistol_qualification.json"),
    ),
    (
        "quick_zero_then_free",
        include_str!("../../../../data/presets/quick_zero_then_free.json"),
    ),
];

/// One second in µs.
pub const S: i64 = 1_000_000;

pub fn preset(id: &str) -> Preset {
    let json = PRESETS
        .iter()
        .find(|(name, _)| *name == id)
        .map(|(_, json)| *json)
        .unwrap_or_else(|| panic!("unknown preset {id}"));
    Preset::from_json(json).unwrap_or_else(|e| panic!("{id}: {e}"))
}

pub fn score(score_int: u8, score_tenths: u16) -> ShotInput {
    ShotInput {
        score: Some(ShotScore {
            score_int,
            score_tenths,
            inner_ten: score_tenths >= 104,
        }),
        position_mm: Some([0.0, 0.0]),
    }
}

/// Time-stepped driver that records every effect.
pub struct Sim {
    pub state: SessionState,
    pub log: Vec<Effect>,
}

impl Sim {
    pub fn with_settings(id: &str, settings: &SessionSettings, target: &str) -> Self {
        let config = SessionConfig {
            created_us: 0,
            target_id: target.into(),
            seed: 7,
        };
        let (state, log) =
            SessionState::new(preset(id), settings, config).expect("valid bundled preset");
        Self { state, log }
    }

    /// A session that starts without sighters, so its first shots count.
    pub fn new(id: &str) -> Self {
        let settings = SessionSettings {
            start_with_sighters: false,
            ..SessionSettings::default()
        };
        Self::with_settings(id, &settings, "session_target")
    }

    pub fn try_cmd(&mut self, t: i64, command: Command) -> Result<Vec<Effect>, SessionError> {
        let before = self.state.clone();
        match apply(&self.state, &SessionEvent::new(t, command)) {
            Ok((next, fx)) => {
                self.state = next;
                self.log.extend(fx.iter().cloned());
                Ok(fx)
            }
            Err(e) => {
                assert_eq!(self.state, before, "state must be unchanged on error");
                Err(e)
            }
        }
    }

    pub fn cmd(&mut self, t: i64, command: Command) -> Vec<Effect> {
        self.try_cmd(t, command)
            .unwrap_or_else(|e| panic!("command at {t} failed: {e}"))
    }

    pub fn shot(&mut self, t: i64, input: ShotInput) -> Vec<Effect> {
        self.cmd(t, Command::Shot(input))
    }

    pub fn tick(&mut self, t: i64) -> Vec<Effect> {
        let (next, fx) = tick(&self.state, t).expect("monotonic tick");
        self.state = next;
        self.log.extend(fx.iter().cloned());
        fx
    }
}

pub fn created(fx: &[Effect]) -> Option<Shot> {
    fx.iter().find_map(|e| match e {
        Effect::ShotCreated { shot } => Some(shot.clone()),
        _ => None,
    })
}

pub fn rejected(fx: &[Effect]) -> Option<RejectReason> {
    fx.iter().find_map(|e| match e {
        Effect::ShotRejected { reason, .. } => Some(*reason),
        _ => None,
    })
}

/// `(step, kind, t_us)` of every phase start in the log.
pub fn phase_starts(log: &[Effect]) -> Vec<(usize, StepKind, i64)> {
    log.iter()
        .filter_map(|e| match e {
            Effect::PhaseStarted {
                step, kind, t_us, ..
            } => Some((*step, *kind, *t_us)),
            _ => None,
        })
        .collect()
}

/// `(step, reason, t_us)` of every phase end in the log.
pub fn phase_ends(log: &[Effect]) -> Vec<(usize, PhaseEndReason, i64)> {
    log.iter()
        .filter_map(|e| match e {
            Effect::PhaseEnded { step, reason, t_us } => Some((*step, *reason, *t_us)),
            _ => None,
        })
        .collect()
}

/// `(value, t_us)` of every cue in the log.
pub fn cues(log: &[Effect]) -> Vec<(String, i64)> {
    log.iter()
        .filter_map(|e| match e {
            Effect::Cue { value, t_us, .. } => Some((value.clone(), *t_us)),
            _ => None,
        })
        .collect()
}

pub fn cue_time(log: &[Effect], value: &str) -> Option<i64> {
    cues(log)
        .into_iter()
        .find(|(v, _)| v == value)
        .map(|(_, t)| t)
}
