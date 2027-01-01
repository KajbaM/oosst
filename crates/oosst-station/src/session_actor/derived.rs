//! The views of the snapshot that come from the core engine: the clock, the
//! timer, the totals and the allowed commands (FR-SES-002, FR-SCO-005).

use super::view::SessionActions;
use super::Actor;
use oosst_core::session::{
    self, Command as EngineCommand, SessionState, SessionStatus, ShotStatus,
};

impl Actor {
    /// Refreshes the clock-driven views (cheap; for frequent reads).
    pub(crate) fn sync_clock_views(&mut self) {
        self.snapshot.now_us = self.clock_us;
        if let Some(engine) = self.engine.as_ref() {
            self.snapshot.elapsed_us = session::active_and_paused_us(engine).0;
            self.snapshot.timer = Some(session::timer_view(engine));
        }
    }

    /// Derives the session fire mode from the fire modes of its shots that
    /// are not deleted (FR-SHOT-015). A shot without a fire mode (another
    /// source, or a session stored before it existed) has no effect: when
    /// no shot has a fire mode and such shots exist, the stored session
    /// fire mode stays.
    fn derive_fire_mode(&mut self) {
        let shots = || {
            self.snapshot
                .shots
                .iter()
                .filter(|shot| shot.status != ShotStatus::Deleted)
        };
        let derived =
            oosst_core::audio::SessionFireMode::of_shots(shots().filter_map(|shot| shot.fire_mode));
        if derived.is_some() || shots().all(|shot| shot.fire_mode.is_some()) {
            self.snapshot.fire_mode = derived;
        }
    }

    /// Refreshes the snapshot's derived views from the engine.
    pub(crate) fn sync_snapshot(&mut self) {
        self.derived_stale = false;
        self.snapshot.now_us = self.clock_us;
        self.derive_fire_mode();
        if let Some(tracker) = self.episodes.as_mut() {
            // Only the changed episodes (FR-NET-011, design D3).
            tracker.sync_into(&mut self.snapshot.episodes);
            self.snapshot.episodes_discarded = tracker.discarded;
            self.snapshot.aiming_state = Some(tracker.state());
            self.snapshot.current_episode_id = tracker.current();
        }
        let Some(engine) = self.engine.as_ref() else {
            return;
        };
        self.snapshot.status = status_name(engine.status).to_owned();
        let summary = session::summary(engine);
        self.snapshot.elapsed_us = summary.active_us;
        self.snapshot.timer = Some(session::timer_view(engine));
        self.snapshot.preview = engine.preview;
        self.snapshot.sighter = engine.sighter;
        self.snapshot.shot_kind = engine.current_shot_kind();
        self.snapshot.discard_at_us = engine.discard_at_us;
        self.snapshot.summary = Some(summary);
        self.snapshot.elimination_points = session::elimination_points(engine);
        self.snapshot.actions = available_actions(engine);
        self.snapshot.phase_accepts_shots = Some(engine.current_step.is_some_and(|step| {
            engine
                .step_phase(step)
                .is_some_and(|(_, phase)| phase.accept_shots && phase.shot_kind.is_some())
        }));
        self.snapshot.zero_proposal = self.zero_proposal();
        self.sync_swap();
    }
}

pub(crate) fn status_name(status: SessionStatus) -> &'static str {
    match status {
        SessionStatus::Created => "created",
        SessionStatus::Running => "running",
        SessionStatus::Paused => "paused",
        SessionStatus::Ended => "ended",
        SessionStatus::Recovered => "recovered",
        SessionStatus::Cancelled => "cancelled",
        SessionStatus::Discarded => "discarded",
        SessionStatus::Deleted => "deleted",
    }
}

/// The commands that the engine allows now (A2: the UI shows what the core
/// allows instead of re-implementing the lifecycle).
pub(super) fn available_actions(engine: &SessionState) -> SessionActions {
    // The core check of each command, without a copy of the engine
    // (`shot-work-flat` D3, NFR-REL-002).
    let can = |command: EngineCommand| engine.allows(&command);
    SessionActions {
        start: can(EngineCommand::Start),
        cancel: can(EngineCommand::Cancel),
        pause: can(EngineCommand::Pause),
        resume: can(EngineCommand::Resume),
        end: can(EngineCommand::End),
        preview: can(EngineCommand::SetPreview {
            on: !engine.preview,
        }),
        sighter: can(EngineCommand::SetSighter {
            on: !engine.sighter,
        }),
        next_phase: can(EngineCommand::NextPhase),
        skip: can(EngineCommand::Skip),
        target_confirm: can(EngineCommand::ConfirmTargetSwap),
        undo: can(EngineCommand::Undo),
        shot_edit: Some(engine.check_shot_edit().is_ok()),
        discard: can(EngineCommand::Discard { confirm: true }),
        discard_undo: can(EngineCommand::UndoDiscard),
    }
}
