//! Aim input of the actor: the simulator (FR-SIM-001), camera samples, the
//! live-trace latch, episode observation (FR-TRK-001/002) and the periodic
//! tick that drives timers and follow-through completion.

use super::Actor;
use crate::history;
use oosst_core::session::SessionStatus;
use serde_json::json;
use std::time::Instant;

impl Actor {
    /// Aim is tracked while running, and in CREATED with preview on
    /// (docs/12 §2: preview runs tracking without registering shots).
    pub(crate) fn simulator_tracking(&self) -> bool {
        self.engine.as_ref().is_some_and(|engine| {
            engine.status == SessionStatus::Running
                || (engine.status == SessionStatus::Created && engine.preview)
        })
    }

    /// One actor tick (30 Hz): session clock, engine timers, simulator,
    /// episode time-outs and follow-through completion.
    pub(crate) fn tick(&mut self) {
        if self.engine.is_none() {
            return;
        }
        self.refresh_clock();
        let now = self.clock_us;
        self.trace_gate.advance(now);
        if self.snapshot.input_mode == "simulator" && self.simulator_tracking() {
            self.simulator_step();
        } else if self.snapshot.input_mode == "camera" {
            self.camera_state_tick += 1;
            if self.camera_state_tick.is_multiple_of(30) {
                self.publish_state();
            }
        }
        self.advance_episodes();
        self.complete_followthrough();
    }

    fn advance_episodes(&mut self) {
        let trace_start = self.trace_gate.episode_start_us();
        let now = self.clock_us;
        let changes = self
            .episodes
            .as_mut()
            .map(|tracker| tracker.advance(now, trace_start))
            .unwrap_or_default();
        self.emit_episode_changes(changes);
    }

    /// One simulator step at the session clock: fires the automatic shot
    /// planned for this interval at its exact planned time, then publishes
    /// the current aim (FR-SIM-001).
    pub(crate) fn simulator_step(&mut self) {
        let now_us = self.clock_us;
        self.simulator_ticks += 1;
        let due = oosst_core::simulator_shot_due(self.simulator_last_us, now_us);
        if let Some(shot_us) = due {
            if let Some(aim) = self.publish_simulator_aim_at(shot_us) {
                let aim = Ok(super::shots::DecisionAim {
                    x_mm: aim.x_mm,
                    y_mm: aim.y_mm,
                    pos_approx: false,
                });
                // The gate refuses when a manual shot already used this
                // trace or the re-arm time exceeds the simulated exit; the
                // engine refuses in preview or outside a window.
                if let Err(reason) =
                    self.decide_shot(shot_us, super::view::SoundSource::Simulator, aim, false)
                {
                    self.simulator_skipped_shots += 1;
                    tracing::debug!(
                        shot_us,
                        skipped = self.simulator_skipped_shots,
                        reason,
                        "simulated automatic shot skipped"
                    );
                }
            }
        }
        if due != Some(now_us) {
            self.publish_simulator_aim_at(now_us);
        }
        self.simulator_last_us = self.simulator_last_us.max(now_us);
        if self.simulator_ticks.is_multiple_of(30) {
            self.publish_state();
        }
    }

    pub(crate) fn publish_simulator_aim_at(
        &mut self,
        t_us: i64,
    ) -> Option<oosst_core::AimPosition> {
        let target = self.target.as_ref()?;
        let motion = oosst_core::simulator_aim(target, t_us);
        let aim = oosst_core::AimPosition {
            x_mm: motion.x_mm + self.snapshot.zero_x_mm,
            y_mm: motion.y_mm + self.snapshot.zero_y_mm,
        };
        self.push_aim(t_us, aim.x_mm, aim.y_mm);
        Some(aim)
    }

    /// One accepted aim sample: live trace, recording, episodes, `aim`.
    fn push_aim(&mut self, t_us: i64, x_mm: f64, y_mm: f64) {
        self.aim_seq += 1;
        let seq = self.aim_seq;
        self.trace_gate.push(x_mm, y_mm, t_us, seq);
        self.record_trace_point();
        self.last_aim_us = self.last_aim_us.max(t_us);
        let inside = !self.trace_gate.outside_canvas(x_mm, y_mm);
        let trace_start = self.trace_gate.episode_start_us();
        let preview = self.engine.as_ref().is_some_and(|engine| engine.preview);
        let changes = self
            .episodes
            .as_mut()
            .map(|tracker| tracker.observe(t_us, seq, inside, trace_start, preview))
            .unwrap_or_default();
        self.emit_aim(t_us, seq, x_mm, y_mm);
        self.emit_episode_changes(changes);
    }

    pub(crate) fn emit_aim(&mut self, t_us: i64, seq: u64, x_mm: f64, y_mm: f64) {
        let _ = self.events.send(crate::ServerEvent {
            kind: "aim",
            ch: "aim",
            seq,
            t_us,
            data: json!({"x_mm": x_mm, "y_mm": y_mm}),
        });
    }

    /// A valid camera sample (A6: in order, at its own time).
    pub(crate) fn camera_aim(&mut self, at: Instant, x_mm: f64, y_mm: f64) {
        if self.snapshot.input_mode != "camera" || !self.simulator_tracking() {
            return;
        }
        self.refresh_clock();
        let Some(t_us) = self.session_time(at) else {
            return;
        };
        self.push_aim(t_us, x_mm, y_mm);
    }

    pub(crate) fn tracking_lost(&mut self) {
        self.refresh_clock();
        let now = self.clock_us;
        self.trace_gate.observe_absence(now);
        let seq = self.aim_seq;
        let _ = self.events.send(crate::ServerEvent {
            kind: "tracking_lost",
            ch: "aim",
            seq,
            t_us: now,
            data: json!({}),
        });
    }

    pub(crate) fn record_trace_point(&mut self) {
        if !self.recording {
            return;
        }
        if let (Some(point), Some(episode_start_us)) = (
            self.trace_gate.latest_point(),
            self.trace_gate.episode_start_us(),
        ) {
            if point.seq == self.aim_seq
                && self
                    .recorded_points
                    .last()
                    .is_none_or(|last| last.point.seq != point.seq)
            {
                self.recorded_points.push(history::RecordedPoint {
                    episode_start_us,
                    point,
                });
            }
        }
    }
}
