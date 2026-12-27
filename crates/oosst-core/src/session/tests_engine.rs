//! Lifecycle, pause/preview, shot editing, finals, drills and validation.

use super::tests_support::*;
use super::*;
use crate::settings::SessionSettings;

#[test]
fn fr_ses_002_lifecycle_transitions_follow_docs_12_section_2() {
    let mut sim = Sim::new("issf_10m_ap_qualification");
    assert!(matches!(
        sim.try_cmd(S, Command::End),
        Err(SessionError::InvalidTransition { .. })
    ));
    assert!(sim.try_cmd(S, Command::Resume).is_err());
    sim.cmd(S, Command::Start);
    assert!(sim.try_cmd(S, Command::Start).is_err());
    assert!(sim.try_cmd(S, Command::Cancel).is_err());
    sim.cmd(2 * S, Command::Pause);
    assert!(sim.try_cmd(2 * S, Command::Pause).is_err());
    sim.cmd(3 * S, Command::Resume);
    sim.cmd(4 * S, Command::End);
    assert_eq!(sim.state.status, SessionStatus::Ended);
    assert_eq!(
        phase_ends(&sim.log),
        vec![(0, PhaseEndReason::SessionEnded, 4 * S)]
    );
    assert_eq!(
        sim.try_cmd(5 * S, Command::Discard { confirm: false }),
        Err(SessionError::DiscardNotConfirmed)
    );
    let fx = sim.cmd(5 * S, Command::Discard { confirm: true });
    assert!(fx.contains(&Effect::DiscardScheduled {
        delete_at_us: 15 * S
    }));
    sim.cmd(10 * S, Command::UndoDiscard);
    assert_eq!(sim.state.status, SessionStatus::Ended);
    sim.cmd(20 * S, Command::Discard { confirm: true });
    let fx = sim.tick(31 * S);
    assert!(fx.contains(&Effect::DiscardCommitted { t_us: 30 * S }));
    assert_eq!(sim.state.status, SessionStatus::Deleted);
    assert!(sim.try_cmd(32 * S, Command::UndoDiscard).is_err());

    let mut cancelled = Sim::new("issf_10m_ap_qualification");
    cancelled.cmd(S, Command::Cancel);
    assert_eq!(cancelled.state.status, SessionStatus::Cancelled);

    let mut crashed = Sim::new("free_training");
    crashed.cmd(S, Command::Pause);
    crashed.cmd(2 * S, Command::MarkRecovered);
    assert_eq!(crashed.state.status, SessionStatus::Recovered);
    assert_eq!(crashed.state.pauses[0].end_us, Some(2 * S));
}

#[test]
fn fr_ses_001_auto_start_presets_run_at_creation_only_from_session_new() {
    let sim = Sim::new("free_training");
    assert_eq!(sim.state.status, SessionStatus::Running);
    assert_eq!(
        phase_starts(&sim.log),
        vec![(0, StepKind::Phase(PhaseKind::Free), 0)]
    );
    let manual = Sim::new("issf_10m_final");
    assert_eq!(manual.state.status, SessionStatus::Created);
}

#[test]
fn e2e_05_fr_ses_003_pause_stops_timers_and_rejects_shots() {
    let mut sim = Sim::new("issf_10m_ap_qualification");
    sim.cmd(0, Command::Start);
    sim.cmd(10 * S, Command::NextPhase);
    sim.cmd(100 * S, Command::Pause);
    let remaining = timer_view(&sim.state).remaining_us;
    assert_eq!(remaining, Some(4410 * S));
    let fx = sim.shot(150 * S, score(10, 100));
    assert_eq!(rejected(&fx), Some(RejectReason::Paused));
    sim.tick(3700 * S);
    let view = timer_view(&sim.state);
    assert_eq!(
        view.remaining_us, remaining,
        "phase timer frozen while paused"
    );
    assert!(!view.timer_running);
    assert_eq!(view.active_us, 100 * S, "session active time frozen too");
    sim.cmd(3700 * S, Command::Resume);
    sim.tick(8109 * S);
    assert_eq!(sim.state.status, SessionStatus::Running);
    sim.tick(8110 * S);
    assert_eq!(phase_ends(&sim.log)[1], (1, PhaseEndReason::Time, 8110 * S));
    let summary = summary(&sim.state);
    assert_eq!(summary.rejected[&RejectReason::Paused], 1);
    assert_eq!((summary.active_us, summary.paused_us), (4510 * S, 3600 * S));
    assert!(!summary.issf_conform, "paused timed match phase");
    assert_eq!(
        summary.nonconformities,
        vec![NonConformity::PausedTimedMatch { step: 1 }]
    );
}

#[test]
fn fr_ses_003_pause_keeps_timers_running_when_configured() {
    let settings = SessionSettings {
        pause_stops_timer: false,
        ..SessionSettings::default()
    };
    let mut sim = Sim::with_settings("issf_10m_ap_qualification", &settings, "ap");
    sim.cmd(0, Command::Start);
    sim.cmd(10 * S, Command::NextPhase);
    sim.cmd(100 * S, Command::Pause);
    assert_eq!(
        rejected(&sim.shot(200 * S, score(9, 90))),
        Some(RejectReason::Paused)
    );
    sim.tick(4510 * S);
    assert_eq!(phase_ends(&sim.log)[1], (1, PhaseEndReason::Time, 4510 * S));
    assert_eq!(sim.state.status, SessionStatus::Ended);

    // The preset can opt out as well (docs/21 Q-SES-1).
    let mut preset = preset("issf_10m_ap_qualification");
    preset.pause_stops_timer = false;
    let config = SessionConfig {
        created_us: 0,
        target_id: "ap".into(),
        seed: 1,
    };
    let (state, _) = SessionState::new(preset, &SessionSettings::default(), config).expect("ok");
    assert!(!state.rules.pause_stops_timer);
}

#[test]
fn fr_par_008_preview_rejects_shots_but_timers_run() {
    let mut sim = Sim::new("issf_10m_ap_qualification");
    sim.cmd(0, Command::SetPreview { on: true });
    sim.cmd(0, Command::Start);
    assert_eq!(
        rejected(&sim.shot(10 * S, score(9, 90))),
        Some(RejectReason::Preview)
    );
    sim.tick(900 * S);
    assert_eq!(
        phase_ends(&sim.log),
        vec![(0, PhaseEndReason::Time, 900 * S)]
    );
    sim.cmd(901 * S, Command::SetPreview { on: false });
    assert!(created(&sim.shot(902 * S, score(9, 90))).is_some());
    sim.cmd(903 * S, Command::Pause);
    assert!(sim
        .try_cmd(903 * S, Command::SetPreview { on: true })
        .is_err());

    let settings = SessionSettings {
        preview_mode: true,
        ..SessionSettings::default()
    };
    let sim = Sim::with_settings("free_training", &settings, "t");
    assert!(sim.state.preview, "session.preview_mode seeds the toggle");
}

/// Q-SES-3: the preview at the shot time counts, not the preview at the
/// decision or at the promote.
#[test]
fn fr_par_008_the_preview_at_the_shot_time_counts() {
    let mut sim = Sim::new("free_training");
    sim.cmd(2 * S, Command::SetPreview { on: true });
    // A repeated command is no change.
    sim.cmd(3 * S, Command::SetPreview { on: true });
    let before = sim.shot(S, score(9, 90));
    assert!(created(&before).is_some(), "fired before the preview");
    sim.cmd(6 * S, Command::SetPreview { on: false });
    for t in [2 * S, 4 * S, 6 * S - 1] {
        let fx = sim.shot(t, score(9, 90));
        assert_eq!(rejected(&fx), Some(RejectReason::Preview), "{t}");
    }
    assert!(created(&sim.shot(6 * S, score(9, 90))).is_some());

    // Preview from the creation of the session.
    let settings = SessionSettings {
        preview_mode: true,
        ..SessionSettings::default()
    };
    let mut sim = Sim::with_settings("free_training", &settings, "t");
    assert_eq!(sim.state.preview_since(), None);
    sim.cmd(5 * S, Command::SetPreview { on: false });
    let late = sim.shot(4 * S, score(9, 90));
    assert_eq!(rejected(&late), Some(RejectReason::Preview));
    sim.cmd(7 * S, Command::SetPreview { on: true });
    assert_eq!(sim.state.preview_since(), Some(7 * S));
}

/// docs/12 §4: Undo deletes the last valid shot, not an excluded one.
#[test]
fn fr_ses_006_undo_does_not_take_an_excluded_shot() {
    let mut sim = Sim::new("free_training");
    for i in 1..=2 {
        sim.shot(i * S, score(9, 90));
    }
    sim.cmd(3 * S, Command::Exclude { shot_id: ShotId(1) });
    sim.cmd(4 * S, Command::Undo);
    let statuses: Vec<_> = sim.state.shots.iter().map(|s| s.status).collect();
    assert_eq!(statuses, [ShotStatus::Deleted, ShotStatus::Excluded]);
    // The views do not offer an undo that must fail.
    assert!(!sim.state.allows(&Command::Undo));
    assert_eq!(
        sim.try_cmd(5 * S, Command::Undo),
        Err(SessionError::NothingToUndo)
    );
}

#[test]
fn fr_ses_006_undo_restore_delete_renumber_and_audit() {
    let mut sim = Sim::new("free_training");
    for i in 0..12 {
        sim.shot((i + 1) * S, score(9, 90 + i as u16 % 9));
    }
    assert_eq!(sim.state.shots[10].series_index, 2);
    let fx = sim.cmd(20 * S, Command::Delete { shot_id: ShotId(2) });
    assert!(fx.contains(&Effect::Audit {
        action: AuditAction::Delete,
        shot_id: ShotId(2),
        t_us: 20 * S
    }));
    let shots = &sim.state.shots;
    assert_eq!(
        (shots[2].status, shots[2].number),
        (ShotStatus::Deleted, None)
    );
    assert_eq!(shots[3].number, Some(3));
    assert_eq!((shots[10].number, shots[10].series_index), (Some(10), 1));
    assert_eq!(shots[11].series_index, 2);
    sim.cmd(21 * S, Command::Undo);
    assert_eq!(sim.state.shots[11].status, ShotStatus::Deleted);
    assert_eq!(
        sim.try_cmd(
            22 * S,
            Command::Delete {
                shot_id: ShotId(11)
            }
        ),
        Err(SessionError::ShotAlreadyDeleted(ShotId(11)))
    );
    assert_eq!(
        sim.try_cmd(22 * S, Command::Restore { shot_id: ShotId(0) }),
        Err(SessionError::ShotNotDeleted(ShotId(0)))
    );
    assert_eq!(
        sim.try_cmd(
            22 * S,
            Command::Restore {
                shot_id: ShotId(99)
            }
        ),
        Err(SessionError::UnknownShot(ShotId(99)))
    );
    sim.cmd(23 * S, Command::Restore { shot_id: ShotId(2) });
    assert_eq!(sim.state.shots[10].number, Some(11));
    assert_eq!(summary(&sim.state).deleted_shots, 1);
    let practice = totals_by_kind(&sim.state)[&ShotKind::Practice];
    assert_eq!(practice.shots, 11);
}

#[test]
fn fr_ses_005_excluded_status_is_produced() {
    let mut sim = Sim::new("free_training");
    sim.shot(S, score(10, 104));
    sim.shot(2 * S, score(9, 95));
    sim.shot(3 * S, score(8, 85));
    let fx = sim.cmd(4 * S, Command::Exclude { shot_id: ShotId(1) });
    assert!(fx.contains(&Effect::Audit {
        action: AuditAction::Exclude,
        shot_id: ShotId(1),
        t_us: 4 * S
    }));
    // The shot stays in the list with its number but counts 0.
    let excluded = &sim.state.shots[1];
    assert_eq!(excluded.status, ShotStatus::Excluded);
    assert_eq!(excluded.number, Some(2));
    assert_eq!((excluded.counted_int, excluded.counted_tenths), (0, 0));
    assert!(fx
        .iter()
        .any(|e| matches!(e, Effect::ShotUpdated { shot } if shot.status == ShotStatus::Excluded)));
    let practice = totals_by_kind(&sim.state)[&ShotKind::Practice];
    assert_eq!((practice.shots, practice.total_tenths), (2, 189));
    let report = summary(&sim.state);
    assert_eq!(report.excluded_shots, 1);
    assert_eq!(report.series[0].totals.total_tenths, 189);
    assert_eq!(report.ring_counts[&ShotKind::Practice].get(&9), None);
    assert_eq!(
        sim.try_cmd(5 * S, Command::Exclude { shot_id: ShotId(1) }),
        Err(SessionError::ShotAlreadyExcluded(ShotId(1)))
    );
    assert_eq!(
        sim.try_cmd(5 * S, Command::Include { shot_id: ShotId(0) }),
        Err(SessionError::ShotNotExcluded(ShotId(0)))
    );
    // The user can include it again, with a second audit entry.
    let fx = sim.cmd(6 * S, Command::Include { shot_id: ShotId(1) });
    assert!(fx.contains(&Effect::Audit {
        action: AuditAction::Include,
        shot_id: ShotId(1),
        t_us: 6 * S
    }));
    assert_eq!(sim.state.shots[1].status, ShotStatus::Valid);
    assert_eq!(sim.state.shots[1].counted_tenths, 95);
    let practice = totals_by_kind(&sim.state)[&ShotKind::Practice];
    assert_eq!((practice.shots, practice.total_tenths), (3, 284));
    // A deleted shot cannot be excluded; an ended session still accepts it.
    sim.cmd(7 * S, Command::Delete { shot_id: ShotId(2) });
    assert_eq!(
        sim.try_cmd(8 * S, Command::Exclude { shot_id: ShotId(2) }),
        Err(SessionError::ShotAlreadyDeleted(ShotId(2)))
    );
    sim.cmd(9 * S, Command::End);
    sim.cmd(10 * S, Command::Exclude { shot_id: ShotId(0) });
    assert_eq!(summary(&sim.state).by_kind[&ShotKind::Practice].shots, 1);
}

#[test]
fn fr_cal_011_rescore_updates_counted_values_with_an_audit_entry() {
    let mut sim = Sim::new("free_training");
    sim.shot(S, score(0, 0));
    sim.shot(2 * S, score(9, 95));
    let fx = sim.cmd(
        3 * S,
        Command::Rescore {
            shot_id: ShotId(0),
            input: ShotInput {
                score: Some(ShotScore {
                    score_int: 10,
                    score_tenths: 104,
                    inner_ten: true,
                }),
                position_mm: Some([0.5, 0.0]),
            },
        },
    );
    assert!(fx.contains(&Effect::Audit {
        action: AuditAction::Rescore,
        shot_id: ShotId(0),
        t_us: 3 * S
    }));
    let updated = fx.iter().find_map(|effect| match effect {
        Effect::ShotUpdated { shot } if shot.id == ShotId(0) => Some(shot.clone()),
        _ => None,
    });
    let shot = updated.expect("shot.updated for the rescored shot");
    assert_eq!((shot.counted_int, shot.counted_tenths), (10, 104));
    assert_eq!(shot.number, Some(1));
    let practice = totals_by_kind(&sim.state)[&ShotKind::Practice];
    assert_eq!((practice.total_int, practice.total_tenths), (19, 199));
    // A deleted shot stays deleted when rescored.
    sim.cmd(4 * S, Command::Delete { shot_id: ShotId(1) });
    sim.cmd(
        5 * S,
        Command::Rescore {
            shot_id: ShotId(1),
            input: score(10, 100),
        },
    );
    assert_eq!(sim.state.shots[1].status, ShotStatus::Deleted);
    assert_eq!(sim.state.shots[1].counted_tenths, 0);
}

/// FR-SES-005: with the default settings, a session that starts with a free
/// phase starts with sighters. The other sessions do not change.
#[test]
fn fr_ses_005_free_training_starts_with_sighters() {
    let defaults = SessionSettings::default();
    assert!(defaults.start_with_sighters);
    let mut sim = Sim::with_settings("free_training", &defaults, "t");
    assert!(sim.state.sighter);
    assert_eq!(sim.state.current_shot_kind(), Some(ShotKind::Sighter));
    let first = created(&sim.shot(S, score(8, 80))).expect("sighter");
    assert_eq!((first.kind, first.number), (ShotKind::Sighter, Some(1)));
    sim.cmd(2 * S, Command::SetSighter { on: false });
    assert_eq!(sim.state.current_shot_kind(), Some(ShotKind::Practice));
    let second = created(&sim.shot(3 * S, score(9, 90))).expect("practice");
    assert_eq!((second.kind, second.number), (ShotKind::Practice, Some(1)));

    // Other first phases: the switch stays off, the phase gives the kind.
    let zero = Sim::with_settings("quick_zero_then_free", &defaults, "t");
    assert!(!zero.state.sighter);
    assert_eq!(zero.state.current_shot_kind(), Some(ShotKind::Calibration));
    let mut ap = Sim::with_settings("issf_10m_ap_qualification", &defaults, "ap");
    assert!(!ap.state.sighter);
    ap.try_cmd(0, Command::Start).ok();
    assert_eq!(ap.state.current_shot_kind(), Some(ShotKind::Sighter));
    ap.cmd(S, Command::NextPhase);
    assert_eq!(ap.state.current_shot_kind(), Some(ShotKind::Match));
}

/// Q-SES-3: the sighter switch marks the shots that are fired after it.
#[test]
fn fr_ses_005_the_sighter_switch_at_the_shot_time_counts() {
    let mut sim = Sim::new("free_training");
    sim.cmd(2 * S, Command::SetSighter { on: true });
    let kind = |sim: &mut Sim, t| created(&sim.shot(t, score(9, 90))).expect("shot").kind;
    assert_eq!(kind(&mut sim, S), ShotKind::Practice);
    sim.cmd(4 * S, Command::SetSighter { on: false });
    assert_eq!(kind(&mut sim, 3 * S), ShotKind::Sighter);
    assert_eq!(kind(&mut sim, S + 1), ShotKind::Practice);
    assert_eq!(kind(&mut sim, 5 * S), ShotKind::Practice);
}

#[test]
fn fr_ses_005_sighter_toggle_in_free_training_and_kind_change() {
    let mut sim = Sim::new("free_training");
    sim.shot(S, score(9, 90));
    sim.cmd(2 * S, Command::SetSighter { on: true });
    let s = created(&sim.shot(3 * S, score(8, 80))).expect("sighter");
    assert_eq!((s.kind, s.number), (ShotKind::Sighter, Some(1)));
    sim.cmd(4 * S, Command::SetSighter { on: false });
    let p = created(&sim.shot(5 * S, score(10, 100))).expect("practice");
    assert_eq!((p.kind, p.number), (ShotKind::Practice, Some(2)));
    sim.cmd(
        6 * S,
        Command::ChangeKind {
            shot_id: s.id,
            kind: ShotKind::Practice,
        },
    );
    assert_eq!(
        sim.state.shots[2].number,
        Some(3),
        "renumbered after kind change"
    );
    assert!(sim.log.iter().any(|e| matches!(
        e,
        Effect::Audit {
            action: AuditAction::ChangeKind,
            ..
        }
    )));
    let mut ap = Sim::new("issf_10m_ap_qualification");
    ap.cmd(0, Command::Start);
    assert_eq!(
        ap.try_cmd(S, Command::SetSighter { on: true }),
        Err(SessionError::SighterToggleOutsideFree)
    );
}

#[test]
fn fr_mod_001_quick_zero_then_free_ends_calibration_after_five_shots() {
    let mut sim = Sim::new("quick_zero_then_free");
    for i in 0..5 {
        let shot = created(&sim.shot((i + 1) * S, score(9, 90))).expect("calibration");
        assert_eq!(shot.kind, ShotKind::Calibration);
    }
    assert_eq!(
        phase_ends(&sim.log),
        vec![(0, PhaseEndReason::Shots, 5 * S)]
    );
    let shot = created(&sim.shot(6 * S, score(9, 90))).expect("practice");
    assert_eq!((shot.kind, shot.number), (ShotKind::Practice, Some(1)));
    assert_eq!(
        sim.try_cmd(7 * S, Command::Extend { added_us: S }),
        Err(SessionError::NotExtendable)
    );
    sim.cmd(7 * S, Command::NextPhase);
    assert_eq!(sim.state.status, SessionStatus::Ended);
}

#[test]
fn fr_mod_006_issf_10m_final_stages_and_elimination_markers() {
    let mut sim = Sim::new("issf_10m_final");
    sim.cmd(0, Command::Start);
    sim.tick(300 * S);
    assert_eq!(cue_time(&sim.log, "load"), Some(300 * S));
    for i in 0..5 {
        sim.shot((310 + i) * S, score(10, 103));
    }
    sim.tick(555 * S);
    assert_eq!(cue_time(&sim.log, "start"), Some(305 * S));
    assert_eq!(cue_time(&sim.log, "stop"), Some(555 * S));
    let extra = created(&sim.shot(560 * S, score(9, 95))).expect("flagged");
    assert!(extra.out_of_window);
    sim.cmd(561 * S, Command::Undo);
    for i in 0..5 {
        let shot = created(&sim.shot((600 + i) * S, score(10, 104))).expect("stage 2");
        assert_eq!((shot.series_index, shot.out_of_window), (2, false));
    }
    assert_eq!(phase_ends(&sim.log)[1], (1, PhaseEndReason::Shots, 604 * S));
    // Elimination stage: 14 single-shot windows, load 5 s, 50 s, 20 s between.
    for k in 0..14 {
        let open = 604 * S + k * 75 * S + 5 * S;
        sim.tick(open);
        let shot = created(&sim.shot(open + S, score(10, 100))).expect("single");
        assert_eq!(shot.number, Some(11 + k as u32));
        assert_eq!(shot.series_index, 1 + k as u32);
    }
    let markers: Vec<u32> = sim
        .log
        .iter()
        .filter_map(|e| match e {
            Effect::EliminationPoint { after_shot, .. } => Some(*after_shot),
            _ => None,
        })
        .collect();
    assert_eq!(markers, vec![12, 14, 16, 18, 20, 22, 24]);
    assert_eq!(sim.state.status, SessionStatus::Ended);
    let totals = totals_by_kind(&sim.state)[&ShotKind::Match];
    assert_eq!(
        (totals.shots, totals.total_tenths),
        (24, 5 * 103 + 5 * 104 + 1400)
    );
}

#[test]
fn fr_mod_003_final_stage_ends_when_its_window_schedule_completes() {
    let mut sim = Sim::new("issf_10m_final");
    sim.cmd(0, Command::Start);
    sim.tick(840 * S);
    assert_eq!(
        phase_ends(&sim.log)[1],
        (1, PhaseEndReason::ScheduleComplete, 840 * S)
    );
}

#[test]
fn fr_mod_009_hold_drill_rejects_shots_and_cues_every_window_close() {
    let mut sim = Sim::new("drill_hold_no_shot");
    sim.cmd(0, Command::Start);
    sim.tick(5 * S);
    assert_eq!(
        rejected(&sim.shot(5 * S, score(9, 90))),
        Some(RejectReason::PhaseClosed)
    );
    assert_eq!(timer_view(&sim.state).shots_left, None, "no shots to take");
    sim.tick(1000 * S);
    let holds: Vec<i64> = cues(&sim.log)
        .into_iter()
        .filter(|(v, _)| v == "end_of_hold")
        .map(|(_, t)| t)
        .collect();
    let expected: Vec<i64> = (0..10).map(|k| (11 + 21 * k) * S).collect();
    assert_eq!(holds, expected);
    assert_eq!(
        phase_ends(&sim.log),
        vec![(0, PhaseEndReason::ScheduleComplete, 200 * S)]
    );
}

#[test]
fn fr_mod_003_random_durations_are_seeded_recorded_and_in_range() {
    let schedule = |seed: u64| {
        let config = SessionConfig {
            created_us: 0,
            target_id: "t".into(),
            seed,
        };
        let (state, _) = SessionState::new(
            preset("drill_shot_after_beep"),
            &SessionSettings::default(),
            config,
        )
        .expect("valid");
        let (_, fx) = apply(&state, &SessionEvent::new(0, Command::Start)).expect("start");
        fx.into_iter()
            .find_map(|e| match e {
                Effect::ScheduleResolved { schedule, .. } => Some(schedule),
                _ => None,
            })
            .expect("schedule recorded")
    };
    let a = schedule(7);
    assert_eq!(a, schedule(7), "deterministic for a seed");
    assert_ne!(a, schedule(8));
    for slot in &a.slots {
        let wait = slot.open_us - slot.series_start_us;
        assert!((4 * S..=8 * S).contains(&wait), "attention delay {wait}");
        assert_eq!(slot.close_us - slot.open_us, 10 * S);
    }
}

#[test]
fn fr_mod_001_late_shot_decision_is_classified_at_its_shot_time() {
    let mut sim = Sim::new("drill_shot_after_beep");
    sim.cmd(0, Command::Start);
    let slot = sim.state.runs[0].schedule.clone().expect("windows").slots[0].clone();
    sim.tick(slot.close_us + S / 10);
    let shot = created(&sim.shot(slot.close_us - S / 20, score(9, 90))).expect("late");
    assert!(
        !shot.out_of_window,
        "decided after close, fired inside the window"
    );
    assert_eq!(
        sim.try_cmd(slot.close_us, Command::Pause),
        Err(SessionError::TimeWentBackwards {
            now_us: slot.close_us + S / 10,
            t_us: slot.close_us
        })
    );
    assert!(tick(&sim.state, 0).is_err());
}

/// Q-SES-3: the last window of the last phase ends the session. A shot in
/// this window counts when its decision comes after the end.
#[test]
fn fr_mod_001_late_shot_decision_after_the_end_of_the_session_counts() {
    let mut sim = Sim::new("drill_duel_cycles");
    sim.cmd(0, Command::Start);
    let schedule = sim.state.runs[0].schedule.clone().expect("windows");
    let last = schedule.slots.last().expect("slot").clone();
    assert_eq!(last.close_us, schedule.end_us);
    sim.tick(last.close_us + S / 10);
    assert_eq!(sim.state.status, SessionStatus::Ended);
    let (start, end, target) = sim.state.last_closed_phase().expect("closed phase");
    assert_eq!((start, end), (0, last.close_us));
    assert_eq!(sim.state.target_at(end - 1), Some(target));
    assert_eq!(sim.state.target_at(end), None);
    let shot = created(&sim.shot(last.close_us - S / 20, score(9, 90))).expect("late");
    assert!(!shot.out_of_window);
    assert_eq!(shot.window_index, Some(last.series_index));
    assert_eq!(sim.state.status, SessionStatus::Ended);
    assert_eq!(summary(&sim.state).by_kind[&shot.kind].shots, 1);
    // A sound after the end is not a shot.
    assert_eq!(
        rejected(&sim.shot(last.close_us, score(9, 90))),
        Some(RejectReason::NoSession)
    );
}

#[test]
fn fr_mod_004_upcoming_cues_and_skip_and_extend() {
    let mut sim = Sim::new("issf_25m_pistol_precision_stage");
    sim.cmd(0, Command::Start);
    sim.cmd(10 * S, Command::Skip);
    assert_eq!(
        phase_ends(&sim.log),
        vec![(0, PhaseEndReason::Skipped, 10 * S)]
    );
    let upcoming = upcoming_cues(&sim.state, 20 * S);
    assert_eq!(
        upcoming
            .iter()
            .map(|c| (c.value.as_str(), c.t_us))
            .collect::<Vec<_>>(),
        vec![("attention", 30 * S)]
    );
    assert_eq!(
        sim.try_cmd(11 * S, Command::Skip),
        Err(SessionError::NothingToSkip)
    );
    for i in 0..5 {
        sim.shot((40 + i) * S, score(9, 90));
    }
    // Precision stage starts at 44 s; series 1 closes at 44 + 27 + 240 s.
    sim.tick(320 * S);
    sim.cmd(320 * S, Command::Skip);
    let view = timer_view(&sim.state);
    let window = view.window.expect("next window");
    assert_eq!((window.series_index, window.remaining_us), (2, 27 * S));
    assert!(summary(&sim.state)
        .nonconformities
        .contains(&NonConformity::WaitSkipped { step: 2 }));

    let mut ap = Sim::new("issf_10m_ap_qualification");
    ap.cmd(0, Command::Start);
    ap.cmd(S, Command::Extend { added_us: 60 * S });
    ap.tick(900 * S);
    assert!(phase_ends(&ap.log).is_empty(), "extended past 900 s");
    ap.tick(960 * S);
    assert_eq!(cue_time(&ap.log, "thirty_seconds"), Some(930 * S));
    assert_eq!(
        phase_ends(&ap.log),
        vec![(0, PhaseEndReason::Time, 960 * S)]
    );
}

/// All extensions of one phase together are at most the longest duration
/// of a phase. A larger value would overflow the end time of the phase.
#[test]
fn fr_mod_007_the_extensions_of_a_phase_have_a_limit() {
    let mut ap = Sim::new("issf_10m_ap_qualification");
    ap.cmd(0, Command::Start);
    let refused = Err(SessionError::InvalidExtension);
    let extend = |added_us| Command::Extend { added_us };
    assert_eq!(ap.try_cmd(S, extend(i64::MAX)), refused);
    assert_eq!(ap.try_cmd(S, extend(86_400 * S + 1)), refused);
    ap.cmd(S, extend(86_000 * S));
    assert_eq!(ap.try_cmd(S, extend(401 * S)), refused);
    ap.cmd(S, extend(400 * S));
    ap.tick(900 * S);
    assert!(phase_ends(&ap.log).is_empty(), "extended past 900 s");
}

fn invalid(json: &str) -> Vec<String> {
    match Preset::from_json(json) {
        Err(PresetError::Invalid(problems)) => problems.iter().map(|p| p.to_string()).collect(),
        other => panic!("expected semantic errors, got {other:?}"),
    }
}

#[test]
fn fr_mod_005_validation_reports_semantic_problems() {
    let base = |phase: &str| {
        format!(
            r#"{{"schema":"oosst.preset.v1","id":"x","name":"X","discipline":"*",
            "scoring_totals":"integer","phases":[{phase}]}}"#
        )
    };
    let errors = invalid(&base(
        r#"{"kind":"timed_series","label":"t","shot_kind":"match","duration_s":60,
        "max_shots":12,"accept_shots":true,"end_when":["shots"],
        "windows":{"type":"series","count":2,"shots":5,"open_s":0.5,
        "attention_delay_s":{"random":[8,4]}},
        "signals":[{"at":"phase_start","offset_s":-1,"type":"voice","value":"x"}]}"#,
    ));
    let joined = errors.join("\n");
    for needle in [
        "duration_s null",
        "end_when does not contain \"time\"",
        "max_shots 12 exceeds the 10",
        "open_s must be at least 1",
        "attention_delay_s: random range",
        "phase_start signals",
    ] {
        assert!(joined.contains(needle), "missing {needle:?} in {joined}");
    }
    let errors = invalid(&base(
        r#"{"kind":"match","label":"m","accept_shots":true,"end_when":["time","shots"],
        "signals":[{"at":"window_open","offset_s":0,"type":"beep","value":"short"}]}"#,
    ));
    assert_eq!(errors.len(), 4, "{errors:?}");
    assert!(matches!(
        Preset::from_json(r#"{"schema":"oosst.preset.v1"}"#),
        Err(PresetError::Parse(_))
    ));
    let typo = base(
        r#"{"kind":"free","label":"f","shot_kind":"practice","accept_shots":true,
        "end_when":["manual"],"series_sise":10}"#,
    );
    assert!(matches!(
        Preset::from_json(&typo),
        Err(PresetError::Parse(_))
    ));
    let wrong = base(r#"{"kind":"free","label":"f","shot_kind":"practice","accept_shots":true,"end_when":["manual"]}"#)
        .replace("oosst.preset.v1", "oosst.preset.v2")
        .replace(r#""id":"x""#, r#""id":"Bad-Id""#);
    assert_eq!(invalid(&wrong).len(), 2);
    let config = SessionConfig {
        created_us: 0,
        target_id: "t".into(),
        seed: 0,
    };
    let mut broken = preset("free_training");
    broken.phases.clear();
    assert!(matches!(
        SessionState::new(broken, &SessionSettings::default(), config),
        Err(SessionError::InvalidPreset(_))
    ));
}

#[test]
fn fr_cal_010_calibration_shots_are_not_in_series() {
    let mut sim = Sim::new("free_training");
    if sim.state.status == SessionStatus::Created {
        sim.cmd(0, Command::Start);
    }
    created(&sim.shot(S, score(9, 90))).expect("practice");
    sim.cmd(2 * S, Command::EnterCalibration);
    created(&sim.shot(3 * S, score(10, 100))).expect("calibration");
    let summary = summary(&sim.state);
    assert!(
        summary
            .series
            .iter()
            .all(|row| row.kind != ShotKind::Calibration),
        "{:?}",
        summary.series
    );
    assert_eq!(summary.series.len(), 1);
    assert_eq!(summary.series[0].totals.total_int, 9);
}

#[test]
fn fr_cal_007_wizard_enters_a_calibration_phase_and_resumes_free_training() {
    let mut sim = Sim::new("free_training");
    if sim.state.status == SessionStatus::Created {
        sim.cmd(0, Command::Start);
    }
    let practice = created(&sim.shot(S, score(9, 90))).expect("practice");
    assert_eq!(practice.kind, ShotKind::Practice);
    let phases = sim.state.preset.phases.len();
    sim.cmd(2 * S, Command::EnterCalibration);
    // The free phase ends, a calibration phase runs and the free phase
    // follows it.
    assert_eq!(
        phase_ends(&sim.log),
        vec![(0, PhaseEndReason::Manual, 2 * S)]
    );
    assert_eq!(
        phase_starts(&sim.log).last(),
        Some(&(1, StepKind::Phase(PhaseKind::Calibration), 2 * S))
    );
    assert_eq!(sim.state.preset.phases.len(), phases + 1);
    let calibration = created(&sim.shot(3 * S, score(10, 100))).expect("calibration");
    assert_eq!(calibration.kind, ShotKind::Calibration);
    // Calibration shots are not in the practice results.
    let totals = summary(&sim.state).by_kind;
    assert_eq!(totals[&ShotKind::Practice].total_int, 9);
    assert_eq!(totals[&ShotKind::Calibration].shots, 1);
    // A second entry while the calibration phase runs changes nothing.
    assert!(sim.cmd(4 * S, Command::EnterCalibration).is_empty());
    sim.cmd(5 * S, Command::NextPhase);
    assert_eq!(
        phase_starts(&sim.log).last(),
        Some(&(2, StepKind::Phase(PhaseKind::Free), 5 * S))
    );
    let again = created(&sim.shot(6 * S, score(9, 90))).expect("practice");
    assert_eq!(again.kind, ShotKind::Practice);
    // Another calibration phase uses the same phase definition.
    sim.cmd(7 * S, Command::EnterCalibration);
    assert_eq!(sim.state.preset.phases.len(), phases + 1);

    // Match phases do not allow a calibration phase (ISSF rules).
    let mut matched = Sim::new("issf_10m_ap_qualification");
    matched.cmd(0, Command::Start);
    assert_eq!(
        matched.try_cmd(S, Command::EnterCalibration),
        Err(SessionError::CalibrationNotAllowed)
    );
}

#[test]
fn fr_live_005_timer_view_has_the_remaining_shots_of_the_quota() {
    let mut sim = Sim::new("issf_10m_ap_qualification");
    sim.cmd(0, Command::Start);
    sim.shot(5 * S, score(10, 100));
    assert_eq!(timer_view(&sim.state).shots_left, None, "no sighter quota");
    sim.cmd(10 * S, Command::NextPhase);
    assert_eq!(timer_view(&sim.state).shots_left, Some(60));
    sim.shot(20 * S, score(10, 100));
    sim.shot(30 * S, score(9, 90));
    assert_eq!(timer_view(&sim.state).shots_left, Some(58));
}
