//! Storage-side actor tests: rejected audio decisions become session sound
//! events, snippets follow `audio.save_snippets` and the 300 cap
//! (FR-SHOT-009), and engine runs become `phase` rows (docs/16 §4.3).

use super::tests::spec;
use super::*;
use crate::session_api::default_target;
use oosst_core::settings::SaveSnippets;

fn meta(candidate_id: u64) -> AudioMeta {
    AudioMeta {
        candidate_id,
        onset_at: Instant::now(),
        features: json!({"peak_db": -30.0}),
        similarity: None,
    }
}

fn camera_actor() -> Actor {
    let (events, _) = broadcast::channel(4096);
    let mut actor = Actor::new(events);
    actor
        .new_session(spec("storage", &default_target(), "camera"))
        .expect("session");
    actor
}

#[test]
fn fr_shot_009_rejected_decisions_are_logged_and_snippets_are_capped_at_300() {
    let mut actor = camera_actor();
    for id in 0..301 {
        actor.record_audio_rejection(Instant::now(), meta(id), "level".into(), "too quiet".into());
        actor.audio_snippet(id, 48_000, Arc::new(vec![0; 8]));
    }
    let last = actor.snapshot.sound_events.last().expect("logged");
    assert_eq!(
        (last.accepted, last.reason.as_deref()),
        (false, Some("level"))
    );
    assert_eq!(last.candidate_id, Some(300));
    assert!(last.t_onset_us.is_some());
    assert_eq!(actor.snapshot.rejections["level"], 301);
    assert_eq!(actor.pending_snippets.len(), 300);
    assert_eq!(actor.snapshot.snippets_stored, 300);
    assert_eq!(actor.snapshot.snippets_capped, 1);
    // A snippet that arrives before its decision waits for it.
    actor.audio_snippet(500, 48_000, Arc::new(vec![1; 8]));
    assert_eq!(actor.unmatched_snippets.len(), 1);
    let mut settings = Settings::default();
    settings.audio.save_snippets = SaveSnippets::Accepted;
    actor.settings = Arc::new(settings);
    actor.record_audio_rejection(Instant::now(), meta(500), "level".into(), "quiet".into());
    assert!(actor.unmatched_snippets.is_empty());
    // `accepted` stores no rejected snippets.
    assert_eq!(actor.pending_snippets.len(), 300);
}

#[test]
fn fr_shot_009_audio_rejections_need_a_camera_session() {
    let (events, _) = broadcast::channel(64);
    let mut actor = Actor::new(events);
    actor.record_audio_rejection(Instant::now(), meta(1), "no_session".into(), "idle".into());
    assert!(actor.snapshot.sound_events.is_empty());
    actor
        .new_session(spec("sim", &default_target(), "simulator"))
        .expect("session");
    actor.record_audio_rejection(Instant::now(), meta(2), "level".into(), "quiet".into());
    assert!(actor.snapshot.sound_events.is_empty());
}

#[test]
fn fr_data_001_engine_runs_and_pauses_become_phase_and_pause_rows() {
    let mut actor = camera_actor();
    actor.action("session.pause", &Value::Null).expect("paused");
    let extra = actor.storage_extra();
    assert_eq!(extra.runs.len(), 1);
    assert_eq!(extra.runs[0].kind, "free");
    assert_eq!(
        extra.runs[0].target_id.as_deref(),
        Some(default_target().as_str())
    );
    assert_eq!(extra.pauses.len(), 1);
    assert_eq!(extra.pauses[0].1, None);
}

/// FR-CAL-007, docs/17 §4.3: the wizard state goes to the `state` channel,
/// the wizard enters a calibration phase, and a session end stops it.
#[test]
fn fr_cal_007_wizard_state_goes_to_the_state_channel_and_ends_with_the_session() {
    let (events, mut receiver) = broadcast::channel(4096);
    let mut actor = Actor::new(events);
    actor
        .new_session(spec("wizard", &default_target(), "camera"))
        .expect("session");
    actor.set_manual_clock(1_000_000);
    let start = wizard::WizardStart {
        step: None,
        target_id: default_target(),
        params: oosst_core::geometry::CalibrationParams::default(),
        width: 640,
        height: 480,
        black_diameter_mm: 59.5,
        storage: crate::calibration_sync::WizardStorage {
            stored: false,
            message: Some("not stored".to_owned()),
        },
    };
    let reply = actor
        .wizard_request(WizardRequest::Start(Box::new(start.clone())))
        .expect("start");
    assert!(reply.state.active);
    assert_eq!(
        actor.snapshot.phases.last().and_then(|phase| phase.kind),
        Some(oosst_core::session::PhaseKind::Calibration)
    );
    assert!(actor
        .wizard_request(WizardRequest::Start(Box::new(start)))
        .is_err());
    let skipped = actor.wizard_request(WizardRequest::Skip).expect("skip");
    assert_eq!(skipped.changed, None);
    let wizard_messages = |receiver: &mut broadcast::Receiver<ServerEvent>| {
        let mut states = Vec::new();
        while let Ok(event) = receiver.try_recv() {
            if event.kind == "calibration.wizard" {
                assert_eq!(event.ch, "state");
                states.push(event.data["active"].clone());
            }
        }
        states
    };
    assert_eq!(wizard_messages(&mut receiver), [json!(true), json!(true)]);
    actor.action("session.end", &Value::Null).expect("end");
    assert!(!actor.wizard_state().active);
    assert_eq!(wizard_messages(&mut receiver), [json!(false)]);
}
