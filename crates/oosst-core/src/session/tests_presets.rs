//! M1 acceptance (docs/20): every bundled preset loads and simulates in a
//! pure time-stepped test, with explicit expectations for the ISSF presets.

use super::tests_support::*;
use super::*;
use crate::settings::{OutOfWindowPolicy, SessionSettings};
use std::collections::{BTreeMap, BTreeSet};

/// Drives a session to its end: fires one shot per free window place, one
/// shot per between-window gap, a shot every 5 s in unwindowed phases,
/// confirms target swaps and ends manual-only phases after three shots.
fn simulate(id: &str) -> Sim {
    let mut sim = Sim::new(id);
    let mut t = 0;
    if sim.state.status == SessionStatus::Created {
        assert_eq!(
            rejected(&sim.shot(0, score(9, 95))),
            Some(RejectReason::NoSession)
        );
        t = S;
        sim.cmd(t, Command::Start);
    }
    let dt = S / 10;
    let mut fired_slots: BTreeMap<(usize, usize), u32> = BTreeMap::new();
    let mut fired_gaps: BTreeSet<(usize, u32)> = BTreeSet::new();
    let mut last_free_shot: Option<i64> = None;
    while sim.state.status == SessionStatus::Running && t < 6 * 3600 * S {
        t += dt;
        sim.tick(t);
        if sim.state.status != SessionStatus::Running || sim.state.current_step.is_none() {
            continue;
        }
        let run_index = sim.state.runs.len() - 1;
        let run = sim.state.runs[run_index].clone();
        let Some((_, phase)) = sim.state.step_phase(run.step) else {
            assert_eq!(
                rejected(&sim.shot(t, score(10, 100))),
                Some(RejectReason::PhaseClosed),
                "{id}: shots during a target swap"
            );
            sim.cmd(t, Command::ConfirmTargetSwap);
            continue;
        };
        let phase = phase.clone();
        let elapsed = sim.state.run_elapsed(&run, t);
        if let Some(schedule) = &run.schedule {
            match schedule.open_slot_at(elapsed) {
                Some(k) => {
                    let fired = fired_slots.entry((run_index, k)).or_insert(0);
                    if *fired < schedule.slots[k].capacity {
                        *fired += 1;
                        let shot = created(&sim.shot(t, score(10, 101)))
                            .unwrap_or_else(|| panic!("{id}: in-window shot at {t}"));
                        assert!(!shot.out_of_window, "{id}: in-window shot flagged");
                        assert_eq!(shot.window_index, Some(schedule.slots[k].series_index));
                    }
                }
                None => {
                    if fired_gaps.insert((run_index, schedule.series_at(elapsed))) {
                        let fx = sim.shot(t, score(8, 85));
                        if phase.accept_shots {
                            let shot = created(&fx).expect("flag policy keeps the shot");
                            assert!(shot.out_of_window, "{id}: gap shot must be flagged");
                            assert_eq!(shot.counted_int, 8, "flag counts the real score");
                        } else {
                            assert_eq!(rejected(&fx), Some(RejectReason::PhaseClosed));
                        }
                    }
                }
            }
        } else if phase.accept_shots {
            if last_free_shot.is_none_or(|last| t - last >= 5 * S) {
                last_free_shot = Some(t);
                let shot = created(&sim.shot(t, score(9, 97))).expect("free shot");
                assert!(!shot.out_of_window);
                assert_eq!(Some(shot.kind), phase.shot_kind);
            }
            let manual_only = phase.end_when == [EndCondition::Manual];
            if manual_only && sim.state.quota_count(run_index) >= 3 {
                sim.cmd(t, Command::NextPhase);
            }
        } else if fired_gaps.insert((run_index, 0)) {
            assert_eq!(
                rejected(&sim.shot(t, score(10, 100))),
                Some(RejectReason::PhaseClosed),
                "{id}: dry phase rejects shots"
            );
        }
    }
    assert_eq!(sim.state.status, SessionStatus::Ended, "{id} must end");
    let steps: Vec<usize> = phase_starts(&sim.log).iter().map(|s| s.0).collect();
    assert_eq!(steps, (0..sim.state.plan.len()).collect::<Vec<_>>(), "{id}");
    let ends: Vec<usize> = phase_ends(&sim.log).iter().map(|s| s.0).collect();
    assert_eq!(ends, steps, "{id}: every phase ends once, in order");
    let sum: u32 = sim
        .state
        .shots
        .iter()
        .filter(|s| s.status == ShotStatus::Valid)
        .map(|s| u32::from(s.score.map_or(0, |x| x.score_int)))
        .sum();
    let totals: u32 = totals_by_kind(&sim.state)
        .values()
        .map(|t| t.total_int)
        .sum();
    assert_eq!(totals, sum, "{id}: flag policy totals equal real scores");
    sim
}

#[test]
fn fr_mod_002_every_bundled_preset_loads_and_validates() {
    for (id, json) in PRESETS {
        let preset = Preset::from_json(json).unwrap_or_else(|e| panic!("{id}: {e}"));
        assert_eq!(preset.id, id);
        assert_eq!(preset.schema, PRESET_SCHEMA);
    }
}

/// FR-MOD-005, Q-MOD-10: a random duration refuses an unknown field, as
/// `additionalProperties: false` in `preset.v1.schema.json` does.
#[test]
fn fr_mod_005_random_duration_refuses_an_unknown_field() {
    let json = PRESETS
        .iter()
        .find(|(id, _)| *id == "drill_shot_after_beep")
        .map(|(_, json)| *json)
        .expect("bundled preset");
    let mut document: serde_json::Value = serde_json::from_str(json).expect("json");
    let delay = &mut document["phases"][0]["windows"]["attention_delay_s"];
    assert_eq!(delay["random"], serde_json::json!([4, 8]));
    delay["random_typo"] = serde_json::json!(true);
    let result = Preset::from_json(&document.to_string());
    assert!(matches!(result, Err(PresetError::Parse(_))), "{result:?}");
    Preset::from_json(json).expect("the bundled preset still loads");
}

/// NFR-SEC-003: the preset document of a client gives the same preset as
/// the parse of a stored one, and an error names each refused field.
#[test]
fn nfr_sec_003_a_client_preset_goes_through_the_schema() {
    for (id, json) in PRESETS {
        let stored = Preset::from_json(json).expect("bundled preset");
        let document = serde_json::from_str(json).expect("json");
        let client = Preset::from_client(document).unwrap_or_else(|e| panic!("{id}: {e}"));
        assert_eq!(client, stored, "{id}");
    }
    let mut wrong: serde_json::Value = serde_json::from_str(PRESETS[0].1).expect("json");
    wrong["phases"][0]["kind"] = serde_json::json!("lunch");
    wrong["phases"][0]["bogus"] = serde_json::json!(1);
    let error = Preset::from_client(wrong).expect_err("refused").to_string();
    assert!(error.contains("phases[0].kind"), "{error}");
    assert!(error.contains("phases[0].bogus"), "{error}");
}

/// FR-MOD-005, docs/12 §6: the validator refuses a preset whose schedule
/// is too large to build, and names each field.
#[test]
fn fr_mod_005_counts_and_times_have_limits() {
    let problems = |id: &str, change: &dyn Fn(&mut serde_json::Value)| -> Vec<(String, String)> {
        let json = PRESETS.iter().find(|(name, _)| *name == id).expect("id").1;
        let mut document: serde_json::Value = serde_json::from_str(json).expect("json");
        change(&mut document);
        match Preset::from_json(&document.to_string()) {
            Ok(_) => Vec::new(),
            Err(PresetError::Invalid(problems)) => problems
                .iter()
                .map(|problem| (problem.path(), problem.to_string()))
                .collect(),
            Err(error) => panic!("{error}"),
        }
    };
    let paths = |id: &str, change: &dyn Fn(&mut serde_json::Value)| -> Vec<String> {
        problems(id, change)
            .into_iter()
            .map(|(path, _)| path)
            .collect()
    };
    let drill = "drill_shot_after_beep";
    let window = |field: &'static str, value: serde_json::Value| {
        move |document: &mut serde_json::Value| {
            document["phases"][0]["windows"][field] = value.clone();
        }
    };
    let found = problems(
        drill,
        &window("count", serde_json::json!(4_000_000_000_u32)),
    );
    assert!(
        found
            .iter()
            .any(|(path, message)| path == "phases[0].windows.count"
                && message.ends_with("count must be at most 1000")),
        "{found:?}"
    );
    let huge = serde_json::json!(1e300);
    assert_eq!(
        paths(drill, &window("open_s", huge)),
        ["phases[0].windows.open_s"]
    );
    assert!(paths(drill, &window("between_s", serde_json::json!(86_400))).is_empty());
    // The windows of a duel are the series times the shots of a series.
    let duel = |series: u32, shots: u32| {
        paths("issf_25m_pistol_rapid_stage", &move |document| {
            for phase in document["phases"].as_array_mut().expect("phases") {
                if phase["windows"]["type"] == "duel" {
                    phase["windows"]["series"] = serde_json::json!(series);
                    phase["windows"]["shots_per_series"] = serde_json::json!(shots);
                    phase["max_shots"] = serde_json::Value::Null;
                }
            }
        })
    };
    assert!(duel(200, 5).is_empty());
    assert!(duel(201, 5)
        .iter()
        .all(|path| path.ends_with(".windows.series")));
    assert!(!duel(201, 5).is_empty());
    let phases = paths("free_training", &|document| {
        let phase = document["phases"][0].clone();
        document["phases"] = serde_json::json!(vec![phase; 101]);
    });
    assert_eq!(phases, ["phases"]);
    let signals = paths("free_training", &|document| {
        let signal = serde_json::json!({"at": "phase_start", "offset_s": 0, "type": "beep",
            "value": "short"});
        document["phases"][0]["signals"] = serde_json::json!(vec![signal; 101]);
    });
    assert_eq!(signals, ["phases[0].signals"]);
}

#[test]
fn fr_mod_001_every_bundled_preset_simulates_through_all_phases() {
    for (id, _) in PRESETS {
        let sim = simulate(id);
        let preset = preset(id);
        let windowed = preset.phases.iter().any(|p| p.windows.is_some());
        let accepting = preset
            .phases
            .iter()
            .any(|p| p.windows.is_some() && p.accept_shots);
        let flagged = sim.state.shots.iter().filter(|s| s.out_of_window).count();
        assert_eq!(
            flagged > 0,
            accepting,
            "{id}: out-of-window shots exercised"
        );
        if windowed {
            assert!(
                sim.log
                    .iter()
                    .any(|e| matches!(e, Effect::WindowOpened { .. })),
                "{id}: windows open"
            );
        }
    }
}

#[test]
fn fr_mod_002_discipline_selectors_match() {
    assert!(preset("issf_10m_final").discipline.matches("10m_air_rifle"));
    assert!(!preset("issf_10m_final").discipline.matches("50m_pistol"));
    assert!(preset("free_training").discipline.matches("anything"));
    let full = preset("issf_25m_pistol_full");
    assert!(full.discipline.matches("25m_center_fire_pistol"));
    assert!(!full.discipline.matches("25m_rapid_fire"));
}

#[test]
fn e2e_09_fr_mod_001_issf_10m_ap_qualification_phases_and_time_limits() {
    let mut sim = Sim::new("issf_10m_ap_qualification");
    assert_eq!(sim.state.status, SessionStatus::Created);
    sim.tick(5 * S);
    assert!(
        phase_starts(&sim.log).is_empty(),
        "match presets wait for Start"
    );
    sim.cmd(10 * S, Command::Start);
    let s1 = created(&sim.shot(20 * S, score(9, 93))).expect("sighter");
    let s2 = created(&sim.shot(30 * S, score(10, 101))).expect("sighter");
    assert_eq!(
        (s1.kind, s1.number, s2.number),
        (ShotKind::Sighter, Some(1), Some(2))
    );
    sim.tick(910 * S);
    assert_eq!(
        cue_time(&sim.log, "preparation_and_sighting_begins"),
        Some(10 * S)
    );
    assert_eq!(cue_time(&sim.log, "thirty_seconds"), Some(880 * S));
    assert_eq!(
        phase_ends(&sim.log),
        vec![(0, PhaseEndReason::Time, 910 * S)]
    );
    assert_eq!(
        phase_starts(&sim.log)[1],
        (1, StepKind::Phase(PhaseKind::Match), 910 * S)
    );
    let m1 = created(&sim.shot(920 * S, score(10, 100))).expect("match shot");
    assert_eq!((m1.kind, m1.number), (ShotKind::Match, Some(1)));
    sim.tick(5410 * S);
    assert_eq!(cue_time(&sim.log, "match_begins"), Some(910 * S));
    assert_eq!(cue_time(&sim.log, "ten_minutes"), Some(4810 * S));
    assert_eq!(cue_time(&sim.log, "five_minutes"), Some(5110 * S));
    assert_eq!(phase_ends(&sim.log)[1], (1, PhaseEndReason::Time, 5410 * S));
    assert_eq!(sim.state.status, SessionStatus::Ended);
    assert_eq!(
        rejected(&sim.shot(5411 * S, score(10, 100))),
        Some(RejectReason::NoSession)
    );
}

#[test]
fn fr_ses_007_issf_10m_qualification_60_shots_end_the_match_in_series_of_ten() {
    let mut sim = Sim::new("issf_10m_ap_qualification");
    sim.cmd(0, Command::Start);
    sim.cmd(100 * S, Command::NextPhase);
    for i in 0..60 {
        sim.shot((101 + i) * S, score(9, 95));
    }
    assert_eq!(phase_ends(&sim.log)[1], (1, PhaseEndReason::Shots, 160 * S));
    assert_eq!(sim.state.status, SessionStatus::Ended);
    let shot11 = &sim.state.shots[10];
    assert_eq!((shot11.number, shot11.series_index), (Some(11), 2));
    assert_eq!(shot11.number_in_series, Some(1));
    let rows = series_rows(&sim.state);
    assert_eq!(rows.len(), 6);
    assert!(rows
        .iter()
        .all(|r| r.totals.total_int == 90 && r.totals.shots == 10));
    let totals = totals_by_kind(&sim.state)[&ShotKind::Match];
    assert_eq!((totals.total_int, totals.total_tenths), (540, 5700));
}

#[test]
fn fr_sco_005_issf_10m_ar_qualification_keeps_decimal_totals_in_tenths() {
    let mut sim = Sim::new("issf_10m_ar_qualification");
    assert_eq!(sim.state.preset.scoring_totals, ScoringTotals::Decimal);
    sim.cmd(0, Command::Start);
    sim.shot(S, score(10, 104));
    sim.cmd(2 * S, Command::NextPhase);
    for (i, tenths) in [109_u16, 101, 98].iter().enumerate() {
        sim.shot((3 + i as i64) * S, score((tenths / 10) as u8, *tenths));
    }
    let by_kind = totals_by_kind(&sim.state);
    assert_eq!(by_kind[&ShotKind::Match].total_tenths, 308);
    assert_eq!(by_kind[&ShotKind::Match].total_int, 29);
    assert_eq!(by_kind[&ShotKind::Match].inner_tens, 1);
    assert_eq!(by_kind[&ShotKind::Sighter].total_tenths, 104);
    let phases = phase_totals(&sim.state);
    assert_eq!(phases[1].by_kind[&ShotKind::Match].shots, 3);
}

#[test]
fn fr_mod_001_nfr_acc_005_issf_50m_pistol_match_has_a_90_minute_limit() {
    let mut sim = Sim::new("issf_50m_pistol_qualification");
    sim.cmd(0, Command::Start);
    sim.tick(900 * S + 5400 * S);
    assert_eq!(
        phase_ends(&sim.log),
        vec![
            (0, PhaseEndReason::Time, 900 * S),
            (1, PhaseEndReason::Time, 6300 * S)
        ]
    );
    assert_eq!(sim.state.status, SessionStatus::Ended);
}

/// Precision stage up to the first precision series (sighting filled at 210–214 s).
fn precision_stage(settings: &SessionSettings) -> Sim {
    let mut sim = Sim::with_settings("issf_25m_pistol_precision_stage", settings, "p25");
    sim.cmd(0, Command::Start);
    assert_eq!(
        rejected(&sim.shot(60 * S, score(10, 100))),
        Some(RejectReason::PhaseClosed)
    );
    sim.tick(180 * S);
    assert_eq!(
        phase_ends(&sim.log),
        vec![(0, PhaseEndReason::Time, 180 * S)]
    );
    let early = created(&sim.shot(190 * S, score(7, 75))).expect("flag policy");
    assert!(early.out_of_window);
    for i in 0..5 {
        sim.shot((210 + i) * S, score(10, 100));
    }
    assert_eq!(phase_ends(&sim.log)[1], (1, PhaseEndReason::Shots, 214 * S));
    sim
}

#[test]
fn e2e_09_fr_mod_003_issf_25m_precision_series_windows_and_flag_policy() {
    let mut sim = precision_stage(&SessionSettings::default());
    assert_eq!(cue_time(&sim.log, "attention"), Some(200 * S));
    // Six shots in a five-shot window: the sixth is an extra (out of window).
    for i in 0..6 {
        sim.shot((250 + i) * S, score(9, 90));
    }
    let opens: Vec<i64> = sim
        .log
        .iter()
        .filter_map(|e| match e {
            Effect::WindowOpened { t_us, .. } => Some(*t_us),
            _ => None,
        })
        .collect();
    assert_eq!(opens, vec![207 * S, 241 * S]);
    let match_shots: Vec<&Shot> = sim
        .state
        .shots
        .iter()
        .filter(|s| s.kind == ShotKind::Match)
        .collect();
    assert_eq!(match_shots.len(), 6);
    assert!(match_shots[..5].iter().all(|s| !s.out_of_window));
    assert!(match_shots[5].out_of_window);
    assert_eq!(match_shots[5].counted_int, 9);
    assert!(match_shots.iter().all(|s| s.series_index == 1));
    // Extras are ranked in time order: deleting an in-window shot promotes
    // the extra, restoring it demotes the extra again (FR-SES-006).
    let second = match_shots[1].id;
    let extra = match_shots[5].id;
    sim.cmd(256 * S, Command::Delete { shot_id: second });
    assert!(!sim.state.shots[extra.0 as usize].out_of_window);
    sim.cmd(257 * S, Command::Restore { shot_id: second });
    assert!(sim.state.shots[extra.0 as usize].out_of_window);
    sim.tick(481 * S);
    let closed = sim.log.iter().any(
        |e| matches!(e, Effect::WindowClosed { series_index: 1, t_us, .. } if *t_us == 481 * S),
    );
    assert!(closed, "series 1 closes after 240 s");
    let late = created(&sim.shot(500 * S, score(10, 100))).expect("flagged");
    assert!(late.out_of_window);
    assert_eq!(late.series_index, 1);
    sim.tick(541 * S);
    let s2 = sim.log.iter().any(
        |e| matches!(e, Effect::SeriesStarted { series_index: 2, t_us, .. } if *t_us == 541 * S),
    );
    assert!(s2, "series 2 starts after the 60 s break");
    assert_eq!(summary(&sim.state).out_of_window_shots, 3);
}

#[test]
fn e2e_09_fr_mod_003_zero_policy_counts_out_of_window_shots_as_zero() {
    let settings = SessionSettings {
        out_of_window_policy: Some(OutOfWindowPolicy::Zero),
        ..SessionSettings::default()
    };
    let mut sim = precision_stage(&settings);
    let early = &sim.state.shots[0];
    assert_eq!(
        (early.out_of_window, early.status),
        (true, ShotStatus::Valid)
    );
    assert_eq!((early.counted_int, early.counted_tenths), (0, 0));
    assert_eq!(
        early.score.map(|s| s.score_int),
        Some(7),
        "real score is kept"
    );
    let late = created(&sim.shot(500 * S, score(10, 100))).expect("zeroed shot");
    assert_eq!(late.counted_int, 0);
    let sighters = totals_by_kind(&sim.state)[&ShotKind::Sighter];
    assert_eq!(
        (sighters.shots, sighters.total_int, sighters.out_of_window),
        (6, 50, 1)
    );
}

#[test]
fn fr_data_007_recompute_keeps_policy_zeroing_and_matches_the_engine_summary() {
    let settings = SessionSettings {
        out_of_window_policy: Some(OutOfWindowPolicy::Zero),
        ..SessionSettings::default()
    };
    let mut sim = precision_stage(&settings);
    sim.shot(500 * S, score(10, 100));
    let stored = summary(&sim.state);
    // The same scores give the engine summary again.
    let mut shots = sim.state.shots.clone();
    for shot in &mut shots {
        let same = shot.score.expect("scored");
        shot.rescore(same);
    }
    assert_eq!(shots, sim.state.shots);
    assert_eq!(resummarize(&stored, &shots), stored);
    // A new score changes totals but keeps the zero-policy decision.
    for shot in &mut shots {
        shot.rescore(ShotScore {
            score_int: 9,
            score_tenths: 95,
            inner_ten: false,
        });
    }
    let zeroed = &shots[0];
    assert!(zeroed.out_of_window);
    assert_eq!((zeroed.counted_int, zeroed.counted_tenths), (0, 0));
    let again = resummarize(&stored, &shots);
    let sighters = again.by_kind[&ShotKind::Sighter];
    let counted = shots
        .iter()
        .filter(|s| s.kind == ShotKind::Sighter && s.status == ShotStatus::Valid)
        .map(|s| s.counted_int)
        .sum::<u32>();
    assert_eq!(sighters.total_int, counted);
    assert_eq!(again.rejected, stored.rejected);
    assert_eq!(again.active_us, stored.active_us);
    assert_eq!(again.ring_counts[&ShotKind::Sighter][&9], sighters.shots);
}

#[test]
fn fr_mod_003_reject_policy_creates_no_shot() {
    let settings = SessionSettings {
        out_of_window_policy: Some(OutOfWindowPolicy::Reject),
        ..SessionSettings::default()
    };
    let mut sim = Sim::with_settings("issf_25m_pistol_precision_stage", &settings, "p25");
    sim.cmd(0, Command::Start);
    sim.tick(180 * S);
    let fx = sim.shot(190 * S, score(7, 75));
    assert_eq!(rejected(&fx), Some(RejectReason::OutOfWindow));
    assert!(created(&fx).is_none());
    assert_eq!(summary(&sim.state).rejected[&RejectReason::OutOfWindow], 1);
    for i in 0..5 {
        sim.shot((210 + i) * S, score(10, 100));
    }
    for i in 0..5 {
        sim.shot((250 + i) * S, score(9, 90));
    }
    let deleted = sim.state.shots[6].id;
    sim.cmd(256 * S, Command::Delete { shot_id: deleted });
    assert!(
        !created(&sim.shot(257 * S, score(9, 90)))
            .expect("refill")
            .out_of_window
    );
    assert_eq!(
        sim.try_cmd(258 * S, Command::Restore { shot_id: deleted }),
        Err(SessionError::WindowFull(deleted))
    );
}

#[test]
fn fr_mod_003_issf_25m_rapid_stage_duel_one_shot_per_visible_window() {
    let mut sim = Sim::new("issf_25m_pistol_rapid_stage");
    assert_eq!(sim.state.current_target_id, "issf_25m_rapid_fire_pistol");
    sim.cmd(0, Command::Start);
    sim.tick(180 * S);
    let first = created(&sim.shot(215 * S, score(10, 100))).expect("visible");
    assert!(!first.out_of_window);
    assert_eq!(first.target_id, "issf_25m_rapid_fire_pistol");
    let second = created(&sim.shot(215 * S + S / 2, score(9, 90))).expect("flag");
    assert!(second.out_of_window, "second shot in one visible window");
    let hidden = created(&sim.shot(220 * S, score(9, 90))).expect("flag");
    assert!(hidden.out_of_window, "shot while the target is turned away");
    for t in [225, 235, 245] {
        assert!(
            !created(&sim.shot(t * S, score(10, 100)))
                .expect("in")
                .out_of_window
        );
    }
    assert_eq!(sim.state.current_step, Some(1));
    sim.shot(255 * S, score(10, 100));
    assert_eq!(phase_ends(&sim.log)[1], (1, PhaseEndReason::Shots, 255 * S));
    let lights: Vec<(String, i64)> = sim
        .log
        .iter()
        .filter_map(|e| match e {
            Effect::Cue {
                signal_type: SignalType::Light,
                value,
                t_us,
                step: 1,
                ..
            } => Some((value.clone(), *t_us)),
            _ => None,
        })
        .take(4)
        .collect();
    assert_eq!(
        lights,
        vec![
            ("red".into(), 207 * S),
            ("green".into(), 214 * S),
            ("red".into(), 217 * S),
            ("green".into(), 224 * S)
        ]
    );
    // Duel stage: 6 series × 5 visible windows of capacity 1.
    let schedule = sim.state.runs[2].schedule.clone().expect("duel schedule");
    assert_eq!(schedule.slots.len(), 30);
    assert!(schedule
        .slots
        .iter()
        .all(|s| s.capacity == 1 && s.close_us - s.open_us == 3 * S));
    assert_eq!(
        schedule.slots[1].open_us - schedule.slots[0].close_us,
        7 * S
    );
}

#[test]
fn e2e_09_fr_mod_008_issf_25m_full_inserts_a_target_swap_break() {
    let mut sim = Sim::with_settings(
        "issf_25m_pistol_full",
        &SessionSettings::default(),
        "issf_25m_precision_pistol",
    );
    assert_eq!(sim.state.plan.len(), 7);
    assert!(matches!(
        &sim.state.plan[3],
        PlanStep::TargetSwap { from, to }
            if from == "issf_25m_precision_pistol" && to == "issf_25m_rapid_fire_pistol"
    ));
    sim.cmd(0, Command::Start);
    // Fill every window of sighting and precision with in-window shots.
    let mut t = 0;
    while sim.state.current_step != Some(3) {
        t += S / 2;
        sim.tick(t);
        let Some(run) = sim.state.current_run().cloned() else {
            break;
        };
        let elapsed = sim.state.run_elapsed(&run, t);
        if let Some(k) = run.schedule.as_ref().and_then(|s| s.open_slot_at(elapsed)) {
            if run.schedule.as_ref().is_some_and(|s| {
                let used = sim
                    .state
                    .shots
                    .iter()
                    .filter(|x| x.slot == Some(k) && x.run == sim.state.runs.len() - 1)
                    .count() as u32;
                used < s.slots[k].capacity
            }) {
                sim.shot(t, score(9, 92));
            }
        }
    }
    let swap_start = phase_starts(&sim.log)[3];
    assert_eq!(swap_start.1, StepKind::TargetSwap);
    assert!(sim.log.iter().any(|e| matches!(e,
        Effect::TargetSwapRequired { to, .. } if to == "issf_25m_rapid_fire_pistol")));
    assert_eq!(cue_time(&sim.log, "change_target"), Some(swap_start.2));
    assert_eq!(
        rejected(&sim.shot(t + S, score(10, 100))),
        Some(RejectReason::PhaseClosed)
    );
    sim.tick(t + 3600 * S);
    assert_eq!(
        sim.state.current_step,
        Some(3),
        "the swap waits for the shooter"
    );
    sim.cmd(t + 3600 * S, Command::ConfirmTargetSwap);
    assert_eq!(sim.state.current_step, Some(4));
    assert_eq!(sim.state.current_target_id, "issf_25m_rapid_fire_pistol");
    let precision_shots = sim.state.shots.len();
    assert_eq!(precision_shots, 35);
    assert!(sim
        .state
        .shots
        .iter()
        .all(|s| s.target_id == "issf_25m_precision_pistol"));
    // Rapid sighting: first visible window opens 180 + 27 + 7 s after the swap.
    let rapid = t + 3600 * S + (180 + 34) * S;
    sim.tick(rapid);
    let shot = created(&sim.shot(rapid + S, score(10, 100))).expect("rapid sighter");
    assert_eq!(shot.target_id, "issf_25m_rapid_fire_pistol");
    assert!(!shot.out_of_window);
}

#[test]
fn fr_mod_003_issf_25m_standard_and_rapid_fire_window_lengths() {
    for (id, expected) in [
        ("issf_25m_standard_pistol", vec![150, 150, 20, 10]),
        ("issf_25m_rapid_fire_single_target", vec![8, 8, 6, 4]),
    ] {
        let sim = simulate(id);
        let lengths: Vec<i64> = sim
            .log
            .iter()
            .filter_map(|e| match e {
                Effect::ScheduleResolved { schedule, .. } => {
                    Some((schedule.slots[0].close_us - schedule.slots[0].open_us) / S)
                }
                _ => None,
            })
            .take(4)
            .collect();
        assert_eq!(lengths, expected, "{id}");
    }
    let rf = preset("issf_25m_rapid_fire_single_target");
    let quota: u32 = rf.phases.iter().filter_map(Phase::quota).sum();
    assert_eq!(quota, 2 * (5 + 30));
}

/// `(type, value, implicit, t_us)` of each cue of `step` in the log.
fn step_cues(log: &[Effect], wanted: usize) -> Vec<(SignalType, String, bool, i64)> {
    log.iter()
        .filter_map(|e| match e {
            Effect::Cue {
                step,
                signal_type,
                value,
                implicit,
                t_us,
            } if *step == wanted => Some((*signal_type, value.clone(), *implicit, *t_us)),
            _ => None,
        })
        .collect()
}

#[test]
fn fr_mod_009_series_window_emits_the_implicit_cues() {
    // The windowed phases list no signals: the window type gives the cues.
    let bundled = preset("issf_25m_pistol_precision_stage");
    assert!(bundled
        .phases
        .iter()
        .filter(|p| p.windows.is_some())
        .all(|p| p.signals.is_empty()));
    let mut sim = Sim::with_settings(
        "issf_25m_pistol_precision_stage",
        &SessionSettings::default(),
        "p25",
    );
    sim.cmd(0, Command::Start);
    sim.tick(780 * S);
    let cue = |t: SignalType, v: &str, at: i64| (t, v.to_owned(), true, at * S);
    // Sighting series (step 1), no shots: start 180 s, ready_s 20,
    // attention_delay_s 7, open_s 240 (docs/12 §3.2).
    assert_eq!(
        step_cues(&sim.log, 1),
        vec![
            cue(SignalType::Voice, "ready", 180),
            cue(SignalType::Voice, "attention", 200),
            cue(SignalType::Light, "green", 207),
            cue(SignalType::Beep, "short", 207),
            cue(SignalType::Light, "red", 447),
        ]
    );
    // The window schedule ends the sighting phase. The first precision
    // series (step 2) starts at once, and the second series 60 s after the
    // close of the first.
    assert_eq!(
        phase_ends(&sim.log)[1],
        (1, PhaseEndReason::ScheduleComplete, 447 * S)
    );
    assert_eq!(
        step_cues(&sim.log, 2),
        vec![
            cue(SignalType::Voice, "ready", 447),
            cue(SignalType::Voice, "attention", 467),
            cue(SignalType::Light, "green", 474),
            cue(SignalType::Beep, "short", 474),
            cue(SignalType::Light, "red", 714),
            cue(SignalType::Voice, "ready", 774),
        ]
    );
}

/// The air pistol match with 60 shots, of which shot 59 was deleted before
/// the last two shots. Gives the id of the deleted shot.
fn match_with_a_deleted_shot(settings: &SessionSettings) -> (Sim, ShotId) {
    let mut sim = Sim::with_settings("issf_10m_ap_qualification", settings, "ap");
    sim.cmd(0, Command::Start);
    sim.tick(900 * S);
    for i in 1..=59 {
        sim.shot((900 + i) * S, score(9, 90));
    }
    let deleted = sim.state.shots.last().expect("shot 59").id;
    sim.cmd(960 * S, Command::Delete { shot_id: deleted });
    for i in 1..=2 {
        sim.shot((960 + i) * S, score(9, 90));
    }
    assert_eq!(sim.state.status, SessionStatus::Ended, "60 shots");
    (sim, deleted)
}

/// Q-MOD-4: a restore into a full phase without windows gives an extra
/// shot, as a late shot does.
#[test]
fn fr_mod_009_restore_into_a_full_match_gives_an_extra_shot() {
    let (mut sim, deleted) = match_with_a_deleted_shot(&SessionSettings::default());
    let extra = |sim: &Sim| -> Vec<Option<u32>> {
        let extra = sim.state.shots.iter().filter(|s| s.out_of_window);
        extra.map(|s| s.number).collect()
    };
    assert_eq!(extra(&sim), []);
    sim.cmd(970 * S, Command::Restore { shot_id: deleted });
    assert_eq!(extra(&sim), [Some(61)], "the last shot in time order");
    sim.cmd(971 * S, Command::Delete { shot_id: deleted });
    assert_eq!(extra(&sim), []);

    let settings = SessionSettings {
        out_of_window_policy: Some(OutOfWindowPolicy::Reject),
        ..SessionSettings::default()
    };
    let (mut sim, deleted) = match_with_a_deleted_shot(&settings);
    assert_eq!(
        sim.try_cmd(970 * S, Command::Restore { shot_id: deleted }),
        Err(SessionError::WindowFull(deleted))
    );
}

#[test]
fn fr_mod_009_extra_shot_does_not_fill_the_phase_quota() {
    let mut sim = precision_stage(&SessionSettings::default());
    let run = sim.state.runs.len() - 1;
    // Six shots in the first five-shot window (open 241 s to 481 s).
    for i in 0..6 {
        sim.shot((250 + i) * S, score(9, 90));
    }
    let extra = sim.state.shots.last().expect("extra shot");
    assert_eq!(
        (extra.out_of_window, extra.status),
        (true, ShotStatus::Valid)
    );
    assert_eq!(sim.state.quota_count(run), 5);
    assert_eq!(timer_view(&sim.state).shots_left, Some(25));
    // Series k opens 327 s after series k − 1 (240 s open, 60 s between,
    // ready_s 20, attention_delay_s 7). If the extra shot counted, the
    // 29th window shot would fill the 30-shot quota.
    let mut last = 0;
    for k in 1..6 {
        let open = (241 + 327 * k) * S;
        for i in 0..5 {
            assert_eq!(sim.state.current_step, Some(2), "series {k} shot {i}");
            last = open + (i + 1) * S;
            assert!(
                !created(&sim.shot(last, score(10, 100)))
                    .expect("window shot")
                    .out_of_window
            );
        }
    }
    assert_eq!(sim.state.quota_count(run), 30);
    assert_eq!(
        phase_ends(&sim.log).last(),
        Some(&(2, PhaseEndReason::Shots, last))
    );
}

/// FR-SES-007: a window is one series, so its shot count is the size of a
/// full series. The `series_size` of the phase only groups the other phases.
#[test]
fn fr_ses_007_a_full_series_of_a_window_has_the_shots_of_the_window() {
    let final_10m = preset("issf_10m_final");
    let sizes = |label_index: usize, windows: std::ops::RangeInclusive<u32>| -> Vec<Option<u32>> {
        windows
            .map(|index| final_10m.phases[label_index].full_series(Some(index)))
            .collect()
    };
    let windowed: Vec<usize> = (0..final_10m.phases.len())
        .filter(|&i| final_10m.phases[i].windows.is_some())
        .collect();
    let [stage, elimination] = windowed[..] else {
        panic!("two windowed phases: {windowed:?}");
    };
    assert_eq!(sizes(stage, 1..=3), [Some(5), Some(5), None]);
    assert_eq!(sizes(elimination, 1..=2), [Some(1), Some(1)]);
    let beep = &preset("drill_shot_after_beep").phases[0];
    assert_eq!(beep.full_series(Some(1)), Some(1));
    let hold = &preset("drill_hold_no_shot").phases[0];
    assert_eq!(hold.full_series(Some(1)), None, "a hold has no shots");
    let qualification = preset("issf_10m_ap_qualification");
    let last = qualification.phases.last().expect("match phase");
    assert_eq!(last.full_series(None), Some(10));
}

/// The windows of the bundled presets that take their shots without a
/// target exit (FR-TRK-006): the preset and the open time in s.
#[test]
fn fr_trk_006_rapid_windows_of_the_bundled_presets() {
    let mut found = BTreeSet::new();
    for (id, _) in PRESETS {
        let mut sim = Sim::new(id);
        if sim.state.status == SessionStatus::Created {
            sim.cmd(0, Command::Start);
        }
        for second in 1..7_200 {
            let t = second * S;
            sim.tick(t);
            if let Some(window) = sim.state.rapid_window(t, 10 * S) {
                assert_eq!(window.shots_left, 5, "{id}");
                assert_eq!(sim.state.rapid_window(t, 0), None, "{id}");
                let open = sim.state.rapid_window(t - S, 10 * S).is_none();
                if open {
                    found.insert((id, (window.end_us - t) / S));
                }
            }
        }
    }
    assert_eq!(
        found.into_iter().collect::<Vec<_>>(),
        [
            ("issf_25m_rapid_fire_single_target", 4),
            ("issf_25m_rapid_fire_single_target", 6),
            ("issf_25m_rapid_fire_single_target", 8),
            ("issf_25m_standard_pistol", 10),
            ("issf_25m_standard_pistol", 20),
        ]
    );
}

#[test]
fn fr_trk_006_a_rapid_window_counts_its_shots() {
    let mut sim = Sim::new("issf_25m_rapid_fire_single_target");
    sim.cmd(0, Command::Start);
    // The sighting series: preparation 180 s, 20 s and 7 s of signals.
    sim.tick(208 * S);
    for left in (2..=5).rev() {
        let t = (213 - i64::from(left)) * S;
        let window = sim.state.rapid_window(t, 10 * S).expect("window");
        assert_eq!((window.end_us, window.shots_left), (215 * S, left));
        sim.shot(t, score(10, 100));
    }
    sim.cmd(212 * S, Command::Delete { shot_id: ShotId(0) });
    let left = sim.state.rapid_window(212 * S, 10 * S);
    assert_eq!(left.map(|window| window.shots_left), Some(2));
}
