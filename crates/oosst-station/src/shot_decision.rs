//! Sound candidate to shot decision (docs/09 §5, §5.2, §6.1;
//! FR-SHOT-004, FR-SHOT-006, FR-SHOT-007).
//!
//! The input loop calls [`ShotDecider::poll`] every tick. For each
//! candidate the decider:
//! 1. Labels the candidate `live` or `dry` with core `classify_candidate`
//!    and the fingerprints of the current equipment profile (FR-SHOT-015).
//!    A live shot gets the fire mode of the profile gun type. Then it
//!    calculates `t_shot = t_onset + av_offset_us + shot.delay_us[kind]`
//!    with core `shot_time_us`.
//! 2. Waits until an aim sample at or after `t_shot` exists (plus the G7
//!    confirmation window), or until the timeout (core `DecisionTiming`).
//! 3. Gets the G4 and G7 context from the camera history and evaluates
//!    G1–G7 with core `gates::evaluate`.
//! 4. Sends an accepted shot to the session actor. The actor can still
//!    reject it (for example the trace re-arm rule).
//!    The input loop does not wait for the answer: the camera samples
//!    continue (NFR-LAT-001). The actor gives its verdict at once. The
//!    decider makes the next decision after the verdict, so the history of
//!    accepted shots has the order of the decisions. It does not wait for
//!    the commit: on a slow disk, the camera samples of the next shot would
//!    be gone (NFR-REL-023).
//! 5. Records the decision with its reason code and broadcasts it after the
//!    commit of the shot (NFR-REL-001), in the order of the decisions.
//! 6. Keeps the gate input with the decision (FR-SHOT-012), and sends the
//!    500 Hz envelope of 250 ms before to 250 ms after the onset when that
//!    window is complete (FR-SHOT-010). The envelope comes from a copy of
//!    the `audio.env.v1` records that go to the session store, so the
//!    audio callback does not change (A4).

use crate::{
    audio::{EnvelopeRecord, SoundCandidate},
    session_actor::{AudioMeta, InputView, SoundUse},
    wizard_api, AppState, Command, ServerEvent,
};
use oosst_core::audio::event_record::{
    envelope_window, envelope_window_complete, ENVELOPE_HALF_WINDOW_US,
};
use oosst_core::audio::{
    evaluate, AcceptedHistory, AimingContext, DecisionTiming, DecisionTrigger, FireMode,
    GateDecision, GateInputs, GateParams, GateStatus, Label, RecordedGateInput, RejectReason,
    SessionGate, SoundVerdict,
};
use oosst_core::settings::{SaveSnippets, Settings};
use serde_json::{json, Value};
use std::{collections::VecDeque, sync::Arc, time::Instant};
use tokio::sync::oneshot;

/// `trace.interp_max_ms` when no camera is selected (auto at 30 fps).
const DEFAULT_INTERP_MAX_US: i64 = 83_333;
/// `audio.env.v1` records kept for the envelope windows: 2 s at 500 Hz, and
/// the records of a full queue. After a pause of the input loop (a slow
/// disk), all records of the queue come at once, and the window of a sound
/// is at their start.
const ENVELOPE_HISTORY: usize = 1_000 + crate::audio::ENVELOPE_QUEUE;
/// After this time from the onset, the decider sends the envelope window
/// with the records that it has (for example after an audio stop).
const ENVELOPE_WAIT_US: i64 = ENVELOPE_HALF_WINDOW_US + 500_000;

/// The camera samples that the input loop has forwarded to the session
/// actor. The decider decides only on forwarded samples, so the actor has
/// every sample that a decision uses (for example the re-arm of its trace
/// gate) before the decision arrives.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Forwarded {
    /// The newest forwarded classified sample (valid or not).
    pub classified_at: Option<Instant>,
    /// The newest forwarded sample, the held sample included. In a replay,
    /// the data clock follows it (FR-DATA-009).
    pub newest_at: Option<Instant>,
    /// When the camera gave its newest frame. The sample of this frame can
    /// come later (docs/09 §5.2).
    pub read_at: Option<Instant>,
}

/// A decision that waits for the end of its envelope window.
struct EnvelopeWait {
    candidate_id: u64,
    onset_us: i64,
}

struct Pending {
    sound: SoundCandidate,
    /// The live or dry label of the candidate (FR-SHOT-015).
    label: Label,
    /// `dry` for a dry label, else the fire mode of the equipment profile.
    fire_mode: FireMode,
    /// The A/V offset of the shot time (docs/09 §6.1).
    av_offset_us: i64,
    t_shot_us: i64,
    timing: DecisionTiming,
}

/// A decision of the gates, with the values for its record.
struct Decided {
    pending: Pending,
    decision: GateDecision,
    settings: Arc<Settings>,
    trigger: Option<DecisionTrigger>,
    pos_approx: Option<bool>,
    meta: AudioMeta,
    /// The session of the decision, its status and its time.
    session_id: Option<String>,
    status: String,
    now_us: i64,
    /// The session logs its decisions (a camera session that runs or is
    /// paused).
    in_session: bool,
    /// The actor logs every decision that it receives (A10).
    logged_by_actor: bool,
}

type ShotAnswer = Result<(), String>;

/// The two answers of the session actor to an accepted shot.
struct ShotAnswers {
    verdict: oneshot::Receiver<ShotAnswer>,
    stored: oneshot::Receiver<ShotAnswer>,
}

/// A decision that waits for its publication. `stored` is `None` when
/// nothing of it needs a commit.
struct Publication {
    stored: Option<oneshot::Receiver<ShotAnswer>>,
    decided: Box<Decided>,
}

/// Decides sound candidates; owns the session's accepted-shot history.
#[derive(Default)]
pub struct ShotDecider {
    pending: Vec<Pending>,
    history: AcceptedHistory,
    /// The input of the sounds in `history`. Its levels are not comparable
    /// with the levels of another microphone (G5, FR-SHOT-004).
    input_id: Option<String>,
    session_id: Option<String>,
    /// The verdicts of the user that `history` has (FR-SHOT-004).
    verdicts: Arc<Vec<SoundVerdict>>,
    trigger_seq: u64,
    synced: Option<Arc<Settings>>,
    /// The newest `audio.env.v1` records, oldest first.
    envelope: VecDeque<EnvelopeRecord>,
    envelope_waits: Vec<EnvelopeWait>,
    /// The accepted shot whose verdict did not come yet
    /// (`history-write-outbox` design D5).
    awaiting: Option<(ShotAnswers, Box<Decided>)>,
    /// The decisions that the clients do not have yet, oldest first.
    publications: VecDeque<Publication>,
}

impl ShotDecider {
    /// Ends the decision that waits for the session actor, when its verdict
    /// is there, and publishes the decisions whose commit is done. Returns
    /// `false` when the session actor stopped.
    async fn take_answers(&mut self, state: &AppState) -> bool {
        if let Some((mut answers, decided)) = self.awaiting.take() {
            match answers.verdict.try_recv() {
                Ok(verdict) => {
                    let stored = Some(answers.stored);
                    if !self.conclude(state, *decided, Some(verdict), stored).await {
                        return false;
                    }
                }
                Err(oneshot::error::TryRecvError::Empty) => {
                    self.awaiting = Some((answers, decided));
                }
                Err(oneshot::error::TryRecvError::Closed) => return false,
            }
        }
        self.publish_stored(state)
    }

    /// Publishes the oldest decisions up to the first one that waits for
    /// its commit. Returns `false` when the session actor stopped.
    fn publish_stored(&mut self, state: &AppState) -> bool {
        while let Some(next) = self.publications.front_mut() {
            let answer = match next.stored.as_mut().map(oneshot::Receiver::try_recv) {
                None => Ok(()),
                Some(Ok(answer)) => answer,
                Some(Err(oneshot::error::TryRecvError::Empty)) => return true,
                Some(Err(oneshot::error::TryRecvError::Closed)) => return false,
            };
            if let Some(next) = self.publications.pop_front() {
                self.publish(state, *next.decided, answer);
            }
        }
        true
    }

    /// True while a sound waits for its decision or its answer.
    pub fn is_open(&self) -> bool {
        !self.pending.is_empty() || self.awaiting.is_some() || !self.publications.is_empty()
    }

    /// Copies the `audio.env.v1` records that the input loop takes for the
    /// session store (FR-SHOT-010).
    pub fn observe_envelope(&mut self, records: &[EnvelopeRecord]) {
        self.envelope.extend(records.iter().copied());
        let excess = self.envelope.len().saturating_sub(ENVELOPE_HISTORY);
        self.envelope.drain(..excess);
    }

    /// Sends the envelope windows that are complete or that waited too
    /// long. Returns `false` when the session actor stopped.
    async fn send_envelopes(&mut self, state: &AppState, now_us: i64) -> bool {
        let latest_us = self.envelope.back().map(|record| record.at_us);
        let mut index = 0;
        while index < self.envelope_waits.len() {
            let wait = &self.envelope_waits[index];
            let complete =
                latest_us.is_some_and(|latest| envelope_window_complete(latest, wait.onset_us));
            if !complete && now_us < wait.onset_us + ENVELOPE_WAIT_US {
                index += 1;
                continue;
            }
            let wait = self.envelope_waits.remove(index);
            let values = envelope_window(
                self.envelope
                    .iter()
                    .map(|record| (record.at_us, record.record.level)),
                wait.onset_us,
            );
            let command = Command::SoundEnvelope {
                candidate_id: wait.candidate_id,
                values,
            };
            if state.commands.send(command).await.is_err() {
                return false;
            }
        }
        true
    }

    /// Decides the due candidates. In a replay it then tells the dataset
    /// camera how far the audio is decided (FR-DATA-009). Returns `false`
    /// when the session actor stopped.
    pub async fn poll(
        &mut self,
        state: &AppState,
        snapshot: &InputView,
        active: bool,
        camera_id: Option<&str>,
        forwarded: Forwarded,
    ) -> bool {
        let playback = state
            .camera_settings
            .simulator()
            .and_then(|simulator| simulator.playback.clone());
        // Before the poll: a sound that comes later is not in it.
        let handled_us = playback.as_ref().and_then(|playback| {
            // The handled time first: it is then never too late.
            let until = playback.audio_until_us();
            let backlog = state.audio.backlog_samples()?;
            Some(playback.handled_until_us(until, backlog))
        });
        let alive = self
            .poll_candidates(state, snapshot, active, camera_id, forwarded)
            .await;
        if let (Some(playback), Some(handled_us)) = (playback, handled_us) {
            // A sound that still waits holds the camera only at its shot
            // time, so the frames that it waits for can come.
            let waiting = self.pending.iter().map(|pending| pending.t_shot_us).min();
            let decided = match (waiting, state.camera_settings.simulator()) {
                (Some(t_shot_us), Some(simulator)) => {
                    handled_us.min(simulator.scenario_us(state.audio.instant_at(t_shot_us)))
                }
                _ => handled_us,
            };
            playback.note_decided_until(decided);
        }
        alive
    }

    async fn poll_candidates(
        &mut self,
        state: &AppState,
        snapshot: &InputView,
        active: bool,
        camera_id: Option<&str>,
        forwarded: Forwarded,
    ) -> bool {
        let app = state.app_settings.current();
        if self
            .synced
            .as_ref()
            .is_none_or(|synced| !Arc::ptr_eq(synced, &app))
        {
            state.audio.apply_settings(Arc::clone(&app));
            self.synced = Some(app);
        }
        // Before a session change: the answer belongs to the old session.
        if !self.take_answers(state).await {
            return false;
        }
        if snapshot.session_id != self.session_id {
            self.history.reset();
            self.session_id.clone_from(&snapshot.session_id);
            self.verdicts = Arc::default();
        }
        if !Arc::ptr_eq(&self.verdicts, &snapshot.verdicts) {
            self.verdicts = Arc::clone(&snapshot.verdicts);
            for verdict in self.verdicts.iter() {
                self.history.judge(verdict);
            }
        }
        let settings = state.audio.settings();
        while let Some(sound) = state.audio.pop_candidate() {
            let label = state.audio.label(&settings, &sound.candidate.features);
            let fire_mode = label.fire_mode(state.audio.live_fire_mode());
            let params = GateParams::from_settings(&settings, fire_mode);
            // A tap (FR-CAL-006) or a trigger (FR-CAL-017) of the wizard is
            // not a shot.
            if active {
                let trigger = self
                    .sounds_like_a_shot(&params, &sound, label.best_similarity())
                    .then(|| {
                        camera_id.is_some_and(|id| state.camera_settings.image_quality_ok(id))
                    });
                let (reply, answer) = oneshot::channel();
                let command = Command::WizardSound {
                    onset_at: state.audio.instant_at(sound.onset_us),
                    trigger,
                    reply,
                };
                if state.commands.send(command).await.is_err() {
                    return false;
                }
                match answer.await.unwrap_or(SoundUse::Shot) {
                    SoundUse::Shot => {}
                    SoundUse::Used => continue,
                    SoundUse::Accept(step) => {
                        // The store writes to the disk, so it must not hold
                        // the decisions (A4).
                        let state = state.clone();
                        tokio::spawn(async move { wizard_api::accept_trigger(&state, step).await });
                        continue;
                    }
                }
            }
            // The A/V offset of the current calibration version of the
            // session target, else the app setting (docs/09 §6, FR-CAL-006).
            let av_offset_us = state
                .camera_settings
                .calibration_version(&snapshot.target_id)
                .map_or(settings.av_offset_us, |version| version.params.av_offset_us);
            let t_shot_us = oosst_core::geometry::shot_time_us(
                sound.onset_us,
                i64::from(av_offset_us),
                i64::from(settings.shot.delay_us.get(label.kind)),
            );
            let interp_max_us = camera_id.map_or(DEFAULT_INTERP_MAX_US, |id| {
                state.camera_settings.interp_max_us(id)
            });
            let timing = DecisionTiming::new(
                t_shot_us,
                params.checks_recoil(),
                i64::from(settings.shot.confirm_window_ms) * 1000,
                interp_max_us,
            );
            self.pending.push(Pending {
                sound,
                label,
                fire_mode,
                av_offset_us: i64::from(av_offset_us),
                t_shot_us,
                timing,
            });
        }
        // In a replay, the timeout runs on the data clock, so a slow
        // pipeline does not force a decision (FR-DATA-009).
        let now_us = state.audio.us_since_epoch(
            state
                .camera_settings
                .decision_clock(forwarded.newest_at, Instant::now()),
        );
        let latest_us = camera_id
            .and(forwarded.classified_at)
            .map(|at| state.audio.us_since_epoch(at));
        // In a replay, the clock already follows the samples.
        let replay = state
            .camera_settings
            .simulator()
            .is_some_and(|simulator| simulator.playback.is_some());
        let frame_us = forwarded
            .read_at
            .filter(|_| !replay)
            .map(|at| state.audio.us_since_epoch(at));
        let mut index = 0;
        while self.awaiting.is_none() && index < self.pending.len() {
            let pending = &self.pending[index];
            // Without a camera session nothing can arrive: decide now.
            let trigger = if !active || !pending.sound.is_active() {
                Some(None)
            } else {
                pending.timing.due(latest_us, frame_us, now_us).map(Some)
            };
            let Some(trigger) = trigger else {
                index += 1;
                continue;
            };
            let pending = self.pending.remove(index);
            if !self
                .decide(state, snapshot, active, camera_id, pending, trigger)
                .await
            {
                return false;
            }
        }
        let alive = self.send_envelopes(state, now_us).await;
        let open = self.pending.len() + self.envelope_waits.len() + self.publications.len();
        state
            .audio
            .set_pending_decisions((open + usize::from(self.awaiting.is_some())) as u64);
        alive
    }

    /// The gates of the sound alone (docs/09 §5.1): the wizard has no aim
    /// point before the scale lock, and it checks the target itself.
    fn sounds_like_a_shot(
        &self,
        params: &GateParams,
        sound: &SoundCandidate,
        similarity: Option<f64>,
    ) -> bool {
        let mut params = params.clone();
        params.gates.recoil = false;
        let inputs = GateInputs {
            session: SessionGate::Accepting,
            candidate: &sound.candidate,
            onset_us: sound.onset_us,
            rapid_fire: false,
            history: &self.history,
            similarity,
            aiming: AimingContext::Aiming,
            motion: None,
        };
        evaluate(&params, &inputs).accepted()
    }

    async fn decide(
        &mut self,
        state: &AppState,
        snapshot: &InputView,
        active: bool,
        camera_id: Option<&str>,
        pending: Pending,
        trigger: Option<DecisionTrigger>,
    ) -> bool {
        let settings = state.audio.settings();
        let sound = &pending.sound;
        let input_id = sound.input_id();
        if input_id != self.input_id {
            self.history.forget_levels(sound.onset_us);
            self.input_id = input_id;
        }
        let params = GateParams::from_settings(&settings, pending.fire_mode);
        let t_shot_at = state.audio.instant_at(pending.t_shot_us);
        // G1 from the session engine state in the snapshot (docs/09 §5.3).
        // The phase at the shot time counts, also when it closed before
        // this decision (Q-SES-3).
        let closed = snapshot.closed_at(t_shot_at);
        let target_id = closed.map_or(&snapshot.target_id, |phase| &phase.target_id);
        let preview = snapshot.preview_at(t_shot_at);
        let session = match (snapshot.status.as_str(), snapshot.input_mode.as_str()) {
            ("running", "camera") if preview => SessionGate::Preview,
            ("ended", "camera") if closed.is_some() && preview => SessionGate::Preview,
            ("running" | "ended", "camera") if closed.is_some() => SessionGate::Accepting,
            ("running", "camera") if snapshot.phase_accepts_shots == Some(false) => {
                SessionGate::PhaseClosed
            }
            ("running", "camera") => SessionGate::Accepting,
            ("paused", "camera") => SessionGate::Paused,
            _ => SessionGate::NoSession,
        };
        let confirm = params.checks_recoil().then(|| {
            (
                i64::from(settings.shot.confirm_window_ms) * 1000,
                settings.shot.confirm_speed_mm_s,
            )
        });
        let context = match (active, camera_id) {
            (true, Some(id)) => state.camera_settings.shot_context(
                id,
                target_id,
                t_shot_at,
                confirm,
                pending.fire_mode.fire_kind(),
            ),
            (true, None) => Err("No camera selected".to_owned()),
            (false, _) => Err("No running camera session".to_owned()),
        };
        let (aiming, aim, motion, camera_detail) = match &context {
            Ok(context) => {
                let detail = context
                    .aiming
                    .as_ref()
                    .err()
                    .or(context.aim.as_ref().err())
                    .cloned();
                let aiming = if detail.is_none() {
                    AimingContext::Aiming
                } else {
                    AimingContext::NotAiming
                };
                (aiming, context.aim.clone(), context.motion, detail)
            }
            Err(error) => (
                AimingContext::DeviceLost,
                Err(error.clone()),
                None,
                Some(error.clone()),
            ),
        };
        let inputs = GateInputs {
            session,
            candidate: &sound.candidate,
            onset_us: sound.onset_us,
            rapid_fire: snapshot.rapid_fire_at(t_shot_at),
            history: &self.history,
            similarity: pending.label.best_similarity(),
            aiming,
            motion,
        };
        let mut decision = evaluate(&params, &inputs);
        let gate_input = RecordedGateInput::new(pending.fire_mode, &inputs);
        let gate_reason = decision.reason;
        if matches!(
            decision.reason,
            Some(RejectReason::NotAiming | RejectReason::DeviceLost)
        ) {
            if let Some(detail) = &camera_detail {
                decision.detail.clone_from(detail);
            }
        }
        if !sound.is_active() {
            decision.reject(
                RejectReason::DeviceLost,
                "Audio capture stopped or changed before decision",
            );
        }
        let mut pos_approx = None;
        let meta = AudioMeta {
            candidate_id: sound.id,
            onset_at: state.audio.instant_at(sound.onset_us),
            av_offset_us: pending.av_offset_us,
            features: json!(sound.candidate.features),
            similarity: decision.similarity,
            label: Some(pending.label),
            fire_mode: Some(pending.fire_mode),
            gate_input: Some(gate_input),
            gate_reason,
            aim: aim.as_ref().ok().copied(),
        };
        // A paused camera session logs its decisions too (G1 `paused`).
        let in_session = snapshot.input_mode == "camera"
            && (matches!(snapshot.status.as_str(), "running" | "paused")
                || (snapshot.status == "ended" && closed.is_some()));
        let mut shot = None;
        if decision.accepted() {
            match aim {
                Ok(trigger_aim) => {
                    pos_approx = Some(trigger_aim.pos_approx);
                    let (verdict, verdict_answer) = oneshot::channel();
                    let (reply, stored) = oneshot::channel();
                    let command = Command::AudioShot {
                        at: t_shot_at,
                        aim: Ok(trigger_aim),
                        meta: Some(meta.clone()),
                        verdict,
                        reply,
                    };
                    if state.commands.send(command).await.is_err() {
                        return false;
                    }
                    shot = Some(ShotAnswers {
                        verdict: verdict_answer,
                        stored,
                    });
                }
                // G4 is off and the target is not visible: the station
                // cannot store `unscored` shots yet (Q-SHOT-6).
                Err(error) => decision.reject(RejectReason::NotAiming, error),
            }
        }
        let decided = Decided {
            pending,
            decision,
            settings,
            trigger,
            pos_approx,
            meta,
            session_id: snapshot.session_id.clone(),
            status: snapshot.status.clone(),
            now_us: snapshot.now_us,
            in_session,
            logged_by_actor: shot.is_some(),
        };
        match shot {
            None => self.conclude(state, decided, None, None).await,
            // The result of a replay does not depend on the commit time
            // (A15, FR-DATA-009).
            Some(answers) if state.camera_settings.lossless() => match answers.stored.await {
                Ok(answer) => self.conclude(state, decided, Some(answer), None).await,
                Err(_) => false,
            },
            Some(answers) => {
                self.awaiting = Some((answers, Box::new(decided)));
                true
            }
        }
    }

    /// Ends a decision: records it in the history and sends it to the
    /// session, then to the clients when `stored` gives the commit.
    /// `verdict` is the verdict of the session actor on an accepted shot.
    /// Returns `false` when the session actor stopped.
    async fn conclude(
        &mut self,
        state: &AppState,
        mut decided: Decided,
        verdict: Option<ShotAnswer>,
        stored: Option<oneshot::Receiver<ShotAnswer>>,
    ) -> bool {
        if let Some(Err(error)) = verdict {
            decided
                .decision
                .reject(actor_reason(&error, &decided.status), error);
        }
        let decision = &decided.decision;
        let sound = &decided.pending.sound;
        if decision.accepted() && decided.session_id == self.session_id {
            self.history.record(
                sound.onset_us,
                decided.pending.label.kind,
                sound.candidate.features.peak_db,
            );
        }
        // A teach run keeps the candidates that pass G2 and G3, also
        // outside a session (FR-SHOT-005).
        if decision.statuses[1] != GateStatus::Fail && decision.statuses[2] != GateStatus::Fail {
            state.audio.offer_teach_sample(
                sound.onset_us,
                sound.candidate.features,
                i64::from(decided.settings.audio.refractory_ms) * 1000,
            );
        }
        if !decided.logged_by_actor && decided.in_session {
            // Gate rejections become session sound events (docs/16).
            let reason = decision.reason.map_or_else(String::new, |reason| {
                json!(reason).as_str().unwrap_or_default().to_owned()
            });
            if state
                .commands
                .send(Command::AudioRejected {
                    at: state.audio.instant_at(decided.pending.t_shot_us),
                    meta: decided.meta.clone(),
                    reason,
                    message: decision.detail.clone(),
                })
                .await
                .is_err()
            {
                return false;
            }
        }
        if decided.logged_by_actor || decided.in_session {
            self.envelope_waits.push(EnvelopeWait {
                candidate_id: sound.id,
                onset_us: sound.onset_us,
            });
        }
        self.publications.push_back(Publication {
            stored,
            decided: Box::new(decided),
        });
        self.publish_stored(state)
    }

    /// Sends a decision to the clients. `answer` is the result of the
    /// commit: a shot that the disk refused is not an accepted shot.
    fn publish(&mut self, state: &AppState, decided: Decided, answer: ShotAnswer) {
        let Decided {
            pending,
            mut decision,
            settings,
            trigger,
            pos_approx,
            status,
            now_us,
            ..
        } = decided;
        if let Err(error) = answer {
            if decision.accepted() {
                decision.reject(actor_reason(&error, &status), error);
            }
        }
        let event = decision_event(&pending, &decision, &settings, trigger, pos_approx);
        state.audio.record_event(event.clone());
        // Every decision reaches the clients, so a rejected shot and its
        // reason are visible in the live view (A10).
        self.trigger_seq += 1;
        let _ = state.events.send(ServerEvent {
            kind: "trigger",
            ch: "audio",
            seq: self.trigger_seq,
            t_us: now_us,
            data: event,
            audience: crate::access::Class::Public,
            text: None,
            frame: None,
            session_id: None,
        });
    }
}

/// Reason code of a rejection by the session actor.
fn actor_reason(message: &str, status: &str) -> RejectReason {
    // The engine refuses with "Shot rejected (<code>): …".
    let engine_code = message
        .strip_prefix("Shot rejected (")
        .and_then(|rest| rest.split(')').next());
    match engine_code {
        Some("paused") => return RejectReason::Paused,
        Some("preview") => return RejectReason::Preview,
        Some("phase_closed") => return RejectReason::PhaseClosed,
        Some("out_of_window") => return RejectReason::OutOfWindow,
        Some("no_session") => return RejectReason::NoSession,
        _ => {}
    }
    if message.contains("Move aim outside") || message.contains("tracking after start") {
        // The aiming episode did not start again after the last shot, or
        // tracking after start/resume is too short (Q-SHOT-6).
        RejectReason::NotAiming
    } else if status == "paused" {
        RejectReason::Paused
    } else {
        RejectReason::NoSession
    }
}

/// The status of each stage, by stage name (`G1` … `G7`).
pub(crate) fn gate_statuses(decision: &GateDecision) -> serde_json::Map<String, Value> {
    GateDecision::NAMES
        .iter()
        .zip(decision.statuses)
        .map(|(name, status)| ((*name).to_owned(), json!(status)))
        .collect()
}

/// The decision record kept in `/api/v1/audio` and sent as `trigger`.
fn decision_event(
    pending: &Pending,
    decision: &GateDecision,
    settings: &Settings,
    trigger: Option<DecisionTrigger>,
    pos_approx: Option<bool>,
) -> Value {
    let sound = &pending.sound;
    let candidate = &sound.candidate;
    let gates = gate_statuses(decision);
    let accepted = decision.accepted();
    let snippet = match settings.audio.save_snippets {
        SaveSnippets::Off => false,
        SaveSnippets::Accepted => accepted,
        SaveSnippets::AcceptedAndRejected => true,
    };
    json!({
        "id": sound.id,
        "accepted": accepted,
        "reason": if accepted { "Shot recorded".to_owned() } else { decision.detail.clone() },
        "reason_code": decision.reason,
        "level_dbfs": candidate.features.peak_db,
        "fire_kind": pending.label.kind,
        "fire_mode": pending.fire_mode,
        "onset_us": sound.onset_us,
        "t_shot_us": pending.t_shot_us,
        "noise_floor_dbfs": candidate.noise_floor_db,
        "threshold_dbfs": candidate.threshold_db,
        "snr_db": candidate.features.snr_db,
        "features": candidate.features,
        "gates": gates,
        "similarity": decision.similarity,
        "similarity_dry": pending.label.similarity_dry,
        "similarity_live": pending.label.similarity_live,
        "timing": trigger.map_or(json!("immediate"), |trigger| json!(trigger)),
        "pos_approx": pos_approx,
        "snippet": snippet,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Snapshot;
    use crate::{app_settings, audio, camera, diagnostics};
    use std::time::Duration;
    use tokio::sync::{broadcast, mpsc};

    const CAMERA: &str = "synthetic-audio-camera";

    /// Frames every 10 ms; `frame(ms)` gives (u, v, valid) relative to `at`.
    fn store(
        at: Instant,
        from_ms: i64,
        to_ms: i64,
        frame: impl Fn(i64) -> (f64, f64, bool),
    ) -> camera::CameraSettingsStore {
        let frames: Vec<_> = (from_ms / 10..=to_ms / 10)
            .map(|k| {
                let ms = k * 10;
                let (u, v, valid) = frame(ms);
                let arrival = if ms >= 0 {
                    at + Duration::from_millis(ms as u64)
                } else {
                    at - Duration::from_millis(ms.unsigned_abs())
                };
                (arrival, u, v, valid)
            })
            .collect();
        camera::CameraSettingsStore::with_test_frames(&frames)
    }

    fn steady(_ms: i64) -> (f64, f64, bool) {
        (48.0, 48.0, true)
    }

    /// The envelope windows that the decider sent: candidate id, values.
    type Envelopes = Arc<std::sync::Mutex<Vec<(u64, Vec<Option<u16>>)>>>;

    struct Harness {
        state: AppState,
        shots: Arc<std::sync::Mutex<Vec<Instant>>>,
        metas: Arc<std::sync::Mutex<Vec<AudioMeta>>>,
        envelopes: Envelopes,
        snapshot: Snapshot,
        verdicts: Arc<Vec<SoundVerdict>>,
    }

    fn harness(camera: camera::CameraSettingsStore, patch: Value) -> Harness {
        let (commands, mut receiver) = mpsc::channel(16);
        let shots = Arc::new(std::sync::Mutex::new(Vec::new()));
        let metas = Arc::new(std::sync::Mutex::new(Vec::new()));
        let envelopes: Envelopes = Arc::default();
        let (recorded, recorded_metas, recorded_envelopes) = (
            Arc::clone(&shots),
            Arc::clone(&metas),
            Arc::clone(&envelopes),
        );
        tokio::spawn(async move {
            while let Some(command) = receiver.recv().await {
                match command {
                    Command::AudioShot {
                        at,
                        meta,
                        verdict,
                        reply,
                        ..
                    } => {
                        recorded.lock().expect("shots").push(at);
                        recorded_metas.lock().expect("metas").extend(meta);
                        let _ = verdict.send(Ok(()));
                        let _ = reply.send(Ok(()));
                    }
                    Command::AudioRejected { meta, .. } => {
                        recorded_metas.lock().expect("metas").push(meta);
                    }
                    Command::SoundEnvelope {
                        candidate_id,
                        values,
                    } => recorded_envelopes
                        .lock()
                        .expect("envelopes")
                        .push((candidate_id, values)),
                    _ => {}
                }
            }
        });
        let app_settings = app_settings::AppSettingsStore::load_from(
            std::env::temp_dir().join(format!("oosst-decider-{}.json", uuid::Uuid::now_v7())),
        );
        app_settings.patch(&patch).expect("settings patch");
        let (events, _) = broadcast::channel(64);
        let stats = Arc::new(diagnostics::StationStats::new());
        let state = AppState {
            sensors: Arc::default(),
            hub: crate::hub::Hub::new(crate::hub::HubConfig::default(), Arc::clone(&stats)),
            pairing: crate::pairing::Pairing::system(),
            network: crate::network_api::NetworkState::local(),
            mode: crate::hub_mode::StationMode::Station,
            stations: None,
            history: None,
            commands,
            events,
            camera_settings: Arc::new(camera),
            app_settings: Arc::new(app_settings),
            audio: Arc::new(audio::AudioService::new()),
            stats,
        };
        let snapshot = Snapshot {
            session_id: Some("session".to_owned()),
            status: "running".to_owned(),
            input_mode: "camera".to_owned(),
            ..Snapshot::default()
        };
        Harness {
            state,
            shots,
            metas,
            envelopes,
            snapshot,
            verdicts: Arc::default(),
        }
    }

    impl Harness {
        async fn poll(&self, decider: &mut ShotDecider) {
            // The test writes the camera history directly; the input loop
            // would have forwarded it.
            let latest = self.state.camera_settings.latest_sample_at(CAMERA);
            let forwarded = Forwarded {
                classified_at: latest,
                newest_at: latest,
                ..Forwarded::default()
            };
            self.poll_with(decider, forwarded).await;
        }

        /// Ticks of the input loop until no shot waits for its answer.
        async fn poll_with(&self, decider: &mut ShotDecider, forwarded: Forwarded) {
            loop {
                let view = InputView {
                    verdicts: Arc::clone(&self.verdicts),
                    ..InputView::from(&self.snapshot)
                };
                let alive = decider
                    .poll(&self.state, &view, true, Some(CAMERA), forwarded)
                    .await;
                assert!(alive);
                if decider.awaiting.is_none() && decider.publications.is_empty() {
                    return;
                }
                tokio::task::yield_now().await;
            }
        }

        fn events(&self) -> Vec<Value> {
            let status = self.state.audio.status();
            let mut events = status["recent_events"]
                .as_array()
                .cloned()
                .unwrap_or_default();
            events.reverse();
            events
        }
    }

    #[tokio::test]
    async fn fr_shot_006_decision_waits_for_the_frame_after_t_shot_or_times_out() {
        // Frames stop 10 ms before the shot: the decision waits, then times
        // out at t_shot + interp_max (83 ms at 30 fps) + 50 ms and uses
        // the nearest sample (`pos_approx`). The sound is 2 s ahead of the
        // wall clock, so a slow computer cannot reach the timeout before
        // the first poll.
        let at = Instant::now() + Duration::from_secs(2);
        let h = harness(store(at, -500, -10, steady), json!({}));
        let mut decider = ShotDecider::default();
        h.state.audio.inject_candidate(-10.0, at);
        h.poll(&mut decider).await;
        assert!(h.events().is_empty(), "decided too early");
        tokio::time::sleep_until((at + Duration::from_millis(150)).into()).await;
        h.poll(&mut decider).await;
        let events = h.events();
        assert_eq!(events.len(), 1);
        assert_eq!(events[0]["accepted"], true, "{}", events[0]);
        assert_eq!(events[0]["timing"], "timeout");
        assert_eq!(events[0]["pos_approx"], true);
        // With the bracketing frame present it decides at once.
        let h = harness(store(at, -500, 300, steady), json!({}));
        let mut decider = ShotDecider::default();
        h.state.audio.inject_candidate(-10.0, at);
        h.poll(&mut decider).await;
        let events = h.events();
        assert_eq!(events[0]["timing"], "aim_sample");
        assert_eq!(events[0]["pos_approx"], false);
        assert_eq!(events[0]["gates"]["G4"], "pass");
        // G7 checks only a cartridge candidate (FR-SHOT-004).
        assert_eq!(events[0]["gates"]["G7"], "skipped");
        assert_eq!(events[0]["reason"], "Shot recorded");
        assert_eq!(events[0]["reason_code"], Value::Null);
    }

    /// AT-SHOT-11 (docs/09 §11): with an A/V offset of +14 ms at 100 fps,
    /// the shot is between the frames 10 ms and 20 ms after the sound. The
    /// decision waits for the second frame, and the position is the point of
    /// the trace at the shot time.
    #[tokio::test]
    async fn fr_shot_006_at_shot_11_decision_waits_for_the_frame_after_t_shot() {
        // A sway of 4 mm at 1 Hz: its largest speed is at the shot. The test
        // camera has 1 px for each mm and the centre at 47.5 px.
        let sway = |ms: f64| 4.0 * libm::sin(std::f64::consts::TAU * (ms - 14.0) / 1000.0) + 5.0;
        let trace = |ms: i64| (47.5 + sway(ms as f64), 47.5, true);
        // The sound is 2 s ahead of the wall clock, so a slow computer
        // cannot reach the decision timeout.
        let at = Instant::now() + Duration::from_secs(2);
        let h = harness(store(at, -500, 300, trace), json!({"av_offset_us": 14_000}));
        let mut decider = ShotDecider::default();
        h.state.audio.inject_candidate(-10.0, at);
        for (ms, decided) in [(0, 0), (10, 0), (20, 1)] {
            let newest = Some(at + Duration::from_millis(ms));
            let forwarded = Forwarded {
                classified_at: newest,
                newest_at: newest,
                ..Forwarded::default()
            };
            h.poll_with(&mut decider, forwarded).await;
            assert_eq!(h.events().len(), decided, "newest frame at {ms} ms");
        }
        let event = &h.events()[0];
        assert_eq!(event["accepted"], true, "{event}");
        assert_eq!(event["timing"], "aim_sample");
        assert_eq!(event["pos_approx"], false);
        let aim = h.metas.lock().expect("metas")[0].aim.expect("aim");
        let error = libm::hypot(aim.aim.x_mm.abs() - sway(14.0), aim.aim.y_mm);
        assert!(error <= 0.05, "position error {error} mm");
        // The frame after the shot is not good enough for this limit.
        assert!((sway(20.0) - sway(14.0)).abs() > 0.1);
    }

    /// The pipeline is slow: 250 ms after the shot, the camera gave frames
    /// after the shot, but their samples are not there. The shot gets its
    /// position from the frame after it and not from the last one before it.
    #[tokio::test]
    async fn fr_shot_006_a_late_sample_gives_the_shot_position() {
        let at = Instant::now() - Duration::from_millis(250);
        let h = harness(store(at, -500, 300, steady), json!({}));
        let mut decider = ShotDecider::default();
        h.state.audio.inject_candidate(-10.0, at);
        let forwarded = |ms: i64| {
            let newest = at
                .checked_sub(Duration::from_millis(100))
                .map(|start| start + Duration::from_millis(u64::try_from(100 + ms).expect("time")));
            Forwarded {
                classified_at: newest,
                newest_at: newest,
                read_at: Some(at + Duration::from_millis(240)),
            }
        };
        h.poll_with(&mut decider, forwarded(-20)).await;
        assert!(h.events().is_empty(), "decided without the late sample");
        h.poll_with(&mut decider, forwarded(20)).await;
        let events = h.events();
        assert_eq!(events[0]["accepted"], true, "{}", events[0]);
        assert_eq!(events[0]["timing"], "aim_sample");
        assert_eq!(events[0]["pos_approx"], false);
    }

    /// docs/09 §5.2: the decider decides only on camera samples that the
    /// input loop has forwarded to the session actor. A sample after
    /// `t_shot` that is in the camera history but not forwarded does not
    /// decide, so the actor has every sample of the decision first.
    #[tokio::test]
    async fn fr_shot_006_decision_uses_only_forwarded_samples() {
        // The candidate is 2 s ahead of the wall clock, so a slow test
        // machine cannot reach the decision timeout.
        let at = Instant::now() + Duration::from_secs(2);
        let h = harness(store(at, -500, 300, steady), json!({}));
        let mut decider = ShotDecider::default();
        h.state.audio.inject_candidate(-10.0, at);
        let before = Forwarded {
            classified_at: Some(at - Duration::from_millis(10)),
            newest_at: Some(at - Duration::from_millis(10)),
            ..Forwarded::default()
        };
        h.poll_with(&mut decider, before).await;
        assert!(h.events().is_empty(), "decided on a sample not forwarded");
        let after = Forwarded {
            classified_at: Some(at + Duration::from_millis(10)),
            newest_at: Some(at + Duration::from_millis(10)),
            ..Forwarded::default()
        };
        h.poll_with(&mut decider, after).await;
        let events = h.events();
        assert_eq!(events.len(), 1);
        assert_eq!(events[0]["timing"], "aim_sample");
    }

    /// NFR-LAT-001 (`history-write-outbox` design D5): the decider does not
    /// wait for the answer of an accepted shot, so the input loop goes on.
    /// The next decision comes after the verdict. It does not wait for the
    /// commit (NFR-REL-023), but the `trigger` records do (NFR-REL-001).
    #[tokio::test]
    async fn nfr_lat_001_decider_does_not_wait_for_the_shot_answer() {
        let at = Instant::now();
        let mut h = harness(store(at, -500, 500, steady), json!({}));
        let (commands, mut receiver) = mpsc::channel(16);
        h.state.commands = commands;
        // Two sounds 120 ms apart: the second one is refractory only after
        // the first shot is accepted.
        for ms in [0, 120] {
            let onset = at + Duration::from_millis(ms);
            h.state.audio.inject_candidate(-10.0, onset);
        }
        let view = InputView::from(&h.snapshot);
        let latest = Some(at + Duration::from_millis(500));
        let forwarded = Forwarded {
            classified_at: latest,
            newest_at: latest,
            ..Forwarded::default()
        };
        let mut decider = ShotDecider::default();
        let actor = async {
            let mut shot = None;
            while let Ok(Some(command)) =
                tokio::time::timeout(Duration::from_millis(100), receiver.recv()).await
            {
                match command {
                    Command::WizardSound { reply, .. } => {
                        let _ = reply.send(SoundUse::Shot);
                    }
                    Command::AudioShot { verdict, reply, .. } => {
                        let shot = shot.replace((verdict, reply));
                        assert!(shot.is_none(), "one shot at a time");
                    }
                    _ => {}
                }
            }
            shot.expect("shot")
        };
        let polls = async {
            for _ in 0..3 {
                let poll = decider.poll(&h.state, &view, true, Some(CAMERA), forwarded);
                let alive = tokio::time::timeout(Duration::from_secs(1), poll).await;
                assert_eq!(alive, Ok(true), "the decider waits for the answer");
            }
        };
        let ((verdict, reply), ()) = tokio::join!(actor, polls);
        assert_eq!(decider.pending.len(), 1, "no decision before the verdict");
        verdict.send(Ok(())).expect("decider");
        let alive = decider.poll(&h.state, &view, true, Some(CAMERA), forwarded);
        assert!(alive.await);
        assert!(decider.pending.is_empty(), "the decision waits for a disk");
        assert!(h.events().is_empty(), "no record before the commit");
        reply.send(Ok(())).expect("decider");
        h.poll_with(&mut decider, forwarded).await;
        let events = h.events();
        assert_eq!(events.len(), 2);
        assert_eq!(events[0]["accepted"], true, "{}", events[0]);
        assert_eq!(events[1]["reason_code"], "refractory", "{}", events[1]);
    }

    /// FR-SHOT-017 in the station: 400 ms without camera frames shortly
    /// before the click. The same time with frames without the target
    /// rejects the click.
    #[tokio::test]
    async fn fr_shot_017_a_shot_after_missing_frames_counts() {
        let at = Instant::now();
        // Longer than the gap break of the test frames (3.5 frame periods).
        let hole = |ms: i64| (-600..-200).contains(&ms);
        let arrival = |ms: i64| {
            let offset = Duration::from_millis(ms.unsigned_abs());
            if ms < 0 {
                at - offset
            } else {
                at + offset
            }
        };
        let missing: Vec<_> = (-120..=30)
            .map(|k| k * 10)
            .filter(|ms| !hole(*ms))
            .map(|ms| (arrival(ms), 48.0, 48.0, true))
            .collect();
        let missing = camera::CameraSettingsStore::with_test_frames(&missing);
        let no_target = store(at, -1200, 300, |ms| (48.0, 48.0, !hole(ms)));
        for (camera, accepted) in [(missing, true), (no_target, false)] {
            let h = harness(camera, json!({}));
            let mut decider = ShotDecider::default();
            h.state.audio.inject_candidate(-10.0, at);
            h.poll(&mut decider).await;
            let events = h.events();
            assert_eq!(events[0]["accepted"], accepted, "{}", events[0]);
        }
    }

    /// The camera gives no frame at the shot, for example when the computer
    /// is busy. The shot counts, with the position of the last frame before
    /// it and the mark for an approximate position.
    #[tokio::test]
    async fn fr_shot_017_a_shot_while_the_camera_gives_no_frames_counts() {
        let at = Instant::now();
        // The frames stop at `last` ms and come again 120 ms after the shot.
        let frames = |last: i64, target_in_gap: Option<bool>| {
            let frames: Vec<_> = (-120..=30)
                .map(|k| k * 10)
                .filter(|&ms| target_in_gap.is_some() || ms <= last || ms >= 120)
                .map(|ms: i64| {
                    let offset = Duration::from_millis(ms.unsigned_abs());
                    let arrival = if ms < 0 { at - offset } else { at + offset };
                    let valid = ms <= last || ms >= 120 || target_in_gap == Some(true);
                    // After the shot, the recoil moved the gun.
                    let u = if ms > 0 { 90.0 } else { 48.0 };
                    (arrival, u, 48.0, valid)
                })
                .collect();
            camera::CameraSettingsStore::with_test_frames(&frames)
        };
        for (camera, accepted, text) in [
            (frames(-200, None), true, "a gap of 320 ms"),
            (frames(-300, None), false, "the last frame is too old"),
            (
                frames(-200, Some(false)),
                false,
                "frames without the target",
            ),
        ] {
            let h = harness(camera, json!({}));
            let mut decider = ShotDecider::default();
            h.state.audio.inject_candidate(-10.0, at);
            h.poll(&mut decider).await;
            let events = h.events();
            assert_eq!(events[0]["accepted"], accepted, "{text}: {}", events[0]);
            if accepted {
                assert_eq!(events[0]["pos_approx"], true, "{}", events[0]);
                // The frame before the shot, not the frame in the recoil.
                let metas = h.metas.lock().expect("metas");
                let aim = metas[0].aim.expect("position").aim;
                assert!(aim.x_mm.abs() < 1.0, "x {} mm", aim.x_mm);
            }
        }
    }

    /// AT-SHOT-03 in the station: a click while the target is not tracked.
    #[tokio::test]
    async fn fr_shot_004_at_shot_03_not_aiming_from_camera_history() {
        let at = Instant::now();
        // Only 100 ms of tracking before the click (300 ms needed).
        let h = harness(store(at, -100, 300, steady), json!({}));
        let mut decider = ShotDecider::default();
        h.state.audio.inject_candidate(-10.0, at);
        h.poll(&mut decider).await;
        let events = h.events();
        assert_eq!(events[0]["accepted"], false);
        assert_eq!(events[0]["reason_code"], "not_aiming");
        assert!(events[0]["reason"]
            .as_str()
            .expect("detail")
            .contains("continuous tracking"));
        assert!(h.shots.lock().expect("shots").is_empty());
        // No camera context at all: the decision times out as device_lost.
        let h = harness(store(at, -500, 300, steady), json!({}));
        let mut decider = ShotDecider::default();
        h.state.audio.inject_candidate(-10.0, at);
        for _ in 0..2 {
            assert!(
                decider
                    .poll(
                        &h.state,
                        &InputView::from(&h.snapshot),
                        true,
                        Some("other-camera"),
                        Forwarded::default()
                    )
                    .await
            );
            if h.events().is_empty() {
                tokio::time::sleep(Duration::from_millis(150)).await;
            }
        }
        let events = h.events();
        assert_eq!(events[0]["reason_code"], "device_lost");
        assert_eq!(events[0]["timing"], "timeout");
    }

    /// AT-SHOT-09 and AT-SHOT-10 in the station (G7, cartridge mode).
    #[tokio::test]
    async fn fr_shot_004_g7_recoil_from_camera_history() {
        let at = Instant::now();
        // Neighbour bang: the aim stays steady.
        let h = harness(store(at, -500, 200, steady), json!({}));
        let mut decider = ShotDecider::default();
        h.state.audio.set_live_fire_mode(FireMode::Cartridge);
        h.state.audio.inject_candidate(-10.0, at);
        h.poll(&mut decider).await;
        let events = h.events();
        assert_eq!(events[0]["reason_code"], "no_recoil", "{}", events[0]);
        assert_eq!(events[0]["gates"]["G7"], "fail");
        // Own shot: the target leaves the frame 8 ms after the shot.
        let h = harness(
            store(at, -500, 200, |ms| {
                if ms >= 10 {
                    (f64::NAN, f64::NAN, false)
                } else {
                    (48.0, 48.0, true)
                }
            }),
            json!({}),
        );
        let mut decider = ShotDecider::default();
        h.state.audio.set_live_fire_mode(FireMode::Cartridge);
        h.state.audio.inject_candidate(-10.0, at);
        h.poll(&mut decider).await;
        let events = h.events();
        assert_eq!(events[0]["accepted"], true, "{}", events[0]);
        assert_eq!(events[0]["gates"]["G7"], "pass");
        // A raw jump faster than 300 mm/s also confirms (condition a).
        let h = harness(
            store(at, -500, 200, |ms| {
                if ms == 20 {
                    (78.0, 48.0, false)
                } else {
                    (48.0, 48.0, true)
                }
            }),
            json!({}),
        );
        let mut decider = ShotDecider::default();
        h.state.audio.set_live_fire_mode(FireMode::Cartridge);
        h.state.audio.inject_candidate(-10.0, at);
        h.poll(&mut decider).await;
        assert_eq!(h.events()[0]["accepted"], true);
        // A dry candidate and a live air candidate with a steady aim: G7
        // skips them. With `shot.gates.recoil` off G7 is `off`.
        for (patch, live, mode) in [
            (
                json!({"shot": {"untaught_fire_kind": "dry"}}),
                FireMode::Cartridge,
                "dry",
            ),
            (json!({}), FireMode::Air, "air"),
            (
                json!({"shot": {"gates": {"recoil": false}}}),
                FireMode::Cartridge,
                "cartridge",
            ),
        ] {
            let h = harness(store(at, -500, 200, steady), patch);
            let mut decider = ShotDecider::default();
            h.state.audio.set_live_fire_mode(live);
            h.state.audio.inject_candidate(-10.0, at);
            h.poll(&mut decider).await;
            let events = h.events();
            assert_eq!(events[0]["accepted"], true, "{}", events[0]);
            assert_eq!(events[0]["fire_mode"], mode);
            let expected = if mode == "cartridge" {
                "off"
            } else {
                "skipped"
            };
            assert_eq!(events[0]["gates"]["G7"], expected);
        }
    }

    /// G7 waits for the confirmation window before deciding.
    #[tokio::test]
    async fn fr_shot_006_g7_waits_for_the_confirmation_window() {
        // The sound is 2 s ahead of the wall clock, so a slow computer
        // cannot reach the decision timeout.
        let at = Instant::now() + Duration::from_secs(2);
        let h = harness(store(at, -500, 30, steady), json!({}));
        let mut decider = ShotDecider::default();
        h.state.audio.set_live_fire_mode(FireMode::Cartridge);
        h.state.audio.inject_candidate(-10.0, at);
        h.poll(&mut decider).await;
        assert!(h.events().is_empty());
    }

    /// FR-SHOT-004 "Another microphone in a session": the levels of the
    /// former microphone do not reject the shots of a quieter one. After a
    /// reconnect of the same microphone, G5 compares as before.
    #[tokio::test]
    async fn fr_shot_004_another_microphone_starts_the_relative_level_again() {
        let at = Instant::now();
        let h = harness(store(at, -500, 4_300, steady), json!({}));
        let mut decider = ShotDecider::default();
        h.state.audio.change_test_input("mic:First");
        for ms in [0, 600, 1_200] {
            h.state
                .audio
                .inject_candidate(-3.0, at + Duration::from_millis(ms));
        }
        h.poll(&mut decider).await;
        h.state.audio.change_test_input("mic:First");
        h.state
            .audio
            .inject_candidate(-16.0, at + Duration::from_millis(1_800));
        h.poll(&mut decider).await;
        h.state.audio.change_test_input("mic:Second");
        for (peak_db, ms) in [
            // 100 ms after the last accepted shot.
            (-16.0, 1_300),
            (-16.0, 2_400),
            (-17.0, 3_000),
            (-15.0, 3_600),
            (-29.0, 4_200),
        ] {
            h.state
                .audio
                .inject_candidate(peak_db, at + Duration::from_millis(ms));
        }
        h.poll(&mut decider).await;
        let reasons: Vec<_> = h
            .events()
            .iter()
            .map(|event| event["reason_code"].clone())
            .collect();
        assert_eq!(
            json!(reasons),
            json!([
                null,
                null,
                null,
                "relative_level",
                "refractory",
                null,
                null,
                null,
                "relative_level"
            ])
        );
        assert_eq!(h.events()[5]["gates"]["G5"], "skipped");
    }

    /// FR-SHOT-007: the shot sent to the actor is at onset + A/V offset +
    /// fire-kind delay. G3 and G5 use the session's accepted shots.
    #[tokio::test]
    async fn fr_shot_007_shot_time_adds_offset_and_delay_and_g3_g5_apply() {
        let at = Instant::now();
        let h = harness(
            store(at, -500, 2_500, steady),
            json!({
                "av_offset_us": 14_000,
                "shot": {"delay_us": {"dry": 1_000}, "untaught_fire_kind": "dry"}
            }),
        );
        let mut decider = ShotDecider::default();
        let onset = at - Duration::from_millis(15);
        h.state.audio.inject_candidate(-10.0, onset);
        h.poll(&mut decider).await;
        let shots = h.shots.lock().expect("shots").clone();
        assert_eq!(shots.len(), 1);
        let error = shots[0].duration_since(onset).as_micros() as i64 - 15_000;
        assert!(error.abs() <= 1, "t_shot error {error} µs");
        // A second click 120 ms later: refractory (AT-SHOT-05).
        h.state
            .audio
            .inject_candidate(-10.0, onset + Duration::from_millis(120));
        h.poll(&mut decider).await;
        assert_eq!(h.events()[1]["reason_code"], "refractory");
        // Two more shots, then a neighbour 15 dB quieter (AT-SHOT-04).
        for ms in [600, 1_100] {
            h.state
                .audio
                .inject_candidate(-10.0, onset + Duration::from_millis(ms));
        }
        h.state
            .audio
            .inject_candidate(-25.0, onset + Duration::from_millis(1_700));
        h.poll(&mut decider).await;
        let events = h.events();
        assert_eq!(events.len(), 5);
        assert_eq!(events[4]["reason_code"], "relative_level", "{}", events[4]);
        // A new session clears the history: G5 is skipped again.
        let mut next = Harness {
            snapshot: Snapshot {
                session_id: Some("next".to_owned()),
                ..h.snapshot.clone()
            },
            ..h
        };
        next.state
            .audio
            .inject_candidate(-25.0, onset + Duration::from_millis(2_000));
        next.poll(&mut decider).await;
        let events = next.events();
        assert_eq!(events[5]["accepted"], true, "{}", events[5]);
        assert_eq!(events[5]["gates"]["G5"], "skipped");
        next.snapshot.status = "paused".to_owned();
        next.state
            .audio
            .inject_candidate(-10.0, onset + Duration::from_millis(2_100));
        next.poll(&mut decider).await;
        assert_eq!(next.events()[6]["reason_code"], "paused");
    }

    /// Two loud sounds of a neighbour are accepted before the first own
    /// shot. The own shots are 13 dB quieter. After the user deletes the two
    /// shots and counts the rejected sound, G5 accepts the own shots.
    #[tokio::test]
    async fn fr_shot_004_deleted_and_counted_sounds_change_the_level_of_g5() {
        let at = Instant::now();
        let mut h = harness(store(at, -500, 4_500, steady), json!({}));
        let mut decider = ShotDecider::default();
        let shot = |h: &Harness, peak_db, ms| {
            let onset = at + Duration::from_millis(ms);
            h.state.audio.inject_candidate(peak_db, onset);
        };
        for (peak_db, ms) in [(-2.0, 0), (-2.0, 600), (-15.0, 1_200), (-15.0, 1_800)] {
            shot(&h, peak_db, ms);
        }
        h.poll(&mut decider).await;
        let events = h.events();
        assert_eq!(events[2]["accepted"], true, "{}", events[2]);
        assert_eq!(events[3]["reason_code"], "relative_level", "{}", events[3]);
        let verdict = |event: usize, peak_db, own_shot| SoundVerdict {
            onset_us: events[event]["onset_us"].as_i64().expect("onset"),
            kind: oosst_core::audio::FireKind::Live,
            peak_db,
            own_shot,
        };
        h.verdicts = Arc::new(vec![
            verdict(0, -2.0, false),
            verdict(1, -2.0, false),
            verdict(3, -15.0, true),
        ]);
        for ms in [2_400, 3_000] {
            shot(&h, -15.0, ms);
        }
        shot(&h, -29.0, 3_600);
        h.poll(&mut decider).await;
        let events = h.events();
        assert_eq!(events[4]["accepted"], true, "{}", events[4]);
        assert_eq!(events[5]["accepted"], true, "{}", events[5]);
        // The counted sound and the own shots are the new reference.
        assert_eq!(events[6]["reason_code"], "relative_level", "{}", events[6]);
    }

    /// docs/09 §6: the A/V offset of the current calibration version of
    /// the session target applies (FR-CAL-006). The app setting applies
    /// only when the target has no version.
    #[tokio::test]
    async fn fr_cal_006_shot_time_uses_the_av_offset_of_the_current_version() {
        let at = Instant::now();
        let mut h = harness(
            store(at, -500, 2_500, steady),
            json!({"av_offset_us": 14_000, "shot": {"delay_us": {"dry": 0}}}),
        );
        h.snapshot.target_id = "issf_10m_air_pistol".to_owned();
        let mut decider = ShotDecider::default();
        let t_shot = |shots: &[Instant], onset: Instant| {
            shots
                .last()
                .expect("shot")
                .duration_since(onset)
                .as_micros() as i64
        };
        let onset = at - Duration::from_millis(30);
        h.state.audio.inject_candidate(-10.0, onset);
        h.poll(&mut decider).await;
        let shots = h.shots.lock().expect("shots").clone();
        assert!((t_shot(&shots, onset) - 14_000).abs() <= 1, "app offset");
        // An accepted tap test stores a version with a 9 ms offset.
        let params = oosst_core::geometry::CalibrationParams {
            av_offset_us: 9_000,
            ..Default::default()
        };
        h.state.camera_settings.set_calibration_version(
            "issf_10m_air_pistol",
            camera::CalibrationVersion {
                id: "tap-test".to_owned(),
                params,
            },
        );
        let onset = at + Duration::from_millis(700);
        h.state.audio.inject_candidate(-10.0, onset);
        h.poll(&mut decider).await;
        let shots = h.shots.lock().expect("shots").clone();
        assert_eq!(shots.len(), 2, "{:?}", h.events());
        assert!((t_shot(&shots, onset) - 9_000).abs() <= 1, "version offset");
        assert_eq!(
            h.events()[1]["t_shot_us"].as_i64(),
            Some(h.events()[1]["onset_us"].as_i64().expect("onset") + 9_000)
        );
        // Each decision keeps the offset that it used (docs/09 §7 step 5).
        let metas = h.metas.lock().expect("metas");
        let offsets: Vec<_> = metas.iter().map(|meta| meta.av_offset_us).collect();
        assert_eq!(offsets, [14_000, 9_000]);
    }

    /// FR-SHOT-010: the decision keeps its gate input, and the decider
    /// sends the 500 Hz envelope of 250 ms before to 250 ms after the
    /// onset when the window is complete.
    #[tokio::test]
    async fn fr_shot_010_decider_sends_the_envelope_window_and_the_gate_input() {
        let at = Instant::now();
        let h = harness(
            store(at, -500, 300, steady),
            json!({"shot": {"untaught_fire_kind": "dry"}}),
        );
        let mut decider = ShotDecider::default();
        let id = h.state.audio.inject_candidate(-10.0, at);
        let onset_us = h.state.audio.us_since_epoch(at);
        // Records every 2 ms with level 1000 at the onset; one is lost.
        let records = |from: i64, to: i64| -> Vec<audio::EnvelopeRecord> {
            (from..to)
                .filter(|k| *k != 5)
                .map(|k| audio::EnvelopeRecord {
                    at_us: onset_us + k * 2_000,
                    record: oosst_core::stream::AudioEnvRecord {
                        level: (1_000 + k) as u16,
                    },
                })
                .collect()
        };
        decider.observe_envelope(&records(-500, 50));
        h.poll(&mut decider).await;
        assert_eq!(h.events()[0]["accepted"], true, "{}", h.events()[0]);
        let metas = h.metas.lock().expect("metas").clone();
        let input = metas[0].gate_input.expect("gate input");
        assert_eq!(input.onset_us, onset_us);
        assert_eq!(input.session, SessionGate::Accepting);
        assert_eq!(input.aiming, AimingContext::Aiming);
        assert_eq!(input.fire_mode, FireMode::Dry);
        // The window after the onset is not complete yet.
        assert!(h.envelopes.lock().expect("envelopes").is_empty());
        decider.observe_envelope(&records(50, 200));
        h.poll(&mut decider).await;
        tokio::time::sleep(Duration::from_millis(20)).await;
        let envelopes = h.envelopes.lock().expect("envelopes").clone();
        assert_eq!(envelopes.len(), 1);
        let (candidate_id, values) = &envelopes[0];
        assert_eq!(*candidate_id, id);
        assert_eq!(values.len(), 250);
        assert_eq!(values[0], Some(875));
        assert_eq!(values[125], Some(1_000));
        assert_eq!(values[130], None, "the lost record is a gap");
        assert_eq!(values[249], Some(1_124));
    }

    /// FR-SHOT-010 "Envelope after a slow disk": the input loop stopped for
    /// 4 s after the sound, so all envelope records come in one call.
    /// Before, the decider kept only the newest 2 s and stored a window
    /// without values.
    #[tokio::test]
    async fn fr_shot_010_a_pause_of_the_input_loop_keeps_the_envelope_window() {
        let at = Instant::now();
        let h = harness(
            store(at, -500, 300, steady),
            json!({"shot": {"untaught_fire_kind": "dry"}}),
        );
        let mut decider = ShotDecider::default();
        h.state.audio.inject_candidate(-10.0, at);
        let onset_us = h.state.audio.us_since_epoch(at);
        let records: Vec<_> = (-500_i64..2_000)
            .map(|k| audio::EnvelopeRecord {
                at_us: onset_us + k * 2_000,
                record: oosst_core::stream::AudioEnvRecord { level: 1_000 },
            })
            .collect();
        let (before, after) = records.split_at(450);
        decider.observe_envelope(before);
        decider.observe_envelope(after);
        h.poll(&mut decider).await;
        tokio::time::sleep(Duration::from_millis(20)).await;
        let envelopes = h.envelopes.lock().expect("envelopes").clone();
        assert_eq!(envelopes.len(), 1);
        let lost = envelopes[0].1.iter().filter(|v| v.is_none()).count();
        assert_eq!(lost, 0, "values without a level");
    }

    #[tokio::test]
    async fn fr_shot_004_without_a_camera_session_candidates_are_no_session() {
        let at = Instant::now();
        let mut h = harness(store(at, -500, 300, steady), json!({}));
        h.snapshot.input_mode = "simulator".to_owned();
        let mut decider = ShotDecider::default();
        h.state.audio.inject_candidate(-10.0, at);
        assert!(
            decider
                .poll(
                    &h.state,
                    &InputView::from(&h.snapshot),
                    false,
                    None,
                    Forwarded::default()
                )
                .await
        );
        let events = h.events();
        assert_eq!(events[0]["reason_code"], "no_session");
        assert_eq!(events[0]["timing"], "immediate");
    }

    /// FR-SHOT-015: the label of the candidate, not the session or the
    /// microphone, selects the delay of its fire kind and whether G7
    /// checks it. A live shot has the fire mode of the equipment profile.
    #[tokio::test]
    async fn fr_shot_015_label_selects_the_delay_and_g7() {
        // Steady aim: G7 rejects a live cartridge candidate (`no_recoil`).
        let at = Instant::now();
        let h = harness(
            store(at, -500, 1_000, steady),
            json!({"shot": {"delay_us": {"dry": 2_000, "live": 0}, "untaught_fire_kind": "dry"}}),
        );
        h.state.audio.set_live_fire_mode(FireMode::Cartridge);
        let mut decider = ShotDecider::default();
        h.state.audio.inject_candidate(-10.0, at);
        h.poll(&mut decider).await;
        let events = h.events();
        assert_eq!(events[0]["accepted"], true, "{}", events[0]);
        assert_eq!(events[0]["fire_kind"], "dry");
        assert_eq!(events[0]["fire_mode"], "dry");
        assert_eq!(events[0]["gates"]["G7"], "skipped");
        let shots = h.shots.lock().expect("shots").clone();
        let error = shots[0].duration_since(at).as_micros() as i64 - 2_000;
        assert!(error.abs() <= 1, "t_shot error {error} µs");
        let metas = h.metas.lock().expect("metas").clone();
        assert_eq!(metas[0].fire_mode, Some(FireMode::Dry));
        // A live label gets the fire mode of the profile, and G7 checks it.
        h.state
            .app_settings
            .patch(&json!({"shot": {"untaught_fire_kind": "live"}}))
            .expect("settings patch");
        h.state
            .audio
            .inject_candidate(-10.0, at + Duration::from_millis(600));
        h.poll(&mut decider).await;
        let events = h.events();
        assert_eq!(events[1]["fire_kind"], "live");
        assert_eq!(events[1]["fire_mode"], "cartridge");
        assert_eq!(events[1]["reason_code"], "no_recoil", "{}", events[1]);
    }

    /// FR-SHOT-007 "Behaviour matches the referenced specification": the
    /// shot time adds the delay of the fire kind of the label.
    #[tokio::test]
    async fn fr_shot_007_shot_time_uses_the_delay_of_the_fire_kind() {
        let at = Instant::now();
        let h = harness(
            store(at, -500, 1_500, steady),
            json!({
                "av_offset_us": 14_000,
                "shot": {"delay_us": {"dry": 1_000, "live": 3_000}, "untaught_fire_kind": "dry"}
            }),
        );
        let mut decider = ShotDecider::default();
        let dry = at - Duration::from_millis(15);
        h.state.audio.inject_candidate(-10.0, dry);
        h.poll(&mut decider).await;
        h.state
            .app_settings
            .patch(&json!({"shot": {"untaught_fire_kind": "live"}}))
            .expect("settings patch");
        let live = at + Duration::from_millis(600);
        h.state.audio.inject_candidate(-10.0, live);
        h.poll(&mut decider).await;
        let shots = h.shots.lock().expect("shots").clone();
        assert_eq!(shots.len(), 2, "{:?}", h.events());
        let error = shots[0].duration_since(dry).as_micros() as i64 - 15_000;
        assert!(error.abs() <= 1, "dry t_shot error {error} µs");
        let error = shots[1].duration_since(live).as_micros() as i64 - 17_000;
        assert!(error.abs() <= 1, "live t_shot error {error} µs");
        assert_eq!(h.events()[0]["fire_kind"], "dry");
        assert_eq!(h.events()[1]["fire_kind"], "live");
    }

    /// FR-SHOT-005 "Training from accepted shots": outside a session a
    /// teach run keeps each candidate that passes G2 and G3, and the
    /// candidates make no shot.
    #[tokio::test]
    async fn fr_shot_005_teach_run_keeps_the_candidates_that_pass_g2_and_g3() {
        let at = Instant::now();
        let mut h = harness(store(at, -500, 300, steady), json!({}));
        h.snapshot.input_mode = "simulator".to_owned();
        h.state.audio.start_test_capture();
        h.state
            .audio
            .start_teach(oosst_core::audio::FireKind::Live)
            .expect("teach run");
        let mut decider = ShotDecider::default();
        // A shot, a quiet sound (G2), a shot 1 s later, and an echo 100 ms
        // after it (refractory time).
        for (ms, peak_db) in [(0, -10.0), (300, -60.0), (1_000, -10.0), (1_100, -10.0)] {
            h.state
                .audio
                .inject_candidate(peak_db, at + Duration::from_millis(ms));
        }
        assert!(
            decider
                .poll(
                    &h.state,
                    &InputView::from(&h.snapshot),
                    false,
                    None,
                    Forwarded::default()
                )
                .await
        );
        let events = h.events();
        assert_eq!(events.len(), 4);
        assert!(events
            .iter()
            .all(|event| event["reason_code"] == "no_session"));
        assert_eq!(h.state.audio.status()["teach"]["samples"], 2);
        assert!(h.shots.lock().expect("shots").is_empty());
    }

    #[tokio::test]
    async fn fr_par_008_g1_uses_preview_and_closed_phase_from_the_session_engine() {
        for (preview, accepts, reason) in [
            (true, None, "preview"),
            (false, Some(false), "phase_closed"),
        ] {
            let at = Instant::now();
            let mut h = harness(store(at, -500, 300, steady), json!({}));
            let mut decider = ShotDecider::default();
            h.snapshot.preview = preview;
            h.snapshot.phase_accepts_shots = accepts;
            h.state.audio.inject_candidate(-10.0, at);
            h.poll(&mut decider).await;
            assert_eq!(h.events()[0]["reason_code"], reason);
            assert!(h.shots.lock().expect("shots").is_empty());
        }
    }

    /// Q-SES-3: G1 uses the preview at the shot time. The user can switch
    /// the preview on while the decision of a shot is open.
    #[tokio::test]
    async fn fr_par_008_g1_uses_the_preview_at_the_shot_time() {
        for (preview_after_shot, reason) in [(true, None), (false, Some("preview"))] {
            let at = Instant::now() + Duration::from_secs(1);
            let mut h = harness(store(at, -500, 300, steady), json!({}));
            h.snapshot.preview = true;
            let from = if preview_after_shot {
                at + Duration::from_millis(50)
            } else {
                at - Duration::from_millis(50)
            };
            let view = InputView {
                preview_from: Some(from),
                ..InputView::from(&h.snapshot)
            };
            let mut decider = ShotDecider::default();
            h.state.audio.inject_candidate(-10.0, at);
            let newest = Some(at + Duration::from_millis(300));
            let forwarded = Forwarded {
                classified_at: newest,
                newest_at: newest,
                ..Forwarded::default()
            };
            while h.events().is_empty() {
                assert!(
                    decider
                        .poll(&h.state, &view, true, Some(CAMERA), forwarded)
                        .await
                );
                tokio::task::yield_now().await;
            }
            assert_eq!(h.events()[0]["reason_code"], json!(reason));
        }
    }

    /// Q-SES-3: G1 uses the phase at the shot time. A sound before the end
    /// of a phase or of the session is a shot, a sound after it is not.
    #[tokio::test]
    async fn fr_mod_001_g1_uses_the_phase_at_the_shot_time() {
        use crate::session_actor::view::ClosedPhase;
        for (status, before_end, reason) in [
            ("running", true, None),
            ("ended", true, None),
            ("running", false, Some("phase_closed")),
            ("ended", false, Some("no_session")),
        ] {
            let at = Instant::now() + Duration::from_secs(1);
            let mut h = harness(store(at, -500, 300, steady), json!({}));
            h.snapshot.status = status.to_owned();
            h.snapshot.phase_accepts_shots = Some(false);
            // The target of the closed phase gives the aim, not the next one.
            let target_id = h.snapshot.target_id.clone();
            if before_end {
                h.snapshot.target_id = "next".to_owned();
            }
            let until = if before_end {
                at + Duration::from_millis(50)
            } else {
                at - Duration::from_millis(50)
            };
            let view = InputView {
                closed: Some(ClosedPhase {
                    from: at - Duration::from_secs(1),
                    until,
                    target_id,
                }),
                ..InputView::from(&h.snapshot)
            };
            let mut decider = ShotDecider::default();
            h.state.audio.inject_candidate(-10.0, at);
            let newest = Some(at + Duration::from_millis(300));
            let forwarded = Forwarded {
                classified_at: newest,
                newest_at: newest,
                ..Forwarded::default()
            };
            while h.events().is_empty() {
                assert!(
                    decider
                        .poll(&h.state, &view, true, Some(CAMERA), forwarded)
                        .await
                );
                tokio::task::yield_now().await;
            }
            let event = &h.events()[0];
            assert_eq!(event["reason_code"], json!(reason), "{status} {event}");
            assert_eq!(
                h.shots.lock().expect("shots").len(),
                usize::from(reason.is_none())
            );
        }
    }

    #[test]
    fn fr_ses_003_engine_refusals_keep_their_reason_code() {
        let status = InputView::default().status;
        assert_eq!(
            actor_reason("Shot rejected (preview): Preview mode", &status),
            RejectReason::Preview
        );
        assert_eq!(
            actor_reason("Shot rejected (out_of_window): No shooting window", &status),
            RejectReason::OutOfWindow
        );
    }
}
