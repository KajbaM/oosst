//! Aiming state machine and episode segmentation (FR-TRK-001, FR-TRK-002,
//! docs/08 §7) plus the trace-break rule (FR-DET-010, docs/08 §6.3).
//!
//! The machine consumes the tracker's *released* samples in order, so it
//! sees final classifications (spikes already removed) and is a pure
//! function of the stored sample stream: replaying `aim.v1` reproduces the
//! same states and episodes.

use super::types::AimSample;
use crate::settings::{TraceSettings, TrackingSettings};
use serde::{Deserialize, Serialize};

/// Aiming state (FR-TRK-001, docs/08 §7).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum AimingState {
    #[default]
    NoTarget,
    Tracking,
    HoldLost,
}

/// Why an episode ended (FR-TRK-002, docs/08 §7).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EpisodeEndReason {
    /// No valid sample for longer than `trace_gap_ms` (→ NO_TARGET).
    TargetLost,
    /// The post-shot window (`post_shot_ms`) after an accepted shot ended.
    PostShot,
    /// The session was paused.
    Pause,
    /// The user put up another target (FR-MOD-008).
    TargetChange,
    /// The session ended (or the stream stopped).
    SessionEnd,
}

/// Episode boundary event (FR-TRK-002, docs/08 §7).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum EpisodeEvent {
    /// Emitted when TRACKING is entered from NO_TARGET. The episode starts
    /// at the first of the `acq_frames` consecutive valid samples, so
    /// `start_t_us`/`start_seq` may precede the sample that emitted it.
    Started {
        index: u64,
        start_t_us: i64,
        start_seq: u64,
    },
    /// `end_t_us` is the last valid sample of the episode (end of
    /// visibility); `decided_t_us` is the time the end was decided.
    Ended {
        index: u64,
        start_t_us: i64,
        end_t_us: i64,
        decided_t_us: i64,
        valid_samples: u64,
        reason: EpisodeEndReason,
    },
}

/// Resolved state-machine thresholds (docs/08 §7, appendix A).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AimingConfig {
    /// `tracking.acq_frames`: consecutive valid samples to enter TRACKING.
    pub acq_frames: u32,
    /// Resolved `trace.gap_break_ms` in µs: TRACKING → HOLD_LOST and the
    /// trace polyline break.
    pub gap_break_us: i64,
    /// `trace.trace_gap_ms` in µs: HOLD_LOST → NO_TARGET (episode end).
    pub trace_gap_us: i64,
}

impl AimingConfig {
    /// From the settings; `gap_break_us` comes from
    /// [`crate::geometry::InterpolationLimits::resolve`].
    pub fn from_settings(
        tracking: &TrackingSettings,
        trace: &TraceSettings,
        gap_break_us: i64,
    ) -> Self {
        Self {
            acq_frames: tracking.acq_frames.max(1),
            gap_break_us,
            trace_gap_us: i64::from(trace.trace_gap_ms) * 1_000,
        }
    }
}

/// What one sample did to the machine.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Observation {
    /// State after the sample.
    pub state: AimingState,
    /// The sample is valid and starts a new trace polyline segment: the
    /// first valid sample of a visibility run, or the previous valid sample
    /// is more than `gap_break` earlier (docs/08 §6.3). Never join a
    /// segment start to the previous point.
    pub segment_start: bool,
    /// At most two boundary events (an end, then a start) in order.
    pub ended: Option<EpisodeEvent>,
    pub started: Option<EpisodeEvent>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct OpenEpisode {
    index: u64,
    start_t_us: i64,
    valid_samples: u64,
}

/// The NO_TARGET / TRACKING / HOLD_LOST machine (FR-TRK-001, FR-TRK-002,
/// docs/08 §7).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AimingMachine {
    config: AimingConfig,
    state: AimingState,
    /// Consecutive valid samples while in NO_TARGET: (count, first t, first seq).
    run: Option<(u32, i64, u64)>,
    last_valid_t_us: Option<i64>,
    episode: Option<OpenEpisode>,
    next_index: u64,
}

impl AimingMachine {
    pub fn new(config: AimingConfig) -> Self {
        Self {
            config,
            state: AimingState::NoTarget,
            run: None,
            last_valid_t_us: None,
            episode: None,
            next_index: 0,
        }
    }

    /// Applies new thresholds live (FR-DET-013); the state is kept.
    pub fn set_config(&mut self, config: AimingConfig) {
        self.config = config;
    }

    pub fn state(&self) -> AimingState {
        self.state
    }

    /// Takes the next episode index for an episode that the station
    /// stores outside the machine: the run of a promoted shot (FR-TRK-002).
    pub fn allocate_index(&mut self) -> u64 {
        let index = self.next_index;
        self.next_index += 1;
        index
    }

    /// True while an episode is open (TRACKING or HOLD_LOST).
    pub fn in_episode(&self) -> bool {
        self.episode.is_some()
    }

    /// Feeds one released sample in stream order (docs/08 §7).
    pub fn observe(&mut self, sample: &AimSample) -> Observation {
        let t = sample.t_us;
        let mut out = Observation::default();
        let since_valid = self.last_valid_t_us.map(|last| t.saturating_sub(last));
        // Time-driven transitions first: they apply to valid and invalid
        // samples alike (a valid sample after a long gap first closes the
        // old state, then starts the new one).
        if let Some(gap) = since_valid {
            if self.state == AimingState::Tracking && gap > self.config.gap_break_us {
                self.state = AimingState::HoldLost;
            }
            if self.state == AimingState::HoldLost && gap > self.config.trace_gap_us {
                out.ended = self.close(t, EpisodeEndReason::TargetLost);
            }
        }

        if sample.is_valid() {
            out.segment_start = since_valid.is_none_or(|gap| gap > self.config.gap_break_us)
                || self.state == AimingState::NoTarget && self.run.is_none();
            self.last_valid_t_us = Some(t);
            match self.state {
                AimingState::NoTarget => {
                    let (count, start_t, start_seq) = match self.run {
                        Some((count, start_t, start_seq)) => (count + 1, start_t, start_seq),
                        None => (1, t, sample.seq),
                    };
                    if count >= self.config.acq_frames {
                        self.run = None;
                        self.state = AimingState::Tracking;
                        let index = self.next_index;
                        self.next_index += 1;
                        self.episode = Some(OpenEpisode {
                            index,
                            start_t_us: start_t,
                            valid_samples: u64::from(count),
                        });
                        out.started = Some(EpisodeEvent::Started {
                            index,
                            start_t_us: start_t,
                            start_seq,
                        });
                    } else {
                        self.run = Some((count, start_t, start_seq));
                    }
                }
                AimingState::Tracking | AimingState::HoldLost => {
                    self.state = AimingState::Tracking;
                    if let Some(episode) = self.episode.as_mut() {
                        episode.valid_samples += 1;
                    }
                }
            }
        } else if self.state == AimingState::NoTarget {
            // acq_frames counts *consecutive* valid samples.
            self.run = None;
        }
        out.state = self.state;
        out
    }

    /// Ends the open episode for a reason decided outside the vision
    /// pipeline: post-shot window, pause or session end (docs/08 §7). The
    /// machine returns to NO_TARGET; a new episode needs `acq_frames`
    /// consecutive valid samples again (docs/21 Q-TRK-3).
    pub fn end_episode(&mut self, t_us: i64, reason: EpisodeEndReason) -> Option<EpisodeEvent> {
        self.close(t_us, reason)
    }

    fn close(&mut self, decided_t_us: i64, reason: EpisodeEndReason) -> Option<EpisodeEvent> {
        self.state = AimingState::NoTarget;
        self.run = None;
        let episode = self.episode.take()?;
        Some(EpisodeEvent::Ended {
            index: episode.index,
            start_t_us: episode.start_t_us,
            end_t_us: self.last_valid_t_us.unwrap_or(episode.start_t_us),
            decided_t_us,
            valid_samples: episode.valid_samples,
            reason,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geometry::InterpolationLimits;
    use crate::vision::flags;

    const PERIOD: i64 = 10_000;

    fn sample(k: i64, valid: bool) -> AimSample {
        AimSample {
            t_us: k * PERIOD,
            seq: k as u64,
            x_mm: f32::NAN,
            y_mm: f32::NAN,
            u_px: 1.0,
            v_px: 1.0,
            r_px: 1.0,
            conf: 255,
            methods: 1,
            flags: if valid { flags::VALID } else { flags::REJECTED },
        }
    }

    fn machine() -> AimingMachine {
        let trace = TraceSettings::default();
        let limits = InterpolationLimits::resolve(&trace, PERIOD).unwrap();
        AimingMachine::new(AimingConfig::from_settings(
            &TrackingSettings::default(),
            &trace,
            limits.gap_break_us,
        ))
    }

    /// Runs `pattern` (frame index → valid) and returns per-frame observations.
    fn run(
        m: &mut AimingMachine,
        frames: impl IntoIterator<Item = (i64, bool)>,
    ) -> Vec<Observation> {
        frames
            .into_iter()
            .map(|(k, valid)| m.observe(&sample(k, valid)))
            .collect()
    }

    #[test]
    fn fr_trk_001_needs_acq_frames_consecutive_valid_samples() {
        let mut m = machine();
        let acq = i64::from(TrackingSettings::default().acq_frames);
        // Two valid, one rejected: the run restarts.
        let obs = run(&mut m, [(0, true), (1, true), (2, false)]);
        assert!(obs
            .iter()
            .all(|o| o.state == AimingState::NoTarget && o.started.is_none()));
        let obs = run(&mut m, (3..3 + acq).map(|k| (k, true)));
        let last = obs.last().unwrap();
        assert_eq!(last.state, AimingState::Tracking);
        assert_eq!(
            last.started,
            Some(EpisodeEvent::Started {
                index: 0,
                start_t_us: 3 * PERIOD,
                start_seq: 3
            })
        );
        assert!(obs[0].segment_start && !obs[1].segment_start);
        assert!(m.in_episode());
    }

    #[test]
    fn fr_trk_001_tracking_to_hold_lost_after_gap_break_and_back() {
        let mut m = machine();
        let trace = TraceSettings::default();
        let gap_break = InterpolationLimits::resolve(&trace, PERIOD)
            .unwrap()
            .gap_break_us;
        run(&mut m, (0..5).map(|k| (k, true)));
        assert_eq!(m.state(), AimingState::Tracking);
        // Rejected frames up to gap_break keep TRACKING (inclusive limit).
        let within = gap_break / PERIOD;
        let obs = run(&mut m, (5..5 + within).map(|k| (k, false)));
        assert!(obs.iter().all(|o| o.state == AimingState::Tracking));
        let o = m.observe(&sample(5 + within, false));
        assert_eq!(o.state, AimingState::HoldLost);
        // One valid sample resumes TRACKING and breaks the polyline.
        let o = m.observe(&sample(6 + within, true));
        assert_eq!(o.state, AimingState::Tracking);
        assert!(o.segment_start && o.ended.is_none() && o.started.is_none());
    }

    #[test]
    fn fr_trk_002_episode_ends_after_trace_gap_ms() {
        let mut m = machine();
        let trace_gap = i64::from(TraceSettings::default().trace_gap_ms) * 1_000;
        run(&mut m, (0..10).map(|k| (k, true)));
        let last_valid = 9;
        let lost = trace_gap / PERIOD;
        let obs = run(&mut m, (10..=last_valid + lost).map(|k| (k, false)));
        assert!(obs.iter().all(|o| o.ended.is_none()));
        assert_eq!(m.state(), AimingState::HoldLost);
        let o = m.observe(&sample(last_valid + lost + 1, false));
        assert_eq!(o.state, AimingState::NoTarget);
        assert_eq!(
            o.ended,
            Some(EpisodeEvent::Ended {
                index: 0,
                start_t_us: 0,
                end_t_us: last_valid * PERIOD,
                decided_t_us: (last_valid + lost + 1) * PERIOD,
                valid_samples: 10,
                reason: EpisodeEndReason::TargetLost,
            })
        );
        // The next episode gets the next index.
        let obs = run(&mut m, (200..203).map(|k| (k, true)));
        assert!(matches!(
            obs[2].started,
            Some(EpisodeEvent::Started { index: 1, .. })
        ));
    }

    #[test]
    fn fr_trk_002_valid_sample_after_a_long_stall_ends_and_restarts() {
        let trace = TraceSettings::default();
        let mut m = AimingMachine::new(AimingConfig {
            acq_frames: 1,
            gap_break_us: 40_000,
            trace_gap_us: i64::from(trace.trace_gap_ms) * 1_000,
        });
        assert!(m.observe(&sample(0, true)).started.is_some());
        let o = m.observe(&sample(1_000, true));
        assert!(matches!(
            o.ended,
            Some(EpisodeEvent::Ended { index: 0, .. })
        ));
        assert!(matches!(
            o.started,
            Some(EpisodeEvent::Started { index: 1, .. })
        ));
        assert!(o.segment_start);
    }

    #[test]
    fn fr_trk_002_external_end_reasons_close_the_episode() {
        let mut m = machine();
        assert_eq!(m.end_episode(0, EpisodeEndReason::Pause), None);
        run(&mut m, (0..4).map(|k| (k, true)));
        let ended = m.end_episode(50_000, EpisodeEndReason::PostShot);
        assert!(matches!(
            ended,
            Some(EpisodeEvent::Ended {
                reason: EpisodeEndReason::PostShot,
                end_t_us: 30_000,
                valid_samples: 4,
                ..
            })
        ));
        assert_eq!(m.state(), AimingState::NoTarget);
        assert!(!m.in_episode());
        let obs = run(&mut m, (5..8).map(|k| (k, true)));
        assert!(obs[0].segment_start, "a new episode starts a new segment");
        assert!(obs[2].started.is_some());
    }
}
