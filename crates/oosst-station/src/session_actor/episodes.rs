//! Episode bookkeeping of the session actor (FR-TRK-001/002/003/004,
//! docs/08 §7, docs/21 Q-TRK-3).
//!
//! The core [`AimingMachine`] decides the aiming state and the episode
//! boundaries from the sample stream. The station adds what the pure
//! machine leaves to it:
//! - a sample counts as visible only inside the whole target canvas, so the
//!   canvas-exit rule ends an unshot episode like a lost target does;
//! - after a shot the episode ends when the post-shot window
//!   (`trace.post_shot_ms`) has been recorded, or at the end of a
//!   rapid-fire window with shots left (FR-TRK-006), and no new episode starts
//!   until the station's re-arm latch ([`oosst_core::trace::LiveTrace`])
//!   has released the trace (canvas exit for `trace.outside_hold_ms`);
//! - pause and session end close the open episode;
//! - non-shot episodes shorter than `trace.trace_min_duration_ms` are
//!   counted and discarded, longer ones are kept (when `store_nonshot`).

use super::view::{EpisodeKind, EpisodeView};
use oosst_core::vision::{
    flags, AimSample, AimingConfig, AimingMachine, AimingState, EpisodeEndReason, EpisodeEvent,
};

/// Thresholds resolved from the settings when the session is created.
#[derive(Clone, Copy, Debug)]
pub struct EpisodeConfig {
    pub aiming: AimingConfig,
    pub min_duration_us: i64,
    pub post_shot_us: i64,
    pub store_nonshot: bool,
}

#[derive(Clone, Debug)]
struct OpenEpisode {
    id: u64,
    t_start_us: i64,
    /// The start of the live trace of this episode, fixed at its first shot.
    trace_start: Option<i64>,
    shot_ids: Vec<u32>,
    last_shot_us: Option<i64>,
    /// The end of a rapid-fire window with shots left (FR-TRK-006).
    more_shots_until_us: Option<i64>,
    preview: bool,
}

impl OpenEpisode {
    /// The end of a shot episode: the post-shot window of the last shot, or
    /// the end of its rapid-fire window when this is later.
    fn shot_end_us(&self, post_shot_us: i64) -> Option<i64> {
        let end = self.last_shot_us? + post_shot_us;
        Some(self.more_shots_until_us.map_or(end, |until| end.max(until)))
    }
}

/// Boundary events for the `episode` channel (docs/17 §3.5).
#[derive(Clone, Debug)]
pub enum EpisodeChange {
    Started {
        id: u64,
        t_start_us: i64,
        first_seq: u64,
    },
    Ended {
        episode: EpisodeView,
        stored: bool,
    },
}

pub struct EpisodeTracker {
    config: EpisodeConfig,
    machine: AimingMachine,
    open: Option<OpenEpisode>,
    /// Re-arm latch after a post-shot end: the trace episode (by start
    /// time) that must be released before a new episode may start.
    held_trace: Option<Option<i64>>,
    last_sample_us: Option<i64>,
    pub stored: Vec<EpisodeView>,
    pub discarded: u32,
    /// The lowest index of `stored` that changed since the last
    /// `sync_into` (FR-NET-011, design D3 of `state-bounded-lists`).
    changed_from: usize,
}

impl EpisodeTracker {
    pub fn new(config: EpisodeConfig) -> Self {
        Self {
            machine: AimingMachine::new(config.aiming),
            config,
            open: None,
            held_trace: None,
            last_sample_us: None,
            stored: Vec::new(),
            discarded: 0,
            changed_from: 0,
        }
    }

    /// Makes `episodes` equal to `stored`. It copies only the episodes
    /// from the lowest changed index (design D3), so a sync usually copies
    /// one or two episodes, not all of them.
    pub fn sync_into(&mut self, episodes: &mut Vec<EpisodeView>) {
        let from = self.changed_from.min(episodes.len());
        episodes.truncate(from);
        episodes.extend_from_slice(&self.stored[from..]);
        self.changed_from = self.stored.len();
    }

    /// The next `sync_into` copies all episodes: the caller replaced the
    /// list that it keeps (a rollback to an earlier snapshot).
    pub fn resync_all(&mut self) {
        self.changed_from = 0;
    }

    pub fn state(&self) -> AimingState {
        self.machine.state()
    }

    /// The longest time without an aim point that is not a loss.
    pub fn gap_break_us(&self) -> i64 {
        self.config.aiming.gap_break_us
    }

    /// The open episode's id (docs/17 §3.4 snapshot).
    pub fn current(&self) -> Option<u64> {
        self.open.as_ref().map(|open| open.id)
    }

    /// Feeds one aim sample. `inside` is false outside the target canvas;
    /// `trace_start` is the live trace's current episode start (the re-arm
    /// latch), `preview` the session's preview flag.
    pub fn observe(
        &mut self,
        t_us: i64,
        seq: u64,
        inside: bool,
        trace_start: Option<i64>,
        preview: bool,
    ) -> Vec<EpisodeChange> {
        // Released once the live trace has re-armed and started a new
        // episode (canvas exit for `outside_hold_ms`, then a return).
        if self.held_trace.is_some_and(|held| held != trace_start) {
            self.held_trace = None;
        }
        let visible = inside && self.held_trace.is_none();
        self.last_sample_us = Some(self.last_sample_us.map_or(t_us, |last| last.max(t_us)));
        let observation = self.machine.observe(&sample(t_us, seq, visible));
        let mut changes = Vec::new();
        if let Some(event) = observation.ended {
            changes.extend(self.close(event));
        }
        if let Some(EpisodeEvent::Started {
            index,
            start_t_us,
            start_seq,
        }) = observation.started
        {
            self.open = Some(OpenEpisode {
                id: index,
                t_start_us: start_t_us,
                trace_start,
                shot_ids: Vec::new(),
                last_shot_us: None,
                more_shots_until_us: None,
                preview,
            });
            changes.push(EpisodeChange::Started {
                id: index,
                t_start_us: start_t_us,
                first_seq: start_seq,
            });
        }
        if let Some(open) = self.open.as_mut() {
            open.preview |= preview;
            if open.last_shot_us.is_none() {
                open.trace_start = trace_start;
            }
        }
        changes
    }

    /// An accepted shot at `t_us`: it belongs to the open episode, whose
    /// post-shot window now runs from this shot (consecutive shots extend
    /// it, FR-TRK-002). `more_shots_until_us`: the end of a rapid-fire
    /// window with shots left (FR-TRK-006).
    pub fn shot(
        &mut self,
        shot_id: u32,
        t_us: i64,
        more_shots_until_us: Option<i64>,
    ) -> Option<u64> {
        let open = self.open.as_mut()?;
        open.more_shots_until_us = more_shots_until_us;
        open.shot_ids.push(shot_id);
        open.last_shot_us = Some(open.last_shot_us.map_or(t_us, |last| last.max(t_us)));
        Some(open.id)
    }

    /// A promoted shot at `t_us` in a run from `start_us` to `last_us`
    /// whose episode is `episode` (FR-TRK-002, docs/09 §5.3). The shot goes
    /// to the open or stored episode of the run. A run without an episode
    /// (a held run, or a discarded non-shot episode) gets a new stored shot
    /// episode to `min(last_us, t_us + post_shot_ms)`. Returns the episode
    /// id and the `episode.end` change of a new episode.
    pub fn attach_promoted(
        &mut self,
        shot_id: u32,
        t_us: i64,
        episode: Option<u64>,
        (start_us, last_us): (i64, i64),
        valid_samples: u64,
    ) -> (Option<u64>, Vec<EpisodeChange>) {
        if episode.is_some() && episode == self.current() {
            let until = self.open.as_ref().and_then(|o| o.more_shots_until_us);
            return (self.shot(shot_id, t_us, until), Vec::new());
        }
        if let Some(index) = self
            .stored
            .iter()
            .position(|stored| Some(stored.id) == episode)
        {
            self.changed_from = self.changed_from.min(index);
            let stored = &mut self.stored[index];
            stored.shot_ids.push(shot_id);
            stored.kind = EpisodeKind::Shot;
            return (Some(stored.id), Vec::new());
        }
        let episode = EpisodeView {
            id: self.machine.allocate_index(),
            t_start_us: start_us,
            t_end_us: last_us.min(t_us + self.config.post_shot_us),
            kind: EpisodeKind::Shot,
            shot_ids: vec![shot_id],
            valid_samples,
            end_reason: EpisodeEndReason::PostShot,
            preview: false,
        };
        self.stored.push(episode.clone());
        (
            Some(episode.id),
            vec![EpisodeChange::Ended {
                episode,
                stored: true,
            }],
        )
    }

    /// Time-driven ends: the post-shot window has been recorded (FR-TRK-004)
    /// or the sample stream stalled for longer than `trace_gap_ms`.
    pub fn advance(&mut self, now_us: i64) -> Vec<EpisodeChange> {
        let shot_end = self
            .open
            .as_ref()
            .and_then(|open| open.shot_end_us(self.config.post_shot_us))
            .filter(|end| {
                self.last_sample_us.is_some_and(|t| t >= *end)
                    || now_us >= end + self.config.aiming.trace_gap_us
            });
        if let Some(end) = shot_end {
            // The live trace can have a new start already: the aim came back
            // inside the window after `outside_hold_ms`. The latch holds the
            // trace of the shot, not this new trace.
            self.held_trace = self.open.as_ref().map(|open| open.trace_start);
            return self.end(end, EpisodeEndReason::PostShot);
        }
        let stalled = self
            .last_sample_us
            .is_some_and(|last| now_us - last > self.config.aiming.trace_gap_us + 100_000);
        if stalled && self.open.is_some() {
            self.last_sample_us = Some(now_us);
            let observation = self.machine.observe(&sample(now_us, 0, false));
            if let Some(event) = observation.ended {
                return self.close(event);
            }
        }
        Vec::new()
    }

    /// External end: pause, session end or post-shot (docs/08 §7).
    pub fn end(&mut self, t_us: i64, reason: EpisodeEndReason) -> Vec<EpisodeChange> {
        self.machine
            .end_episode(t_us, reason)
            .map(|event| self.close(event))
            .unwrap_or_default()
    }

    fn close(&mut self, event: EpisodeEvent) -> Vec<EpisodeChange> {
        let EpisodeEvent::Ended {
            index,
            start_t_us,
            end_t_us,
            valid_samples,
            reason,
            ..
        } = event
        else {
            return Vec::new();
        };
        let open = self.open.take().filter(|open| open.id == index);
        let shot_ids = open
            .as_ref()
            .map(|open| open.shot_ids.clone())
            .unwrap_or_default();
        let kind = if shot_ids.is_empty() {
            EpisodeKind::NonShot
        } else {
            EpisodeKind::Shot
        };
        // A shot episode ends at the end of its follow-through window.
        let shot_end = open
            .as_ref()
            .and_then(|o| o.shot_end_us(self.config.post_shot_us));
        let t_end_us = match (reason, shot_end) {
            (EpisodeEndReason::PostShot, Some(end)) => end,
            _ => end_t_us,
        };
        let episode = EpisodeView {
            id: index,
            t_start_us: open.as_ref().map_or(start_t_us, |o| o.t_start_us),
            t_end_us,
            kind,
            shot_ids,
            valid_samples,
            end_reason: reason,
            preview: open.as_ref().is_some_and(|o| o.preview),
        };
        let long_enough = episode.t_end_us - episode.t_start_us >= self.config.min_duration_us;
        let stored = kind == EpisodeKind::Shot || (long_enough && self.config.store_nonshot);
        if stored {
            self.stored.push(episode.clone());
        } else {
            self.discarded += 1;
        }
        vec![EpisodeChange::Ended { episode, stored }]
    }
}

fn sample(t_us: i64, seq: u64, valid: bool) -> AimSample {
    AimSample {
        t_us,
        seq,
        x_mm: f32::NAN,
        y_mm: f32::NAN,
        u_px: f32::NAN,
        v_px: f32::NAN,
        r_px: f32::NAN,
        conf: if valid { 255 } else { 0 },
        methods: 0,
        flags: if valid { flags::VALID } else { flags::REJECTED },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PERIOD: i64 = 33_333;

    fn tracker() -> EpisodeTracker {
        EpisodeTracker::new(EpisodeConfig {
            aiming: AimingConfig {
                acq_frames: 3,
                gap_break_us: 116_665,
                trace_gap_us: 1_500_000,
            },
            min_duration_us: 2_000_000,
            post_shot_us: 1_500_000,
            store_nonshot: true,
        })
    }

    fn feed(t: &mut EpisodeTracker, from: i64, to: i64, inside: bool, trace: Option<i64>) {
        let mut k = from / PERIOD;
        while k * PERIOD < to {
            t.observe(k * PERIOD, k as u64 + 1, inside, trace, false);
            k += 1;
        }
    }

    #[test]
    fn fr_trk_004_shot_episode_ends_after_the_post_shot_window_and_holds() {
        let mut t = tracker();
        feed(&mut t, 0, 3_000_000, true, Some(0));
        assert_eq!(t.state(), AimingState::Tracking);
        assert_eq!(t.shot(0, 3_000_000, None), Some(0));
        feed(&mut t, 3_000_000, 4_400_000, true, Some(0));
        assert!(t.advance(4_400_000).is_empty(), "window still open");
        feed(&mut t, 4_400_000, 4_600_000, true, Some(0));
        let ended = t.advance(4_600_000);
        let [EpisodeChange::Ended { episode, stored }] = ended.as_slice() else {
            panic!("post-shot end expected: {ended:?}");
        };
        assert!(stored);
        assert_eq!(episode.kind, EpisodeKind::Shot);
        assert_eq!(episode.shot_ids, vec![0]);
        assert_eq!(episode.t_end_us, 4_500_000);
        assert_eq!(episode.end_reason, EpisodeEndReason::PostShot);
        // Still inside the canvas and the trace not released: no new episode.
        feed(&mut t, 4_600_000, 8_000_000, true, Some(0));
        assert!(t.current().is_none());
        // The live trace released the latch (new trace episode): restart.
        feed(&mut t, 8_000_000, 8_200_000, true, Some(8_000_000));
        assert_eq!(t.current(), Some(1));
    }

    #[test]
    fn fr_trk_003_short_non_shot_episodes_are_counted_long_ones_stored() {
        let mut t = tracker();
        // 1 s on target, then off the canvas: discarded (< 2 s).
        feed(&mut t, 0, 1_000_000, true, Some(0));
        feed(&mut t, 1_000_000, 3_000_000, false, Some(0));
        assert_eq!(t.discarded, 1);
        assert!(t.stored.is_empty());
        // 3 s hold without a shot: stored as a non-shot episode.
        feed(&mut t, 3_000_000, 6_000_000, true, Some(3_000_000));
        feed(&mut t, 6_000_000, 8_000_000, false, Some(3_000_000));
        assert_eq!(t.stored.len(), 1);
        assert_eq!(t.stored[0].kind, EpisodeKind::NonShot);
        assert_eq!(t.stored[0].end_reason, EpisodeEndReason::TargetLost);
        assert!(t.stored[0].t_end_us - t.stored[0].t_start_us >= 2_000_000);
    }

    /// Syncs `synced` and compares it with `stored`.
    fn follows(t: &mut EpisodeTracker, synced: &mut Vec<EpisodeView>) {
        t.sync_into(synced);
        let json = |episodes: &[EpisodeView]| serde_json::to_value(episodes).expect("json");
        assert_eq!(json(synced), json(&t.stored));
    }

    /// FR-NET-011, design D3 of `state-bounded-lists`: a sync copies only
    /// the changed episodes, and the synced list still equals `stored`
    /// after each step: new non-shot and shot episodes, a late shot that
    /// attaches to an earlier episode, and a rollback of the list.
    #[test]
    fn fr_trk_003_snapshot_episodes_follow_the_tracker() {
        let mut t = tracker();
        let mut synced = Vec::new();
        follows(&mut t, &mut synced);
        // Three non-shot episodes of 3 s.
        for start in [0, 5_000_000, 10_000_000] {
            feed(&mut t, start, start + 3_000_000, true, Some(start));
            feed(
                &mut t,
                start + 3_000_000,
                start + 5_000_000,
                false,
                Some(start),
            );
            follows(&mut t, &mut synced);
        }
        assert_eq!(synced.len(), 3);
        // A shot episode.
        feed(&mut t, 15_000_000, 18_000_000, true, Some(15_000_000));
        t.shot(1, 18_000_000, None);
        feed(&mut t, 18_000_000, 19_600_000, true, Some(15_000_000));
        assert_eq!(t.advance(19_600_000).len(), 1);
        follows(&mut t, &mut synced);
        assert_eq!(synced.len(), 4);
        // A promoted late shot attaches to the first episode.
        let first = Some(t.stored[0].id);
        let (attached, changes) = t.attach_promoted(2, 2_000_000, first, (0, 3_000_000), 100);
        assert_eq!((attached, changes.len()), (first, 0));
        follows(&mut t, &mut synced);
        assert_eq!(synced[0].kind, EpisodeKind::Shot);
        assert_eq!(synced[0].shot_ids, vec![2]);
        // A rollback gives the caller an earlier list with a stale entry.
        let mut stale = synced.clone();
        stale[0].kind = EpisodeKind::NonShot;
        stale.truncate(2);
        synced = stale;
        t.resync_all();
        follows(&mut t, &mut synced);
    }

    #[test]
    fn fr_trk_002_consecutive_shots_share_an_episode_and_pause_ends_it() {
        let mut t = tracker();
        feed(&mut t, 0, 2_000_000, true, Some(0));
        t.shot(0, 2_000_000, None);
        feed(&mut t, 2_000_000, 2_500_000, true, Some(0));
        t.shot(1, 2_500_000, None);
        // The window now runs from the second shot.
        feed(&mut t, 2_500_000, 3_800_000, true, Some(0));
        assert!(t.advance(3_800_000).is_empty());
        let ended = t.end(3_900_000, EpisodeEndReason::Pause);
        let [EpisodeChange::Ended { episode, .. }] = ended.as_slice() else {
            panic!("pause ends the episode");
        };
        assert_eq!(episode.shot_ids, vec![0, 1]);
        assert_eq!(episode.end_reason, EpisodeEndReason::Pause);
    }
}
