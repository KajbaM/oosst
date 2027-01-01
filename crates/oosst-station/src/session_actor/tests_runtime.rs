//! M4 session-runtime tests: the station drives the core engine, episodes
//! and the shot flow (FR-SES-002/003/005/006/007/010, FR-SCO-005/006,
//! FR-MOD-001, FR-PAR-008, FR-TRK-002/003/004, FR-SHOT-006, E2E-01/04/05/15
//! at actor level).

use super::tests::{act, camera_aim, run_simulator, simulator_actor, spec, with_preset};
use super::view::{EpisodeKind, SoundSource};
use super::*;
use crate::session_api::default_target;
use oosst_core::session::{AuditAction, ShotKind, ShotStatus};
use oosst_core::vision::AimingState;

fn events(receiver: &mut broadcast::Receiver<ServerEvent>) -> Vec<ServerEvent> {
    let mut out = Vec::new();
    while let Ok(event) = receiver.try_recv() {
        out.push(event);
    }
    out
}

fn manual_actor(preset: &str, input_mode: &str) -> (Actor, broadcast::Receiver<ServerEvent>) {
    let (sender, receiver) = broadcast::channel(1 << 16);
    let mut actor = Actor::new(sender);
    actor
        .new_session(with_preset(
            spec("runtime", &default_target(), input_mode),
            preset,
        ))
        .expect("session");
    actor.set_manual_clock(0);
    (actor, receiver)
}

/// A camera decision at `t_us` after a fresh on-target trace (re-armed).
pub(super) fn camera_shot(actor: &mut Actor, t_us: i64, x_mm: f64) -> Result<u32, String> {
    actor.set_manual_clock(t_us);
    actor.trace_gate.end_episode();
    actor
        .trace_gate
        .push(1000.0, 0.0, t_us - 2_000_000, actor.aim_seq + 1);
    actor.trace_gate.push(x_mm, 0.0, t_us, actor.aim_seq + 2);
    actor.aim_seq += 2;
    actor.decide_shot(t_us, SoundSource::Camera, camera_aim(x_mm, 0.0), true)
}

#[test]
fn fr_ses_001_default_preset_is_free_training_and_starts_on_creation() {
    let (mut actor, _rx) = simulator_actor(&default_target());
    actor.sync_snapshot();
    assert_eq!(actor.snapshot.preset_id.as_deref(), Some("free_training"));
    assert_eq!(actor.snapshot.status, "running");
    assert!(actor.snapshot.actions.pause && actor.snapshot.actions.sighter);
    assert!(!actor.snapshot.actions.start);
    let (mut actor, _rx) = manual_actor("issf_10m_ap_qualification", "simulator");
    actor.sync_snapshot();
    assert_eq!(actor.snapshot.status, "created");
    assert!(actor.snapshot.actions.start && actor.snapshot.actions.cancel);
    assert_eq!(actor.snapshot.phases.len(), 2);
    assert!(actor
        .new_session(with_preset(
            spec("bad", &default_target(), "simulator"),
            "no_such_preset"
        ))
        .is_err());
}

/// docs/12 §2: a session that never started does not stay in the library
/// when a new session replaces it.
#[test]
fn fr_ses_002_a_new_session_cancels_the_session_that_waits_for_start() {
    let (mut actor, _rx) = manual_actor("issf_10m_ap_qualification", "simulator");
    let id = actor.snapshot.session_id.clone().expect("id");
    actor
        .new_session(spec("next", &default_target(), "simulator"))
        .expect("session");
    assert_ne!(actor.snapshot.session_id.as_deref(), Some(id.as_str()));
    assert_eq!(actor.pending_deletes, vec![id]);
}

#[test]
fn fr_ses_002_cancel_from_created_deletes_the_session() {
    let (mut actor, _rx) = manual_actor("issf_10m_ap_qualification", "simulator");
    let id = actor.snapshot.session_id.clone().expect("id");
    act(&mut actor, "session.cancel").expect("cancel");
    assert_eq!(actor.snapshot.status, "idle");
    assert!(actor.snapshot.session_id.is_none());
    assert_eq!(actor.pending_deletes, vec![id]);
    assert!(act(&mut actor, "session.start").is_err());
}

#[test]
fn fr_ses_002_discard_needs_confirmation_and_commits_after_the_undo_window() {
    let (mut actor, _rx) = simulator_actor(&default_target());
    let id = actor.snapshot.session_id.clone().expect("id");
    act(&mut actor, "session.end").expect("end");
    assert!(actor
        .action("session.discard", &json!({"confirm": false}))
        .is_err());
    actor
        .action("session.discard", &json!({"confirm": true}))
        .expect("discard");
    actor.sync_snapshot();
    assert_eq!(actor.snapshot.status, "discarded");
    assert_eq!(actor.snapshot.discard_at_us, Some(10_000_000));
    assert!(actor.snapshot.actions.discard_undo);
    act(&mut actor, "session.discard.undo").expect("undo");
    actor.sync_snapshot();
    assert_eq!(actor.snapshot.status, "ended");
    actor.set_manual_clock(1_000_000);
    actor
        .action("session.discard", &json!({"confirm": true}))
        .expect("discard again");
    actor.set_manual_clock(10_999_999);
    assert!(actor.pending_deletes.is_empty());
    actor.set_manual_clock(11_000_000);
    assert_eq!(actor.snapshot.status, "idle");
    assert_eq!(actor.pending_deletes, vec![id]);
}

#[test]
fn e2e_05_fr_ses_003_pause_rejects_shots_with_reason_paused_and_stops_timers() {
    let (mut actor, mut rx) = simulator_actor(&default_target());
    actor.set_manual_clock(1_000_000);
    act(&mut actor, "session.pause").expect("pause");
    actor.set_manual_clock(5_000_000);
    let error = act(&mut actor, "sim.shot").expect_err("paused");
    assert!(error.contains("paused"), "{error}");
    actor.sync_snapshot();
    assert_eq!(actor.snapshot.elapsed_us, 1_000_000, "active time stopped");
    let timer = actor.snapshot.timer.clone().expect("timer");
    assert!(!timer.timer_running);
    let event = actor.snapshot.sound_events.last().expect("logged");
    assert_eq!(
        (event.accepted, event.reason.as_deref()),
        (false, Some("paused"))
    );
    assert_eq!(actor.snapshot.rejections.get("paused"), Some(&1));
    assert!(events(&mut rx)
        .iter()
        .any(|e| e.kind == "sound" && e.data["reason"] == "paused"));
    act(&mut actor, "session.resume").expect("resume");
    actor.set_manual_clock(6_000_000);
    actor.sync_snapshot();
    assert_eq!(actor.snapshot.elapsed_us, 2_000_000);
    assert!(actor.snapshot.shots.is_empty());
}

#[test]
fn e2e_15_fr_par_008_preview_tracks_but_rejects_shots_with_reason_preview() {
    let (mut actor, mut rx) = simulator_actor(&default_target());
    actor
        .action("session.preview", &json!({"on": true}))
        .expect("preview");
    run_simulator(&mut actor, oosst_core::simulator_cycle(1).end_us);
    let sent = events(&mut rx);
    assert!(
        sent.iter().filter(|e| e.kind == "aim").count() > 300,
        "tracking runs"
    );
    assert!(actor.snapshot.shots.is_empty());
    assert!(
        actor.simulator_skipped_shots >= 2,
        "automatic shots rejected"
    );
    let error = act(&mut actor, "sim.shot").expect_err("preview");
    assert!(error.contains("preview"), "{error}");
    actor.sync_snapshot();
    assert!(actor.snapshot.preview);
    assert!(actor.snapshot.rejections["preview"] >= 3);
    assert!(
        actor.snapshot.elapsed_us > 20_000_000,
        "timers keep running"
    );
    // Episodes run in preview and are flagged (docs/12 §2).
    assert!(actor
        .snapshot
        .episodes
        .iter()
        .any(|e| e.kind == EpisodeKind::NonShot && e.preview));
    actor
        .action("session.preview", &json!({"on": false}))
        .expect("preview off");
    run_simulator(&mut actor, oosst_core::simulator_cycle(2).end_us);
    assert_eq!(actor.snapshot.shots.len(), 1);
}

#[test]
fn fr_ses_005_sighter_toggle_marks_following_shots_in_free_training() {
    let (mut actor, _rx) = simulator_actor(&default_target());
    camera_shot(&mut actor, 1_000_000, 1.0).expect("practice");
    actor
        .action("session.sighter", &json!({"on": true}))
        .expect("sighter on");
    camera_shot(&mut actor, 5_000_000, 2.0).expect("sighter");
    actor
        .action("session.sighter", &json!({"on": false}))
        .expect("sighter off");
    camera_shot(&mut actor, 9_000_000, 3.0).expect("practice");
    let kinds: Vec<_> = actor
        .snapshot
        .shots
        .iter()
        .map(|s| (s.kind, s.display_number))
        .collect();
    assert_eq!(
        kinds,
        vec![
            (ShotKind::Practice, Some(1)),
            (ShotKind::Sighter, Some(1)),
            (ShotKind::Practice, Some(2)),
        ]
    );
}

#[test]
fn fr_ses_005_free_training_starts_with_sighters_by_default() {
    let (events, _rx) = tokio::sync::broadcast::channel(1 << 10);
    let mut actor = Actor::new(events);
    actor
        .new_session(spec("simulated", &default_target(), "simulator"))
        .expect("session");
    actor.set_manual_clock(0);
    actor.sync_snapshot();
    // The clients show the sighter mark from the snapshot (FR-LIVE-010).
    assert_eq!(actor.snapshot.shot_kind, Some(ShotKind::Sighter));
    camera_shot(&mut actor, 1_000_000, 1.0).expect("sighter");
    actor
        .action("session.sighter", &json!({"on": false}))
        .expect("sighter off");
    actor.sync_snapshot();
    assert_eq!(actor.snapshot.shot_kind, Some(ShotKind::Practice));
    camera_shot(&mut actor, 5_000_000, 2.0).expect("practice");
    let kinds: Vec<_> = actor.snapshot.shots.iter().map(|s| s.kind).collect();
    assert_eq!(kinds, [ShotKind::Sighter, ShotKind::Practice]);
}

#[test]
fn e2e_04_fr_ses_006_undo_restore_delete_and_promote_with_totals_and_audit() {
    let (mut actor, mut rx) = simulator_actor(&default_target());
    for (k, x) in [1.0, 2.0, 3.0].into_iter().enumerate() {
        camera_shot(&mut actor, (k as i64 + 1) * 4_000_000, x).expect("shot");
    }
    let total = |actor: &mut Actor| {
        actor.sync_snapshot();
        let summary = actor.snapshot.summary.clone().expect("summary");
        summary
            .by_kind
            .get(&ShotKind::Practice)
            .map_or((0, 0), |t| (t.shots, t.total_tenths))
    };
    let all: u32 = actor
        .snapshot
        .shots
        .iter()
        .map(|s| u32::from(s.score_tenths))
        .sum();
    assert_eq!(total(&mut actor), (3, all));
    actor
        .action("shot.delete", &json!({"shot_id": 0}))
        .expect("delete");
    let numbers: Vec<_> = actor
        .snapshot
        .shots
        .iter()
        .map(|s| s.display_number)
        .collect();
    assert_eq!(numbers, vec![None, Some(1), Some(2)], "display renumbering");
    let first = u32::from(actor.snapshot.shots[0].score_tenths);
    assert_eq!(total(&mut actor), (2, all - first));
    act(&mut actor, "shot.undo").expect("undo");
    assert_eq!(actor.snapshot.shots[2].status, ShotStatus::Deleted);
    actor
        .action("shot.restore", &json!({"shot_id": 0}))
        .expect("restore");
    assert!(actor
        .action("shot.restore", &json!({"shot_id": 1}))
        .is_err());
    let actions: Vec<_> = actor.snapshot.audit.iter().map(|a| a.action).collect();
    assert_eq!(
        actions,
        vec![AuditAction::Delete, AuditAction::Undo, AuditAction::Restore]
    );
    let sent = events(&mut rx);
    assert!(sent
        .iter()
        .any(|e| e.kind == "shot.updated" && e.data["status"] == "deleted"));
    // Promote: a decision refused by the re-arm gate becomes a shot.
    actor.set_manual_clock(14_000_000);
    let refused = actor
        .decide_shot(14_000_000, SoundSource::Camera, camera_aim(0.5, 0.0), true)
        .expect_err("not re-armed");
    assert!(refused.contains("Move aim"));
    let event = actor.snapshot.sound_events.last().cloned().expect("event");
    assert_eq!(event.reason.as_deref(), Some("not_aiming"));
    actor
        .action("shot.promote", &json!({"sound_event_id": event.id}))
        .expect("promote");
    let promoted = actor.snapshot.shots.last().expect("promoted shot");
    assert_eq!((promoted.t_us, promoted.x_mm), (14_000_000, 0.5));
    assert_eq!(promoted.sound_event_id, Some(event.id));
    assert!(actor
        .snapshot
        .sound_events
        .iter()
        .any(|e| e.id == event.id && e.promoted));
    assert!(actor
        .action("shot.promote", &json!({"sound_event_id": event.id}))
        .is_err());
    assert_eq!(total(&mut actor).0, 3);
}

#[test]
fn fr_ses_005_excluded_shot_leaves_totals_and_stays_in_the_list() {
    let (mut actor, mut rx) = simulator_actor(&default_target());
    for (k, x) in [1.0, 2.0, 3.0].into_iter().enumerate() {
        camera_shot(&mut actor, (k as i64 + 1) * 4_000_000, x).expect("shot");
    }
    let total = |actor: &mut Actor| {
        actor.sync_snapshot();
        let summary = actor.snapshot.summary.clone().expect("summary");
        let practice = summary.by_kind.get(&ShotKind::Practice).copied();
        (
            practice.map_or((0, 0), |t| (t.shots, t.total_tenths)),
            summary.excluded_shots,
        )
    };
    let tenths: Vec<u32> = actor
        .snapshot
        .shots
        .iter()
        .map(|s| u32::from(s.score_tenths))
        .collect();
    actor
        .action("shot.exclude", &json!({"shot_id": 1}))
        .expect("exclude");
    assert_eq!(
        total(&mut actor),
        ((2, tenths[0] + tenths[2]), 1),
        "excluded shot leaves the totals"
    );
    let shot = &actor.snapshot.shots[1];
    assert_eq!(shot.status, ShotStatus::Excluded);
    assert_eq!(shot.display_number, Some(2), "the shot keeps its number");
    assert!(!shot.counts_in_statistics());
    assert_eq!(actor.snapshot.shots.len(), 3, "the shot stays in the list");
    assert!(events(&mut rx)
        .iter()
        .any(|e| e.kind == "shot.updated" && e.data["status"] == "excluded"));
    actor
        .action("shot.include", &json!({"shot_id": 1}))
        .expect("include");
    assert_eq!(total(&mut actor), ((3, tenths.iter().sum()), 0));
    assert!(actor
        .action("shot.include", &json!({"shot_id": 1}))
        .is_err());
    let actions: Vec<_> = actor.snapshot.audit.iter().map(|a| a.action).collect();
    assert_eq!(actions, vec![AuditAction::Exclude, AuditAction::Include]);
}

#[test]
fn fr_sco_006_projectile_override_takes_precedence_in_scoring() {
    // 8.3 mm from centre on the 10 m pistol target: a 4.5 mm pellet edge is
    // outside the 10 ring, a 5.6 mm one touches it.
    let (mut default, _rx) = simulator_actor(&default_target());
    camera_shot(&mut default, 1_000_000, 8.3).expect("shot");
    let (sender, _rx2) = broadcast::channel(1024);
    let mut wide = Actor::new(sender);
    let mut session = spec("wide", &default_target(), "simulator");
    session.projectile_mm = Some(5.6);
    wide.new_session(session).expect("session");
    wide.set_manual_clock(0);
    camera_shot(&mut wide, 1_000_000, 8.3).expect("shot");
    assert_eq!(default.snapshot.projectile_mm, Some(4.5));
    assert_eq!(wide.snapshot.projectile_mm, Some(5.6));
    assert_eq!(default.snapshot.shots[0].score_int, 9);
    assert_eq!(wide.snapshot.shots[0].score_int, 10);
}

#[test]
fn fr_mod_001_match_preset_runs_sighting_then_match_with_phase_totals() {
    let (mut actor, mut rx) = manual_actor("issf_10m_ap_qualification", "simulator");
    act(&mut actor, "session.start").expect("start");
    camera_shot(&mut actor, 2_000_000, 1.0).expect("sighter");
    assert!(actor
        .action("session.sighter", &json!({"on": true}))
        .is_err());
    act(&mut actor, "session.phase.next").expect("match begins");
    camera_shot(&mut actor, 6_000_000, 2.0).expect("match shot");
    camera_shot(&mut actor, 10_000_000, 3.0).expect("match shot");
    let kinds: Vec<_> = actor
        .snapshot
        .shots
        .iter()
        .map(|s| (s.kind, s.display_number, s.phase_index))
        .collect();
    assert_eq!(
        kinds,
        vec![
            (ShotKind::Sighter, Some(1), 0),
            (ShotKind::Match, Some(1), 1),
            (ShotKind::Match, Some(2), 1),
        ]
    );
    actor.sync_snapshot();
    let summary = actor.snapshot.summary.clone().expect("summary");
    assert_eq!(summary.phases.len(), 2);
    assert_eq!(summary.by_kind[&ShotKind::Match].shots, 2);
    assert_eq!(summary.series.len(), 2, "persisted series rows");
    let timer = actor.snapshot.timer.clone().expect("timer");
    assert_eq!(timer.label.as_deref(), Some("Match"));
    assert!(timer.remaining_us.is_some_and(|r| r <= 4_500_000_000));
    let sent = events(&mut rx);
    assert!(sent
        .iter()
        .any(|e| e.kind == "signal.cue" && e.data["value"] == "match_begins"));
    assert!(sent.iter().any(|e| e.kind == "timer"));
}

#[test]
fn fr_shot_006_created_at_decision_updated_after_follow_through_and_mpi_patch() {
    let (mut actor, mut rx) = simulator_actor(&default_target());
    let first = oosst_core::simulator_cycle(0).shot_us;
    run_simulator(&mut actor, first + 1_000_000);
    let sent = events(&mut rx);
    let created = sent
        .iter()
        .find(|e| e.kind == "shot.created")
        .expect("shot.created");
    assert_eq!(created.t_us, first);
    assert_eq!(created.data["followthrough_complete"], false);
    assert!(created.data["metrics"]["aiming_time_s"].is_number());
    assert!(!sent.iter().any(|e| e.kind == "shot.updated"));
    run_simulator(&mut actor, first + 1_600_000);
    let sent = events(&mut rx);
    let updated = sent
        .iter()
        .find(|e| e.kind == "shot.updated")
        .expect("shot.updated after the post-shot window");
    assert_eq!(updated.data["followthrough_complete"], true);
    assert!(updated.data["metrics"]["followthrough_mm"].is_number());
    // The second shot moves the MPI: earlier 10a0 values change in one patch.
    run_simulator(&mut actor, oosst_core::simulator_cycle(1).shot_us + 100_000);
    let sent = events(&mut rx);
    let patch = sent
        .iter()
        .find(|e| e.kind == "shot.metrics_patch")
        .expect("metrics patch");
    assert!(patch.data["metrics"]["p10a0"]["0"].is_number());
}

#[test]
fn nfr_rel_002_fr_shot_006_kept_shot_points_cover_the_control_window_only() {
    // The patch reads only W[-C, 0] (`center_metrics`), so the actor keeps
    // C plus a margin before each shot and nothing after it. A 2 h session
    // has about 900 shots (NFR-REL-002).
    let (mut actor, mut rx) = simulator_actor(&default_target());
    run_simulator(
        &mut actor,
        oosst_core::simulator_cycle(2).shot_us + 2_000_000,
    );
    let _ = events(&mut rx);
    let control_us = i64::from(actor.settings.metrics.control_time_ms) * 1000;
    actor.sync_snapshot();
    assert!(actor.shot_points.len() >= 2, "completed follow-throughs");
    for (id, kept) in &actor.shot_points {
        let points = kept.trace_points();
        let shot = actor
            .snapshot
            .shots
            .iter()
            .find(|shot| shot.id == *id)
            .expect("shot");
        assert!(
            points.iter().any(|p| p.t_us <= shot.t_us - control_us),
            "shot {id}: C covered"
        );
        assert!(
            points
                .iter()
                .all(|p| p.t_us >= shot.t_us - control_us - super::shots::PATCH_MARGIN_US),
            "shot {id}: no point before C and the margin"
        );
        assert!(
            points.iter().all(|p| p.t_us <= shot.t_us),
            "shot {id}: no point after the shot"
        );
        // An in-place `collect` keeps the allocation of the whole episode
        // for each shot, and a long session then grows by tens of MB.
        assert!(
            kept.points.capacity() <= kept.points.len() + kept.points.len() / 10,
            "shot {id}: capacity {} for {} kept samples",
            kept.points.capacity(),
            kept.points.len()
        );
    }
}

#[test]
fn fr_shot_006_session_end_completes_the_open_follow_through() {
    let (mut actor, mut rx) = simulator_actor(&default_target());
    let first = oosst_core::simulator_cycle(0).shot_us;
    run_simulator(&mut actor, first + 200_000);
    actor.sync_snapshot();
    assert!(!actor.snapshot.shots[0].followthrough_complete);
    let _ = events(&mut rx);
    act(&mut actor, "session.end").expect("end");
    actor.sync_snapshot();
    // Tracking stops at the end, so the stored ended session is final.
    assert!(actor.snapshot.shots[0].followthrough_complete);
    let sent = events(&mut rx);
    assert!(sent
        .iter()
        .any(|e| e.kind == "shot.updated" && e.data["followthrough_complete"] == true));
    actor.tick();
    assert!(!events(&mut rx).iter().any(|e| e.kind == "shot.updated"));
}

#[test]
fn fr_trk_002_fr_trk_004_shot_episodes_end_after_the_post_shot_window() {
    let (mut actor, mut rx) = simulator_actor(&default_target());
    run_simulator(&mut actor, oosst_core::simulator_cycle(2).end_us);
    actor.sync_snapshot();
    let shot_episodes: Vec<_> = actor
        .snapshot
        .episodes
        .iter()
        .filter(|e| e.kind == EpisodeKind::Shot)
        .collect();
    assert_eq!(shot_episodes.len(), 3);
    for (episode, shot) in shot_episodes.iter().zip(&actor.snapshot.shots) {
        assert_eq!(episode.shot_ids, vec![shot.id]);
        assert_eq!(shot.episode_id, Some(episode.id));
        assert_eq!(
            episode.t_end_us,
            shot.t_us + 1_500_000,
            "follow-through recorded"
        );
        assert!(shot.followthrough_complete);
    }
    let sent = events(&mut rx);
    assert!(sent.iter().filter(|e| e.kind == "episode.start").count() >= 3);
    assert!(sent.iter().filter(|e| e.kind == "episode.end").count() >= 3);
    assert_eq!(
        actor.snapshot.aiming_state.map(|s| json!(s)),
        Some(json!("NO_TARGET"))
    );
}

/// FR-SCO-006, FR-CAL-011: a correction and a zero change score the moved
/// shots with the effective projectile, not with the target default.
#[test]
fn fr_sco_006_a_correction_keeps_the_effective_projectile() {
    use oosst_core::{correction::CorrectionScope, AimPosition};
    let (sender, _rx) = broadcast::channel(1024);
    let mut actor = Actor::new(sender);
    let mut session = spec("wide", &default_target(), "simulator");
    session.projectile_mm = Some(5.6);
    actor.new_session(session).expect("session");
    actor.set_manual_clock(0);
    camera_shot(&mut actor, 1_000_000, 9.3).expect("shot");
    assert_eq!(actor.snapshot.shots[0].score_int, 9);
    actor
        .correct_last_shot(None, 8.3, 0.0, CorrectionScope::FromShot)
        .expect("correction");
    assert_eq!(actor.snapshot.shots[0].score_int, 10, "8.3 mm with 5.6 mm");
    let zero = |x_mm: f64| AimPosition { x_mm, y_mm: 0.0 };
    actor
        .change_zero(zero(-1.0), zero(-1.01), CorrectionScope::Session)
        .expect("zero change");
    assert_eq!(actor.snapshot.shots[0].score_int, 10, "8.29 mm with 5.6 mm");
}

/// FR-SCO-009: after a target swap (docs/12 §3.4), a correction scores
/// each shot on the face that it was shot on.
#[test]
fn fr_sco_009_a_correction_after_a_target_swap_uses_the_face_of_each_shot() {
    use super::tests_phase_end::{timed_phases, PRECISION as precision, RAPID as rapid};
    use oosst_core::correction::CorrectionScope;
    let (sender, _rx) = broadcast::channel(1024);
    let mut actor = Actor::new(sender);
    let mut swap = spec("swap", precision, "simulator");
    swap.preset = Some(Box::new(timed_phases(&[precision, rapid])));
    actor.new_session(swap).expect("session");
    actor.set_manual_clock(0);
    camera_shot(&mut actor, 1_000_000, 40.0).expect("precision shot");
    actor.set_manual_clock(4_000_000);
    actor
        .apply_command(oosst_core::session::Command::ConfirmTargetSwap)
        .expect("target change");
    // The precision shot does not give the zero of the rapid fire target.
    let refused = actor.correct_last_shot(None, 0.0, 0.0, CorrectionScope::FromShot);
    assert_eq!(
        refused.expect_err("other target"),
        "No shot on this target to correct"
    );
    camera_shot(&mut actor, 6_000_000, 40.0).expect("rapid shot");
    let before: Vec<_> = actor
        .snapshot
        .shots
        .iter()
        .map(|shot| (shot.target_id.clone(), shot.score_int))
        .collect();
    assert_eq!(before, [(precision.to_owned(), 9), (rapid.to_owned(), 10)]);
    // The stored session has both faces for the History jobs.
    let faces: Vec<_> = actor
        .snapshot
        .faces
        .iter()
        .map(|face| (face.target_id.as_str(), &face.target["id"]))
        .collect();
    assert_eq!(
        faces,
        [(precision, &json!(precision)), (rapid, &json!(rapid))]
    );
    actor
        .correct_last_shot(None, 40.1, 0.0, CorrectionScope::Session)
        .expect("correction");
    let after: Vec<_> = actor.snapshot.shots.iter().map(|s| s.score_int).collect();
    assert_eq!(after, [9, 10]);
}

/// FR-MOD-008: the camera sees a target all the time, also in the break of
/// the target change. The first shot on the new target has an episode of
/// its own, so a correction that starts there keeps the former shots.
#[test]
fn fr_mod_008_the_episode_ends_at_the_target_change() {
    use super::tests_phase_end::{timed_phases, PRECISION, RAPID};
    use oosst_core::correction::CorrectionScope;
    let (sender, _rx) = broadcast::channel(1024);
    let mut actor = Actor::new(sender);
    let mut swap = spec("swap", PRECISION, "simulator");
    swap.preset = Some(Box::new(timed_phases(&[PRECISION, RAPID])));
    actor.new_session(swap).expect("session");
    actor.set_manual_clock(0);
    let aim = |actor: &mut Actor, t_us: i64| {
        actor.set_manual_clock(t_us);
        actor.aim_seq += 1;
        actor.trace_gate.push(40.0, 0.0, t_us, actor.aim_seq);
    };
    let shot = |actor: &mut Actor, t_us: i64| {
        aim(actor, t_us);
        actor.decide_shot(t_us, SoundSource::Camera, camera_aim(40.0, 0.0), true)
    };
    aim(&mut actor, 500_000);
    shot(&mut actor, 1_000_000).expect("precision shot");
    act(&mut actor, "shot.undo").expect("undo");
    aim(&mut actor, 1_100_000);
    aim(&mut actor, 4_000_000);
    actor
        .apply_command(oosst_core::session::Command::ConfirmTargetSwap)
        .expect("target change");
    aim(&mut actor, 4_100_000);
    shot(&mut actor, 5_000_000).expect("rapid shot");
    let starts = |actor: &Actor| -> Vec<_> {
        let shots = actor.snapshot.shots.iter();
        shots.map(|s| (s.episode_start_us, s.x_mm)).collect()
    };
    assert_eq!(starts(&actor), [(500_000, 40.0), (4_100_000, 40.0)]);
    actor
        .correct_last_shot(None, 30.0, 0.0, CorrectionScope::Series)
        .expect("correction");
    assert_eq!(starts(&actor), [(500_000, 40.0), (4_100_000, 30.0)]);
}

/// FR-CAL-011, FR-SES-006 "Changes of a discarded session": no shot moves
/// without its new score, so the totals agree with the shots after the undo.
#[test]
fn fr_cal_011_a_discarded_session_accepts_no_correction_of_its_shots() {
    use oosst_core::{correction::CorrectionScope, AimPosition};
    let (mut actor, _rx) = simulator_actor(&default_target());
    camera_shot(&mut actor, 5_000_000, 12.0).expect("shot");
    act(&mut actor, "session.end").expect("end");
    actor.sync_snapshot();
    assert_eq!(actor.snapshot.actions.shot_edit, Some(true));
    let totals = |actor: &Actor| serde_json::to_value(&actor.snapshot.summary).expect("summary");
    let places = |actor: &Actor| -> Vec<_> {
        let shots = actor.snapshot.shots.iter();
        shots.map(|s| (s.x_mm, s.y_mm, s.score_tenths)).collect()
    };
    let before = (places(&actor), totals(&actor));
    actor
        .action("session.discard", &json!({"confirm": true}))
        .expect("discard");
    actor.sync_snapshot();
    assert_eq!(actor.snapshot.actions.shot_edit, Some(false));
    let zero = |x_mm: f64| AimPosition { x_mm, y_mm: 0.0 };
    for refused in [
        actor.correct_last_shot(None, 2.0, 0.0, CorrectionScope::Session),
        actor.change_zero(zero(0.0), zero(0.5), CorrectionScope::Session),
    ] {
        assert!(refused.expect_err("discarded").contains("shot edit"));
    }
    act(&mut actor, "session.discard.undo").expect("undo");
    actor.sync_snapshot();
    assert_eq!((places(&actor), totals(&actor)), before);
    assert!(actor.snapshot.corrections.is_empty());
    actor
        .correct_last_shot(None, 2.0, 0.0, CorrectionScope::Session)
        .expect("correction of the ended session");
}

/// FR-CAL-011, FR-SES-005: a correction also moves the deleted and the
/// excluded shots and the rejected sounds in its scope, as their traces.
/// The user can restore, include or promote them later.
#[test]
fn fr_cal_011_a_correction_moves_deleted_and_excluded_shots_and_rejected_sounds() {
    use oosst_core::{correction::CorrectionScope, AimPosition};
    let (mut actor, _rx) = simulator_actor(&default_target());
    for number in 1..=3 {
        camera_shot(&mut actor, number * 5_000_000, 12.0).expect("shot");
    }
    let rejected = actor.decide_shot(8_000_000, SoundSource::Camera, camera_aim(12.0, 0.0), false);
    rejected.expect_err("a rejected sound");
    let sound = actor.snapshot.sound_events.last().expect("event").id;
    let id = |index: usize, actor: &Actor| json!({"shot_id": actor.snapshot.shots[index].id});
    let (excluded, deleted) = (id(1, &actor), id(2, &actor));
    actor.action("shot.exclude", &excluded).expect("exclude");
    actor.action("shot.delete", &deleted).expect("delete");
    // A zero change from now on moves nothing recorded, although the
    // deleted shot has a higher number than the last counted shot.
    actor.set_manual_clock(17_000_000);
    let zero = |x_mm: f64| AimPosition { x_mm, y_mm: 0.0 };
    actor
        .change_zero(zero(0.0), zero(0.5), CorrectionScope::FromNow)
        .expect("zero change");
    let places = |actor: &Actor| -> Vec<f64> {
        let shots = actor.snapshot.shots.iter().map(|shot| shot.x_mm);
        shots.collect()
    };
    assert_eq!(places(&actor), [12.0, 12.0, 12.0]);
    assert_eq!(
        actor.snapshot.sound_events.last().expect("event").x_mm,
        Some(12.0)
    );

    actor
        .correct_last_shot(None, 2.0, 0.0, CorrectionScope::Session)
        .expect("correction");
    assert_eq!(places(&actor), [2.0, 2.0, 2.0]);
    let statuses: Vec<_> = actor.snapshot.shots.iter().map(|s| s.status).collect();
    use oosst_core::session::ShotStatus::{Deleted, Excluded, Valid};
    assert_eq!(statuses, [Valid, Excluded, Deleted], "the status stays");
    actor.action("shot.include", &excluded).expect("include");
    actor.action("shot.restore", &deleted).expect("restore");
    actor
        .action("shot.promote", &json!({"sound_event_id": sound}))
        .expect("promote");
    assert_eq!(places(&actor), [2.0; 4]);
    let scores: Vec<_> = actor.snapshot.shots.iter().map(|s| s.score_int).collect();
    assert_eq!(scores, [10; 4]);
    actor.sync_snapshot();
    let summary = actor.snapshot.summary.clone().expect("summary");
    assert_eq!(summary.by_kind[&ShotKind::Practice].total_int, 40);
}

/// FR-SCO-006: without an override the discipline projectile scores the
/// shot. A hit 29 mm from the centre of the 25 m precision target is a 10
/// with 9.65 mm (centre fire) and a 9 with 5.6 mm (R10 = 25 mm).
#[test]
fn fr_sco_006_discipline_projectile_is_used() {
    for (discipline, projectile_mm, score_int) in
        [("25m_center_fire_pistol", 9.65, 10), ("25m_pistol", 5.6, 9)]
    {
        let (events, _) = broadcast::channel(256);
        let mut actor = Actor::new(events);
        actor
            .new_session(NewSessionSpec {
                discipline_id: Some(discipline.into()),
                ..spec("discipline", "issf_25m_precision_pistol", "camera")
            })
            .expect("session");
        assert_eq!(actor.snapshot.discipline_id.as_deref(), Some(discipline));
        assert_eq!(actor.snapshot.projectile_mm, Some(projectile_mm));
        actor.record_camera_shot(29.0, 0.0).expect("shot");
        assert_eq!(actor.snapshot.shots[0].score_int, score_int, "{discipline}");
    }
    let (events, _) = broadcast::channel(256);
    let mut actor = Actor::new(events);
    let unknown = NewSessionSpec {
        discipline_id: Some("unknown".into()),
        ..spec("discipline", "issf_25m_precision_pistol", "camera")
    };
    assert_eq!(
        actor.new_session(unknown).unwrap_err(),
        "Unknown discipline id"
    );
}

/// One camera frame at `index` × 10 ms after the session origin: a valid
/// sample at the target centre, or a sample without a candidate.
fn camera_frame(origin: Instant, index: u64, valid: bool) -> camera::CameraSample {
    let mut sample = camera::valid_test_sample(index, 48.0, 48.0, 20.0);
    if !valid {
        sample.flags =
            oosst_core::vision::flags::REJECTED | oosst_core::vision::flags::REJ_NO_CANDIDATE;
    }
    camera::CameraSample {
        at: origin + Duration::from_millis(index * 10),
        vision_end: None,
        sample,
        aim: valid.then_some(oosst_core::AimPosition {
            x_mm: 0.0,
            y_mm: 0.0,
        }),
        interpolated_join: false,
        provisional: false,
        raw_frame: None,
        unscaled: None,
    }
}

/// FR-TRK-001 (docs/08 §7): rejected camera samples reach the aiming
/// machine with their reject reason. TRACKING becomes HOLD_LOST by frame
/// time, without the stall timeout of the input loop.
#[test]
fn fr_trk_001_rejected_samples_reach_the_aiming_machine() {
    let (sender, mut rx) = broadcast::channel(1 << 12);
    let mut actor = Actor::new(sender);
    actor
        .new_session(spec("camera", &default_target(), "camera"))
        .expect("session");
    let origin = actor.clock_origin.expect("session clock");
    for index in 0..10 {
        actor.camera_sample(camera_frame(origin, index, true));
    }
    actor.sync_snapshot();
    assert_eq!(actor.snapshot.aiming_state, Some(AimingState::Tracking));
    // 10 ms frames: 4 rejected frames stay inside the 40 ms gap break.
    for index in 10..14 {
        actor.camera_sample(camera_frame(origin, index, false));
    }
    actor.sync_snapshot();
    assert_eq!(actor.snapshot.aiming_state, Some(AimingState::Tracking));
    for index in 14..17 {
        actor.camera_sample(camera_frame(origin, index, false));
    }
    actor.sync_snapshot();
    assert_eq!(actor.snapshot.aiming_state, Some(AimingState::HoldLost));
    let diagnostics = actor.diagnostics(0, 0);
    assert_eq!(diagnostics.camera_samples, 17);
    assert_eq!(diagnostics.camera_rejected.get("no_candidate"), Some(&7));
    let sent = events(&mut rx);
    assert_eq!(sent.iter().filter(|e| e.kind == "aim").count(), 10);
    assert_eq!(
        sent.iter().filter(|e| e.kind == "tracking_lost").count(),
        1,
        "the actor reports the loss itself"
    );
    // A later stall report from the input loop does not repeat it.
    actor.tracking_lost();
    assert!(events(&mut rx).iter().all(|e| e.kind != "tracking_lost"));
    // A valid sample returns to TRACKING.
    actor.camera_sample(camera_frame(origin, 17, true));
    actor.sync_snapshot();
    assert_eq!(actor.snapshot.aiming_state, Some(AimingState::Tracking));
}

/// FR-DET-010 (docs/08 §6.3, docs/17 §3.5.1): a camera sample that the
/// tracker joined across a short gap carries `INTERP_JOIN` in the `aim`
/// flags, and the binary record keeps the bit.
#[test]
fn fr_det_010_interpolated_join_is_on_the_wire() {
    use crate::protocol::AimRecord;
    use oosst_core::vision::flags;
    let (sender, mut rx) = broadcast::channel(1 << 12);
    let mut actor = Actor::new(sender);
    actor
        .new_session(spec("camera", &default_target(), "camera"))
        .expect("session");
    let origin = actor.clock_origin.expect("session clock");
    for index in 0..4 {
        actor.camera_sample(camera_frame(origin, index, true));
    }
    actor.camera_sample(camera_frame(origin, 4, false));
    let mut joined = camera_frame(origin, 5, true);
    joined.interpolated_join = true;
    actor.camera_sample(joined);
    let records: Vec<AimRecord> = events(&mut rx)
        .iter()
        .filter(|e| e.kind == "aim")
        .map(|e| AimRecord::from_event(e.t_us, &e.data).expect("aim record"))
        .collect();
    assert_eq!(records.len(), 5);
    let (last, earlier) = records.split_last().expect("records");
    assert_eq!(last.flags & flags::INTERP_JOIN, flags::INTERP_JOIN);
    assert_eq!(last.flags & flags::VALID, flags::VALID);
    assert!(earlier.iter().all(|r| r.flags & flags::INTERP_JOIN == 0));
    assert_eq!(last.conf, 230, "the tracker confidence");
    let mut bytes = Vec::new();
    crate::protocol::encode_aim_batch(1, [0; 16], &records, &mut bytes);
    let batch = crate::protocol::decode_aim_batch(&bytes).expect("batch");
    assert_eq!(batch.records[4].flags, last.flags);
}

/// FR-DET-009 (docs/08 §6.2, docs/17 §3.3): the actor sends a provisional
/// camera sample to the hub at once, marked `provisional`. Only the
/// classified sample feeds the aiming machine and the counts. A confirmed
/// sample is not sent again; a spike is retracted by its seq.
#[test]
fn fr_det_009_only_classified_camera_samples_feed_the_session() {
    use oosst_core::vision::flags;
    let (sender, mut rx) = broadcast::channel(1 << 12);
    let mut actor = Actor::new(sender);
    actor
        .new_session(spec("camera", &default_target(), "camera"))
        .expect("session");
    let origin = actor.clock_origin.expect("session clock");
    let provisional = |index| camera::CameraSample {
        provisional: true,
        ..camera_frame(origin, index, true)
    };
    actor.camera_sample(provisional(0));
    let sent = events(&mut rx);
    let aims: Vec<_> = sent.iter().filter(|e| e.kind == "aim").collect();
    assert_eq!(aims.len(), 1);
    assert_eq!(aims[0].data["provisional"], true);
    assert_eq!(actor.diagnostics(0, 0).camera_samples, 0);
    // The classified copy of sample 0 is not sent again.
    actor.camera_sample(camera_frame(origin, 0, true));
    assert!(events(&mut rx).iter().all(|e| e.kind != "aim"));
    assert_eq!(actor.diagnostics(0, 0).camera_samples, 1);
    // Sample 1 is a spike: the hub gets a retraction of producer seq 1.
    actor.camera_sample(provisional(1));
    let mut spike = camera_frame(origin, 1, false);
    spike.sample.flags = flags::SPIKE | flags::REJECTED;
    actor.camera_sample(spike);
    let sent = events(&mut rx);
    let retract = sent
        .iter()
        .find(|e| e.kind == "aim.retract")
        .expect("aim.retract");
    let t_us = sent.iter().find(|e| e.kind == "aim").expect("aim").t_us;
    assert_eq!(retract.data, json!({"seq": 1, "t_us": t_us}));
    // A classified sample without a provisional copy is sent as before.
    actor.camera_sample(camera_frame(origin, 2, true));
    let sent = events(&mut rx);
    let aim = sent.iter().find(|e| e.kind == "aim").expect("aim");
    assert!(aim.data.get("provisional").is_none());
    assert_eq!(actor.diagnostics(0, 0).camera_samples, 3);
}

/// FR-DET-009 "The last sample before a loss waits one frame": the first
/// frame without an aim point confirms the sample before it, one time.
#[test]
fn fr_det_009_a_frame_without_a_target_confirms_the_sample_before_it() {
    let (sender, mut rx) = broadcast::channel(1 << 12);
    let mut actor = Actor::new(sender);
    actor
        .new_session(spec("camera", &default_target(), "camera"))
        .expect("session");
    let origin = actor.clock_origin.expect("session clock");
    let provisional = |index| camera::CameraSample {
        provisional: true,
        ..camera_frame(origin, index, true)
    };
    let confirmed = |rx: &mut broadcast::Receiver<ServerEvent>| -> Vec<u64> {
        events(rx)
            .iter()
            .filter(|e| e.kind == "aim.confirm")
            .map(|e| e.data["seq"].as_u64().expect("seq"))
            .collect()
    };
    actor.camera_sample(provisional(0));
    actor.camera_sample(camera_frame(origin, 0, true));
    // The next aim message releases sample 0, so no confirmation is sent.
    actor.camera_sample(provisional(1));
    actor.camera_sample(camera_frame(origin, 1, true));
    assert!(confirmed(&mut rx).is_empty());
    actor.camera_sample(camera_frame(origin, 2, false));
    assert_eq!(confirmed(&mut rx), [1]);
    actor.camera_sample(camera_frame(origin, 3, false));
    assert!(confirmed(&mut rx).is_empty());
}

/// FR-NET-005: each camera sample that the actor sends on `aim` adds its
/// frame-to-emission latency to the window of the `perf` channel. A
/// rejected sample is not sent, so it adds no latency.
#[test]
fn fr_net_005_camera_samples_feed_the_aim_latency_window() {
    let (sender, _rx) = broadcast::channel(1 << 12);
    let mut actor = Actor::new(sender);
    actor
        .new_session(spec("camera", &default_target(), "camera"))
        .expect("session");
    assert_eq!(actor.aim_latency.percentiles(Instant::now()), None);
    let origin = actor.clock_origin.expect("session clock");
    for index in 0..10 {
        actor.camera_sample(camera_frame(origin, index, true));
    }
    actor.camera_sample(camera_frame(origin, 10, false));
    let latency = actor
        .aim_latency
        .percentiles(Instant::now())
        .expect("latency");
    assert_eq!(latency.samples, 10);
    assert!(actor.diagnostics(0, 0).aim_latency_ms.is_some());
}

/// NFR-LAT-001 (`shot-work-flat` design D1): a camera sample with a vision
/// end instant adds its three latency stages, and the diagnostics show them.
/// The stages of each sample add up to its aim latency.
#[test]
fn nfr_lat_001_camera_samples_feed_the_aim_latency_stages() {
    let (sender, _rx) = broadcast::channel(1 << 12);
    let mut actor = Actor::new(sender);
    actor
        .new_session(spec("camera", &default_target(), "camera"))
        .expect("session");
    let origin = actor.clock_origin.expect("session clock");
    // Without a vision end: the total only.
    actor.camera_sample(camera_frame(origin, 0, true));
    assert!(actor.diagnostics(0, 0).aim_latency_stages_ms.is_none());
    for index in 1..=10 {
        let mut frame = camera_frame(origin, index, true);
        frame.vision_end = Some(frame.at + Duration::from_millis(4));
        actor.camera_sample(frame);
    }
    let diagnostics = actor.diagnostics(0, 0);
    let stages = diagnostics.aim_latency_stages_ms.expect("stages");
    assert_eq!(diagnostics.aim_latency_ms.expect("latency").samples, 11);
    assert_eq!(
        (
            stages.frame_to_vision.samples,
            stages.vision_to_actor.samples,
            stages.in_actor.samples
        ),
        (10, 10, 10)
    );
    assert!(stages.frame_to_vision.p50 <= 4.0, "{stages:?}");
    let json = serde_json::to_value(&diagnostics).expect("json");
    assert!(
        json["aim_latency_stages_ms"]["in_actor"]["p95"].is_number(),
        "{json}"
    );
}

/// NFR-REL-002: the input view of the input loop has the same session
/// fields as the snapshot of `GET /api/v1/session`, also right after a
/// change, and it does not copy the shots.
#[test]
fn nfr_rel_002_input_view_has_the_snapshot_fields() {
    let (mut actor, _rx) = simulator_actor(&default_target());
    run_simulator(&mut actor, oosst_core::simulator_cycle(1).shot_us + 100_000);
    let view = actor.input_view();
    assert_eq!(view, InputView::from(&actor.rest_snapshot()));
    assert_eq!(view.status, "running");
    assert_eq!(view.input_mode, "simulator");
    assert!(view.session_id.is_some());
    // A change marks the derived views stale; the input view syncs them.
    act(&mut actor, "session.pause").expect("pause");
    assert!(actor.derived_stale);
    let paused = actor.input_view();
    assert_eq!(paused.status, "paused");
    assert_eq!(paused, InputView::from(&actor.rest_snapshot()));
}

/// FR-MET-002: the session actor computes shot metrics with the
/// `metrics.*` values of the session settings.
#[test]
fn fr_met_002_live_session_uses_session_metric_settings() {
    let first = oosst_core::simulator_cycle(0).shot_us;
    let metrics_with = |settings: Option<Settings>| {
        let (mut actor, _rx) = simulator_actor(&default_target());
        if let Some(settings) = settings {
            actor.set_session_settings(settings);
        }
        run_simulator(&mut actor, first + 1_600_000);
        actor.sync_snapshot();
        actor.snapshot.shots[0].metrics.clone().expect("metrics")
    };
    let default = metrics_with(None);
    let mut settings = Settings::default();
    settings.metrics.s2_window_ms = 500;
    settings.metrics.da_mode = oosst_core::settings::DaMode::AapToShot;
    let custom = metrics_with(Some(settings));
    assert_eq!(custom["da_mm"], custom["aap_dev_mm"], "{custom}");
    assert_ne!(default["da_mm"], default["aap_dev_mm"], "{default}");
    assert_ne!(custom["s2_mm_s"], default["s2_mm_s"]);
    assert_eq!(custom["s2_coverage_pct"].as_f64().map(|_| ()), Some(()));
}
