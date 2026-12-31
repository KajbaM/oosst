//! Sound event record tests: the `sound` message with the envelope and the
//! decision features (FR-SHOT-010), the stored envelope, and reject as
//! delete with `manual_reject` (FR-SHOT-011, docs/09 §5.3).

use super::tests::spec;
use super::tests_runtime::camera_shot;
use super::*;
use crate::session_api::default_target;
use oosst_core::audio::{
    AimingContext, Candidate, Features, FireMode, RecordedGateInput, SessionGate,
};
use oosst_core::session::{AuditAction, ShotStatus};

fn sent(receiver: &mut broadcast::Receiver<ServerEvent>) -> Vec<ServerEvent> {
    std::iter::from_fn(|| receiver.try_recv().ok()).collect()
}

fn gate_input(onset_us: i64) -> RecordedGateInput {
    RecordedGateInput {
        fire_mode: FireMode::Dry,
        session: SessionGate::Accepting,
        candidate: Candidate {
            trigger_index: 0,
            onset_index: 0,
            peak_index: 0,
            noise_floor_db: Some(-70.0),
            threshold_db: -30.0,
            features: Features {
                peak_db: -25.5,
                ..Features::default()
            },
        },
        onset_us,
        rapid_fire: false,
        aiming: AimingContext::Aiming,
        motion: None,
    }
}

fn meta(candidate_id: u64) -> AudioMeta {
    AudioMeta {
        candidate_id,
        onset_at: Instant::now(),
        av_offset_us: 0,
        features: json!({"peak_db": -25.5, "rise_ms": 0.4}),
        similarity: Some(0.42),
        label: None,
        fire_mode: None,
        gate_input: Some(gate_input(candidate_id as i64)),
        gate_reason: None,
        aim: None,
    }
}

fn ramp() -> Vec<Option<u16>> {
    (0..250).map(|k| Some(k as u16 * 10)).collect()
}

fn camera_actor() -> (Actor, broadcast::Receiver<ServerEvent>) {
    let (events, receiver) = broadcast::channel(4096);
    let mut actor = Actor::new(events);
    actor
        .new_session(spec("sound", &default_target(), "camera"))
        .expect("session");
    (actor, receiver)
}

#[test]
fn fr_shot_010_sound_message_has_the_envelope_and_features() {
    let (mut actor, mut rx) = camera_actor();
    sent(&mut rx);
    actor.record_audio_rejection(
        Instant::now(),
        meta(7),
        "relative_level".into(),
        "Peak 13 dB below the median".into(),
    );
    // The `sound` message waits for the envelope after the onset.
    assert!(!sent(&mut rx).iter().any(|event| event.kind == "sound"));
    let event = actor.snapshot.sound_events.last().cloned().expect("logged");
    assert_eq!(event.gate_input, Some(gate_input(7)), "gate input kept");
    actor.sound_envelope(7, ramp());
    let messages = sent(&mut rx);
    let sound = messages
        .iter()
        .find(|message| message.kind == "sound")
        .expect("sound message");
    assert_eq!(sound.ch, "sound");
    let data = &sound.data;
    assert_eq!(data["decision"], "rejected");
    assert_eq!(data["accepted"], false);
    assert_eq!(data["reason"], "relative_level");
    assert_eq!(data["level_dbfs"], -25.5);
    assert_eq!(data["similarity"], 0.42);
    assert_eq!(data["features"]["rise_ms"], 0.4);
    assert_eq!(data["envelope"]["rate_hz"], 500);
    assert_eq!(
        data["envelope"]["t0_us"].as_i64(),
        event.t_onset_us.map(|onset| onset - 250_000)
    );
    assert_eq!(data["envelope"]["values"], json!(ramp()));
    // The `state` snapshot does not carry the envelopes (size).
    actor.sync_snapshot();
    let state = serde_json::to_value(&actor.snapshot).expect("snapshot");
    assert!(state["sound_events"][0].get("envelope").is_none());

    // Without an envelope the message goes out after the hold time, and a
    // late envelope then gives `sound.updated`.
    actor.record_audio_rejection(Instant::now(), meta(8), "level".into(), "quiet".into());
    actor.release_held_sounds(Instant::now() + Duration::from_secs(2));
    let messages = sent(&mut rx);
    let sound = messages
        .iter()
        .find(|message| message.kind == "sound")
        .expect("sound after the hold time");
    assert_eq!(sound.data["reason"], "level");
    assert!(sound.data["envelope"].is_null());
    actor.sound_envelope(8, ramp());
    let messages = sent(&mut rx);
    let updated = messages
        .iter()
        .find(|message| message.kind == "sound.updated")
        .expect("sound.updated");
    assert_eq!(updated.ch, "sound");
    assert_eq!(updated.data["envelope"]["values"], json!(ramp()));
}

#[tokio::test]
async fn fr_shot_010_stored_sound_event_keeps_the_envelope() {
    let path = std::env::temp_dir().join(format!("oosst-sound-{}.db", uuid::Uuid::now_v7()));
    let (store, writer) = history::HistoryStore::open(path.clone()).expect("database");
    let (commands, receiver) = mpsc::channel(64);
    let (events, _) = broadcast::channel(4096);
    let actor = tokio::spawn(run_actor_with_history(receiver, events, Some(writer)));
    let (reply, result) = oneshot::channel();
    let spec = spec("Envelope", &default_target(), "camera");
    commands
        .send(Command::NewSession { spec, reply })
        .await
        .expect("new session");
    result.await.expect("reply").expect("created");
    commands
        .send(Command::AudioRejected {
            at: Instant::now(),
            meta: meta(3),
            reason: "level".into(),
            message: "quiet".into(),
        })
        .await
        .expect("rejected");
    commands
        .send(Command::SoundEnvelope {
            candidate_id: 3,
            values: ramp(),
        })
        .await
        .expect("envelope");
    super::tests::send_action(&commands, "session.end")
        .await
        .expect("ended");
    let (reply, snapshot) = oneshot::channel();
    commands.send(Command::Snapshot(reply)).await.expect("snap");
    let id = snapshot.await.expect("reply").session_id.expect("id");
    drop(commands);
    actor.await.expect("actor stops");

    let rows = store
        .session_rows(&id, history::query::Rows::SoundEvents)
        .expect("rows")
        .expect("session");
    let event = &rows[0];
    assert_eq!(event["decision"], "rejected");
    assert_eq!(event["features"]["peak_db"], -25.5);
    let envelope = &event["features"]["envelope"];
    assert_eq!(envelope["rate_hz"], 500);
    assert_eq!(
        envelope["t0_us"].as_i64(),
        event["t_onset_us"].as_i64().map(|onset| onset - 250_000)
    );
    assert_eq!(envelope["values"], json!(ramp()));
    let _ = std::fs::remove_file(path);
}

#[test]
fn fr_shot_011_delete_sets_manual_reject_and_restore_clears_it() {
    let (mut actor, mut rx) = super::tests::simulator_actor(&default_target());
    for (k, x) in [1.0, 2.0, 3.0].into_iter().enumerate() {
        camera_shot(&mut actor, (k as i64 + 1) * 4_000_000, x).expect("shot");
    }
    let event_of = |actor: &Actor, shot: usize| {
        let id = actor.snapshot.shots[shot].sound_event_id.expect("event id");
        actor
            .snapshot
            .sound_events
            .iter()
            .find(|event| event.id == id)
            .cloned()
            .expect("event")
    };
    assert!(event_of(&actor, 0).accepted);
    sent(&mut rx);
    actor
        .action("shot.delete", &json!({"shot_id": 0}))
        .expect("delete");
    let event = event_of(&actor, 0);
    assert_eq!(
        (event.accepted, event.reason.as_deref(), event.shot_id),
        (false, Some("manual_reject"), Some(0))
    );
    let updated = sent(&mut rx)
        .into_iter()
        .find(|message| message.kind == "sound.updated")
        .expect("sound.updated");
    assert_eq!(updated.data["reason"], "manual_reject");
    assert_eq!(updated.data["decision"], "rejected");
    actor
        .action("shot.restore", &json!({"shot_id": 0}))
        .expect("restore");
    let event = event_of(&actor, 0);
    assert_eq!((event.accepted, event.reason.as_deref()), (true, None));
    // Undo is a delete too.
    super::tests::act(&mut actor, "shot.undo").expect("undo");
    assert_eq!(event_of(&actor, 2).reason.as_deref(), Some("manual_reject"));
    // Promote of a `manual_reject` event restores its shot: no second shot.
    let id = event_of(&actor, 2).id;
    actor
        .action("shot.promote", &json!({"sound_event_id": id}))
        .expect("promote restores");
    assert_eq!(actor.snapshot.shots.len(), 3);
    assert_eq!(actor.snapshot.shots[2].status, ShotStatus::Valid);
    assert!(event_of(&actor, 2).accepted);
    let actions: Vec<_> = actor.snapshot.audit.iter().map(|a| a.action).collect();
    assert_eq!(
        actions,
        vec![
            AuditAction::Delete,
            AuditAction::Restore,
            AuditAction::Undo,
            AuditAction::Restore
        ]
    );
}

/// The shot decider gets the verdicts of the user on the sounds of this
/// session: a delete, a restore, and a rejected sound that counts as a shot.
#[test]
fn fr_shot_004_the_input_view_has_the_verdicts_of_the_user() {
    let (mut actor, _rx) = super::tests::simulator_actor(&default_target());
    camera_shot(&mut actor, 4_000_000, 1.0).expect("shot");
    let verdicts = |actor: &mut Actor| -> Vec<(i64, bool)> {
        let view = actor.input_view();
        assert!(view.verdicts.iter().all(|verdict| verdict.peak_db == -25.5));
        let own = view.verdicts.iter();
        own.map(|verdict| (verdict.onset_us, verdict.own_shot))
            .collect()
    };
    let delete = json!({"shot_id": 0});
    // A shot without a sound of the microphone has no level.
    actor.action("shot.delete", &delete).expect("delete");
    actor.action("shot.restore", &delete).expect("restore");
    assert_eq!(verdicts(&mut actor), []);
    actor.snapshot.sound_events[0].gate_input = Some(gate_input(70));
    actor.action("shot.delete", &delete).expect("delete");
    assert_eq!(verdicts(&mut actor), [(70, false)]);
    actor.action("shot.restore", &delete).expect("restore");
    assert_eq!(verdicts(&mut actor), [(70, true)]);
    // A sound that the re-arm rule refused.
    actor.set_manual_clock(5_000_000);
    camera_shot(&mut actor, 5_000_000, 0.5).expect_err("not re-armed");
    let event = actor.snapshot.sound_events.last_mut().expect("event");
    event.gate_input = Some(gate_input(80));
    let id = event.id;
    actor
        .action("shot.promote", &json!({"sound_event_id": id}))
        .expect("promote");
    assert_eq!(verdicts(&mut actor), [(70, true), (80, true)]);
    actor.action("session.end", &json!({})).expect("end");
    actor
        .new_session(spec("next", &default_target(), "camera"))
        .expect("session");
    assert_eq!(verdicts(&mut actor), []);
}

#[test]
fn fr_shot_011_promote_a_gate_rejected_audio_event_at_its_aim() {
    // docs/09 §5.3: a gate-rejected audio event keeps the aim at its time,
    // so Promote scores it there.
    let (mut actor, _rx) = camera_actor();
    let mut aimed = meta(9);
    aimed.av_offset_us = 14_000;
    aimed.aim = Some(crate::camera::TriggerAim {
        aim: oosst_core::AimPosition {
            x_mm: 3.0,
            y_mm: -1.0,
        },
        zero: super::tests::ZERO,
        pos_approx: false,
        interp: None,
    });
    actor.record_audio_rejection(
        Instant::now(),
        aimed,
        "relative_level".into(),
        "quiet".into(),
    );
    let event = actor.snapshot.sound_events.last().cloned().expect("logged");
    assert_eq!((event.x_mm, event.y_mm), (Some(3.0), Some(-1.0)));
    actor
        .action("shot.promote", &json!({"sound_event_id": event.id}))
        .expect("promote");
    let shot = actor.snapshot.shots.last().expect("promoted shot");
    assert_eq!((shot.x_mm, shot.y_mm), (3.0, -1.0));
    assert_eq!(shot.source.as_deref(), Some("promoted"));
    assert_eq!(shot.av_offset_us, Some(14_000), "offset of the event");
    // Without camera samples the event has no aim and Promote refuses it.
    actor.record_audio_rejection(Instant::now(), meta(10), "level".into(), "quiet".into());
    let event = actor.snapshot.sound_events.last().cloned().expect("logged");
    assert_eq!(event.x_mm, None);
    assert!(actor
        .action("shot.promote", &json!({"sound_event_id": event.id}))
        .is_err());
}

/// An accepted audio shot at `t_us` whose candidate has the label of
/// `fire_mode` (FR-SHOT-015).
fn audio_shot(actor: &mut Actor, t_us: i64, x_mm: f64, fire_mode: FireMode) -> u32 {
    audio_shot_with_offset(actor, t_us, x_mm, fire_mode, 0)
}

/// [`audio_shot`] with the A/V offset of the decision, µs.
fn audio_shot_with_offset(
    actor: &mut Actor,
    t_us: i64,
    x_mm: f64,
    fire_mode: FireMode,
    av_offset_us: i64,
) -> u32 {
    let mut audio = meta(t_us as u64);
    audio.av_offset_us = av_offset_us;
    audio.fire_mode = Some(fire_mode);
    audio.label = Some(oosst_core::audio::Label {
        kind: fire_mode.fire_kind(),
        similarity_dry: None,
        similarity_live: Some(0.7),
    });
    actor.pending_audio = Some(audio);
    actor.set_manual_clock(t_us);
    actor.trace_gate.end_episode();
    actor
        .trace_gate
        .push(1000.0, 0.0, t_us - 2_000_000, actor.aim_seq + 1);
    actor.trace_gate.push(x_mm, 0.0, t_us, actor.aim_seq + 2);
    actor.aim_seq += 2;
    let aim = super::tests::camera_aim(x_mm, 0.0);
    let id = actor
        .decide_shot(t_us, super::view::SoundSource::Audio, aim, true)
        .expect("audio shot");
    actor.pending_audio = None;
    id
}

/// FR-SHOT-008, docs/09 §7 step 5: a shot keeps the A/V offset of its own
/// decision, also when a later decision uses another offset.
#[test]
fn fr_shot_008_shot_keeps_the_av_offset_of_its_decision() {
    let (mut actor, _rx) = super::tests::simulator_actor(&default_target());
    for (t_us, offset) in [(3_000_000, 14_000), (6_000_000, 9_000)] {
        audio_shot_with_offset(&mut actor, t_us, 1.0, FireMode::Dry, offset);
    }
    let shots = &actor.snapshot.shots;
    let offsets: Vec<_> = shots.iter().map(|shot| shot.av_offset_us).collect();
    assert_eq!(offsets, [Some(14_000), Some(9_000)]);
    let events = &actor.snapshot.sound_events;
    assert_eq!(events[0].av_offset_us, Some(14_000));
    assert_eq!(shots[0].t_onset_us, events[0].t_onset_us);
}

fn session_fire_mode(actor: &mut Actor) -> Option<oosst_core::audio::SessionFireMode> {
    actor.sync_snapshot();
    actor.snapshot.fire_mode
}

/// FR-SHOT-004 "Fire mode comes from the session": with an `air_pistol`
/// profile (live fire mode `air`), each shot stores the fire mode of its
/// label, and the session stores `mixed`. FR-SHOT-015 "Session fire
/// mode": one value when all shots have it, none without a shot.
#[test]
fn fr_shot_004_fire_mode_comes_from_the_session() {
    use oosst_core::audio::{FireKind, SessionFireMode};
    let (mut actor, _rx) = super::tests::simulator_actor(&default_target());
    assert_eq!(session_fire_mode(&mut actor), None, "no shot");
    audio_shot(&mut actor, 3_000_000, 1.0, FireMode::Dry);
    assert_eq!(session_fire_mode(&mut actor), Some(SessionFireMode::Dry));
    audio_shot(&mut actor, 6_000_000, 2.0, FireMode::Air);
    assert_eq!(session_fire_mode(&mut actor), Some(SessionFireMode::Mixed));
    let modes: Vec<_> = actor.snapshot.shots.iter().map(|s| s.fire_mode).collect();
    assert_eq!(modes, vec![Some(FireMode::Dry), Some(FireMode::Air)]);
    // The sound event keeps the label and its similarities (FR-SHOT-010).
    let event = actor.snapshot.sound_events.last().cloned().expect("event");
    assert_eq!(event.fire_kind, Some(FireKind::Live));
    assert_eq!(event.fire_mode, Some(FireMode::Air));
    assert_eq!(event.similarity_live, Some(0.7));
    let stored = serde_json::to_value(&actor.snapshot.shots[1]).expect("json");
    assert_eq!(stored["fire_mode"], "air");
    // A deleted shot does not count.
    actor
        .action("shot.delete", &json!({"shot_id": 1}))
        .expect("delete");
    assert_eq!(session_fire_mode(&mut actor), Some(SessionFireMode::Dry));
    actor
        .action("shot.delete", &json!({"shot_id": 0}))
        .expect("delete");
    assert_eq!(session_fire_mode(&mut actor), None, "all shots deleted");
    // Only live shots of a `rifle_22` profile: `cartridge`.
    let (mut actor, _rx) = super::tests::simulator_actor(&default_target());
    audio_shot(&mut actor, 3_000_000, 1.0, FireMode::Cartridge);
    audio_shot(&mut actor, 6_000_000, 2.0, FireMode::Cartridge);
    assert_eq!(
        session_fire_mode(&mut actor),
        Some(SessionFireMode::Cartridge)
    );
    // An older session: its shots have no fire mode, so the stored session
    // fire mode stays.
    let (mut actor, _rx) = super::tests::simulator_actor(&default_target());
    camera_shot(&mut actor, 3_000_000, 1.0).expect("shot");
    actor.snapshot.fire_mode = Some(SessionFireMode::Air);
    assert_eq!(session_fire_mode(&mut actor), Some(SessionFireMode::Air));
}

/// FR-MET-001 "Recoil flag": the metrics of a live shot have the flag
/// `recoil` for a `cartridge` shot only, also after the post-shot window.
#[test]
fn fr_met_001_live_metrics_mark_a_cartridge_shot() {
    let (mut actor, _rx) = super::tests::simulator_actor(&default_target());
    audio_shot(&mut actor, 3_000_000, 1.0, FireMode::Dry);
    audio_shot(&mut actor, 6_000_000, 2.0, FireMode::Cartridge);
    let flags = |actor: &Actor| -> Vec<Value> {
        let shots = &actor.snapshot.shots;
        shots
            .iter()
            .map(|shot| shot.metrics.as_ref().expect("metrics")["recoil"].clone())
            .collect()
    };
    assert_eq!(flags(&actor), [false, true]);
    actor.complete_followthrough_at_end();
    assert!(actor
        .snapshot
        .shots
        .iter()
        .all(|shot| shot.followthrough_complete));
    assert_eq!(flags(&actor), [false, true]);
}

/// A promoted audio event keeps the fire mode of its label (FR-SHOT-015).
#[test]
fn fr_shot_015_promoted_shot_keeps_the_fire_mode_of_its_event() {
    let (mut actor, _rx) = camera_actor();
    let mut aimed = meta(11);
    aimed.fire_mode = Some(FireMode::Cartridge);
    aimed.aim = Some(crate::camera::TriggerAim {
        aim: oosst_core::AimPosition {
            x_mm: 3.0,
            y_mm: -1.0,
        },
        zero: super::tests::ZERO,
        pos_approx: false,
        interp: None,
    });
    actor.record_audio_rejection(Instant::now(), aimed, "no_recoil".into(), "steady".into());
    let event = actor.snapshot.sound_events.last().cloned().expect("logged");
    assert_eq!(event.fire_mode, Some(FireMode::Cartridge));
    actor
        .action("shot.promote", &json!({"sound_event_id": event.id}))
        .expect("promote");
    let shot = actor.snapshot.shots.last().expect("promoted shot");
    assert_eq!(shot.fire_mode, Some(FireMode::Cartridge));
}
