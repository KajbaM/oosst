//! Aim input of the actor: the simulator (FR-SIM-001), camera samples, the
//! live-trace latch, episode observation (FR-TRK-001/002) and the periodic
//! tick that drives timers and follow-through completion.

use super::Actor;
use crate::history;
use oosst_core::session::SessionStatus;
use oosst_core::vision::AimingState;
use serde_json::{json, Value};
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
        self.release_held_sounds(Instant::now());
        self.take_sensors();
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
        let now = self.clock_us;
        let changes = self
            .episodes
            .as_mut()
            .map(|tracker| tracker.advance(now))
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
                    interp: None,
                    zero: None,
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
        let data = json!({"x_mm": x_mm, "y_mm": y_mm});
        self.push_aim_data(t_us, x_mm, y_mm, Some(data));
    }

    /// [`Self::push_aim`] with the `aim` event data to publish. `None`:
    /// the sample was sent before as provisional (FR-DET-009).
    fn push_aim_data(&mut self, t_us: i64, x_mm: f64, y_mm: f64, data: Option<Value>) {
        self.aim_seq += 1;
        let seq = self.aim_seq;
        self.trace_gate.push(x_mm, y_mm, t_us, seq);
        self.record_trace_point();
        if let Some(raw) = self.raw_pixels.take() {
            let in_trace = self
                .run_points
                .back()
                .is_some_and(|last| last.point.seq == seq);
            if !in_trace {
                self.record_frame(t_us, Some((x_mm, y_mm)), raw);
            }
        }
        self.last_aim_us = self.last_aim_us.max(t_us);
        let inside = !self.trace_gate.outside_canvas(x_mm, y_mm);
        let trace_start = self.trace_gate.episode_start_us();
        let preview = self.engine.as_ref().is_some_and(|engine| engine.preview);
        let changes = self
            .episodes
            .as_mut()
            .map(|tracker| tracker.observe(t_us, seq, inside, trace_start, preview))
            .unwrap_or_default();
        if let Some(data) = data {
            self.emit_aim_data(t_us, seq, data);
        }
        self.note_episode_starts(&changes);
        self.emit_episode_changes(changes);
    }

    /// Gives a started episode to the run that contains its start
    /// (FR-TRK-002). Only visible samples start an episode, so this run is
    /// the run of the live trace.
    fn note_episode_starts(&mut self, changes: &[super::episodes::EpisodeChange]) {
        for change in changes {
            if let super::episodes::EpisodeChange::Started { id, t_start_us, .. } = change {
                if let Some(run) = self
                    .runs
                    .last_mut()
                    .filter(|run| run.start_us <= *t_start_us && run.episode_id.is_none())
                {
                    run.episode_id = Some(*id);
                }
            }
        }
    }

    pub(crate) fn emit_aim(&mut self, t_us: i64, seq: u64, x_mm: f64, y_mm: f64) {
        self.emit_aim_data(t_us, seq, json!({"x_mm": x_mm, "y_mm": y_mm}));
    }

    fn emit_aim_data(&mut self, t_us: i64, seq: u64, data: Value) {
        self.camera_confirmed = None;
        let _ = self.events.send(crate::ServerEvent {
            kind: "aim",
            ch: "aim",
            seq,
            t_us,
            data,
            audience: crate::access::Class::Public,
            text: None,
            frame: None,
            session_id: None,
        });
    }

    /// One camera frame's tracker sample, in frame order (A6, FR-TRK-001).
    /// A sample with an aim point goes to the live trace and the `aim`
    /// channel with its flags (FR-DET-010: `INTERP_JOIN`). A rejected
    /// sample goes to the aiming machine only, so TRACKING becomes
    /// HOLD_LOST by frame time (docs/08 §7).
    ///
    /// FR-DET-009 (docs/08 §6.2): a provisional sample goes to the `aim`
    /// channel only, marked `provisional`. Its classified sample then
    /// feeds the session without a second `aim` message, or, as a spike,
    /// sends `aim.retract` with the frame seq.
    pub(crate) fn camera_sample(&mut self, camera: crate::camera::CameraSample) {
        let arrival = Instant::now();
        if self.snapshot.input_mode != "camera" || !self.simulator_tracking() {
            return;
        }
        // The camera runs before the session starts. A frame from before the
        // start is not a part of the session (FR-DATA-003).
        if self.clock_origin.is_some_and(|origin| camera.at < origin) {
            return;
        }
        self.newest_camera_at = self.newest_camera_at.max(Some(camera.at));
        self.refresh_clock();
        let Some(t_us) = self.session_time(camera.at) else {
            return;
        };
        let sample = camera.sample;
        let data = camera.aim.map(|aim| {
            let mut flags = sample.flags;
            if camera.interpolated_join {
                flags |= oosst_core::vision::flags::INTERP_JOIN;
            }
            let mut data = json!({
                "x_mm": aim.x_mm,
                "y_mm": aim.y_mm,
                "flags": flags,
                "conf": f64::from(sample.conf) / 255.0,
                "methods": sample.methods,
            });
            if camera.provisional {
                data["provisional"] = json!(true);
            }
            data
        });
        if camera.provisional {
            if let Some(data) = data {
                self.camera_provisional = Some(sample.seq);
                self.record_latency(&camera, arrival);
                self.emit_aim_data(t_us, sample.seq, data);
            }
            return;
        }
        let sent = self.camera_provisional == Some(sample.seq);
        if self.camera_provisional.is_some_and(|seq| seq <= sample.seq) {
            self.camera_provisional = None;
        }
        self.camera_counts.count(&sample, camera.aim.is_some());
        let (Some(aim), Some(data)) = (camera.aim, data) else {
            if sent && sample.flags & oosst_core::vision::flags::SPIKE != 0 {
                let _ = self.events.send(crate::ServerEvent {
                    kind: crate::hub::AIM_RETRACT,
                    ch: crate::hub::AIM_RETRACT,
                    seq: sample.seq,
                    t_us,
                    data: json!({"seq": sample.seq, "t_us": t_us}),
                    audience: crate::access::Class::Public,
                    text: None,
                    frame: None,
                    session_id: None,
                });
            }
            self.release_confirmed(t_us);
            self.record_frame(t_us, None, raw_pixels(&sample));
            if let Some(frame) = camera.unscaled {
                self.feed_wizard_unscaled(frame, t_us, &sample);
            }
            self.camera_rejected(t_us);
            return;
        };
        self.camera_loss_reported = false;
        self.camera_absent_since_us = None;
        self.feed_wizard(t_us, sample.u_px, sample.v_px, sample.r_px);
        // The raw detection is stored with the sample (FR-DATA-007).
        self.raw_pixels = Some(raw_pixels(&sample));
        if camera.raw_frame.is_some() {
            self.raw_frame = camera.raw_frame;
        }
        if !sent {
            self.record_latency(&camera, arrival);
        }
        self.push_aim_data(t_us, aim.x_mm, aim.y_mm, (!sent).then_some(data));
        if sent {
            self.camera_confirmed = Some(sample.seq);
        }
    }

    /// Tells the hub to release the confirmed last sample (FR-DET-009,
    /// docs/08 §6.2). The next `aim` message releases a held sample. A
    /// frame without an aim point sends none, so without this the last
    /// sample before a tracking loss is late.
    fn release_confirmed(&mut self, t_us: i64) {
        let Some(seq) = self.camera_confirmed.take() else {
            return;
        };
        let _ = self.events.send(crate::ServerEvent {
            kind: crate::hub::AIM_CONFIRM,
            ch: "aim",
            seq,
            t_us,
            data: json!({"seq": seq}),
            audience: crate::access::Class::Public,
            text: None,
            frame: None,
            session_id: None,
        });
    }

    /// Records the time from the frame time to the `aim` emission
    /// (`lat_capture_ms`, FR-NET-005), and its stages with the vision end
    /// and the arrival in the actor (`shot-work-flat` design D1).
    fn record_latency(&mut self, camera: &crate::camera::CameraSample, arrival: Instant) {
        self.aim_latency
            .record(Instant::now(), camera.at, camera.vision_end, Some(arrival));
    }

    /// A camera sample without an aim point: the aiming machine sees the
    /// frame as not visible. The first frame that ends TRACKING reports the
    /// tracking loss. While the trace is held, each such frame is a target
    /// loss for the re-arm rule (FR-TRK-002, docs/08 §7): the held trace
    /// already made the aiming state leave TRACKING.
    ///
    /// The clients have a live trace of their own. So a loss outside
    /// TRACKING (a held trace, or a trace too short for an episode) is also
    /// reported, one time, after the gap break. The report has the time of
    /// the first frame of the loss, so the clients re-arm with the station.
    fn camera_rejected(&mut self, t_us: i64) {
        let trace_start = self.trace_gate.episode_start_us();
        let preview = self.engine.as_ref().is_some_and(|engine| engine.preview);
        let seq = self.aim_seq;
        let Some(tracker) = self.episodes.as_mut() else {
            return;
        };
        let since_us = *self.camera_absent_since_us.get_or_insert(t_us);
        let lasts = t_us.saturating_sub(self.last_aim_us) > tracker.gap_break_us();
        let tracking = tracker.state() == AimingState::Tracking;
        let changes = tracker.observe(t_us, seq, false, trace_start, preview);
        let lost = tracking && tracker.state() != AimingState::Tracking;
        self.emit_episode_changes(changes);
        if lost {
            self.report_tracking_lost(t_us);
            self.camera_loss_reported = true;
            return;
        }
        if self.trace_gate.is_held() {
            self.trace_gate.observe_absence(t_us);
        }
        if lasts && !self.camera_loss_reported && !self.trace_gate.is_empty() {
            self.report_tracking_lost(since_us);
            self.camera_loss_reported = true;
        }
    }

    /// The input loop saw no camera sample for the gap break (a stall).
    pub(crate) fn tracking_lost(&mut self) {
        self.refresh_clock();
        if self.camera_loss_reported {
            return;
        }
        let now = self.clock_us;
        self.report_tracking_lost(now);
    }

    pub(super) fn report_tracking_lost(&mut self, t_us: i64) {
        self.trace_gate.observe_absence(t_us);
        let seq = self.aim_seq;
        let _ = self.events.send(crate::ServerEvent {
            kind: "tracking_lost",
            ch: "aim",
            seq,
            t_us,
            data: json!({}),
            audience: crate::access::Class::Public,
            text: None,
            frame: None,
            session_id: None,
        });
    }

    /// Records a camera frame that is not in a trace (A9, FR-DATA-003). The
    /// trace samples go through `record_trace_point`.
    fn record_frame(&mut self, t_us: i64, aim_mm: Option<(f64, f64)>, raw: history::RawPixels) {
        if self.recording {
            self.recorded_frames
                .push(history::RecordedFrame { t_us, aim_mm, raw });
        }
    }

    /// Records the newest sample of the live trace or, while the trace is
    /// held, of the last held run with the run start as `episode_start_us`
    /// (FR-TRK-002, docs/16 §5.3). Only one of the two gets samples at a
    /// time, so the samples stay in time order. The run spans and the point
    /// ring get the sample also when the session is not recorded.
    pub(crate) fn record_trace_point(&mut self) {
        let latest = if self.trace_gate.is_held() {
            self.trace_gate
                .held_runs()
                .last()
                .and_then(|run| Some((run.start_us, *run.points.back()?)))
        } else {
            self.trace_gate
                .episode_start_us()
                .zip(self.trace_gate.latest_point())
        };
        let Some((episode_start_us, point)) = latest else {
            return;
        };
        if point.seq != self.aim_seq
            || self
                .run_points
                .back()
                .is_some_and(|last| last.point.seq == point.seq)
        {
            return;
        }
        let recorded = history::RecordedPoint {
            episode_start_us,
            point,
            raw: self.raw_pixels,
        };
        match self.runs.last_mut() {
            Some(run) if run.start_us == episode_start_us => {
                run.last_us = run.last_us.max(point.t_us);
            }
            _ => self.runs.push(super::RunSpan {
                start_us: episode_start_us,
                last_us: point.t_us,
                episode_id: None,
            }),
        }
        let oldest = point.t_us.saturating_sub(super::RUN_POINTS_US);
        while self
            .run_points
            .front()
            .is_some_and(|first| first.point.t_us < oldest)
        {
            self.run_points.pop_front();
        }
        self.run_points.push_back(recorded.clone());
        if self.recording {
            self.recorded_points.push(recorded);
        }
    }
}

/// The stored detection of a tracker sample (docs/16 §5.3).
fn raw_pixels(sample: &oosst_core::vision::AimSample) -> history::RawPixels {
    history::RawPixels {
        u_px: sample.u_px,
        v_px: sample.v_px,
        r_px: sample.r_px,
        conf: sample.conf,
        methods: sample.methods,
        flags: sample.flags,
        frame_seq: sample.seq,
    }
}
