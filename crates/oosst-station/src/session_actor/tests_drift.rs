//! Live-fire A/V drift monitor in the session (FR-SHOT-014, docs/09 §6.4).

use super::drift::AV_DRIFT;
use super::tests::spec;
use super::*;
use crate::session_api::default_target;
use oosst_core::audio::{FireMode, Label};

/// Session time of shot `k`, µs.
fn shot_us(k: i64) -> i64 {
    (k + 1) * 6_000_000
}

/// One audio shot `k` with 100 fps samples, through the shot decision and
/// the end of the post-shot window. The recoil starts `recoil_us` after
/// the shot sound on the camera clock and moves the aim by 5 mm per ms.
/// The target leaves the frame after 60 mm.
fn live_shot(actor: &mut Actor, k: i64, recoil_us: i64, fire_mode: FireMode, av_offset_us: i64) {
    let origin = actor.clock_origin.expect("session clock");
    let t_us = shot_us(k);
    // The user chose a shot delay of 3 ms. It is not a part of the drift.
    let (sound_us, delay_us) = (t_us - 3_000, 3_000);
    let phase_us = k * 1_000 + 500;
    let push = |actor: &mut Actor, from: i64, to: i64| {
        for t in (from..to).map(|n| t_us + n * 10_000 + phase_us) {
            let moved = (t - sound_us - recoil_us).max(0) as f64 / 1000.0 * 5.0;
            if moved < 60.0 {
                actor.aim_seq += 1;
                let seq = actor.aim_seq;
                actor.trace_gate.push(0.1 * (seq % 3) as f64, moved, t, seq);
            }
        }
    };
    actor.trace_gate.end_episode();
    actor.aim_seq += 1;
    let seq = actor.aim_seq;
    actor.trace_gate.push(1000.0, 0.0, t_us - 4_000_000, seq);
    push(actor, -100, 1);
    actor.clock_us = t_us + 10_000;
    actor.pending_audio = Some(AudioMeta {
        onset_at: origin + Duration::from_micros((sound_us - av_offset_us) as u64),
        av_offset_us,
        fire_mode: Some(fire_mode),
        label: Some(Label {
            kind: fire_mode.fire_kind(),
            similarity_dry: None,
            similarity_live: None,
        }),
        ..super::tests_storage::meta(k as u64)
    });
    assert_eq!(sound_us + delay_us, t_us);
    let aim = super::tests::camera_aim(0.0, 0.0);
    actor
        .decide_shot(t_us, view::SoundSource::Audio, aim, true)
        .unwrap_or_else(|error| panic!("shot {k}: {error}"));
    push(actor, 1, 150);
    actor.complete_followthrough_at_end();
}

fn session(shots: i64, recoil_us: i64, fire_mode: FireMode) -> Snapshot {
    let (events, _receiver) = broadcast::channel(4096);
    let mut actor = Actor::new(events);
    actor
        .new_session(spec("drift", &default_target(), "camera"))
        .expect("session");
    for k in 0..shots {
        live_shot(&mut actor, k, recoil_us, fire_mode, 14_000);
    }
    actor.snapshot.clone()
}

/// The median of 10 live shots is 22 ms: the session has one warning, also
/// after more shots.
#[test]
fn fr_shot_014_live_shots_with_a_wrong_offset_give_one_suggestion() {
    assert!(session(9, 22_000, FireMode::Air).warnings.is_empty());
    let snapshot = session(13, 22_000, FireMode::Air);
    let [warning] = &snapshot.warnings[..] else {
        panic!("one warning: {:?}", snapshot.warnings);
    };
    assert_eq!(warning.code, AV_DRIFT);
    let delay_us = warning.delay_us.expect("median");
    assert!((delay_us - 22_000).abs() <= 1_500, "{delay_us}");
    // The offset is too large: the recoil starts before the sound.
    let snapshot = session(10, -9_000, FireMode::Cartridge);
    let delay_us = snapshot.warnings[0].delay_us.expect("median");
    assert!((delay_us + 9_000).abs() <= 1_500, "{delay_us}");
}

#[test]
fn fr_shot_014_a_correct_offset_and_dry_shots_give_no_suggestion() {
    assert!(session(12, 5_000, FireMode::Air).warnings.is_empty());
    assert!(session(12, 22_000, FireMode::Dry).warnings.is_empty());
}
