//! Acceptance tests AT-SHOT-01…05 (docs/09 §11) and the synthetic audio
//! corpora (docs/19 §2.4, NFR-ACC-006): every scenario runs the full streaming pipeline
//! (onset detector → features → gates) at 44.1 and 48 kHz and checks the
//! expected decision of every candidate.

use super::dsp::HighPass;
use super::fingerprint::Fingerprint;
use super::gates::{
    evaluate, AcceptedHistory, AimingContext, FireMode, GateDecision, GateInputs, GateParams,
    RejectReason, SessionGate,
};
use super::onset::{Candidate, OnsetConfig, OnsetDetector};
use super::synth;
use crate::settings::{AudioPreset, Settings};

const RATES: [u32; 2] = [44_100, 48_000];

fn candidates(settings: &Settings, rate: u32, signal: &[f32]) -> Vec<Candidate> {
    let mut detector =
        OnsetDetector::new(OnsetConfig::from_settings(&settings.audio), rate).expect("detector");
    let mut out = Vec::new();
    for (index, &x) in signal.iter().enumerate() {
        detector.process(x, index as u64, &mut |c| out.push(c));
    }
    out
}

/// Decides every candidate in order like the station does, recording
/// accepted shots in the session history.
fn decide(
    settings: &Settings,
    rate: u32,
    signal: &[f32],
    fingerprint: Option<&Fingerprint>,
    aiming: impl Fn(u64) -> AimingContext,
) -> Vec<(Candidate, GateDecision)> {
    let params = GateParams::from_settings(settings, FireMode::Dry);
    let mut history = AcceptedHistory::default();
    candidates(settings, rate, signal)
        .into_iter()
        .map(|candidate| {
            let onset_us = (candidate.onset_index * 1_000_000 / u64::from(rate)) as i64;
            let decision = evaluate(
                &params,
                &GateInputs {
                    session: SessionGate::Accepting,
                    candidate: &candidate,
                    onset_us,
                    rapid_fire: false,
                    history: &history,
                    similarity: fingerprint.map(|print| print.similarity(&candidate.features)),
                    aiming: aiming(candidate.onset_index),
                    motion: None,
                },
            );
            if decision.accepted() {
                history.record(
                    onset_us,
                    params.fire_mode.fire_kind(),
                    candidate.features.peak_db,
                );
            }
            (candidate, decision)
        })
        .collect()
}

fn seconds(rate: u32, s: f64) -> usize {
    libm::round(s * f64::from(rate)) as usize
}

/// AT-SHOT-01: synthetic click (1 ms rise, −10 dBFS) at a known sample.
/// The reference onset is the first sample where the high-passed waveform
/// reaches 0.3·peak. Onset error ≤ 1 sample.
#[test]
fn fr_shot_002_at_shot_01_onset_within_one_sample() {
    let settings = Settings::default();
    for rate in RATES {
        for (k, start) in [12_345_usize, 30_001, 47_777].iter().enumerate() {
            let mut signal = synth::pink_noise(rate, 1.5, -70.0, k as u64);
            synth::mix(&mut signal, &synth::click(rate, -10.0, 1.0), *start);
            let mut filter = HighPass::new(settings.audio.hp_hz, rate).expect("filter");
            let filtered: Vec<f64> = signal
                .iter()
                .map(|&x| filter.process(f64::from(x)))
                .collect();
            let window = &filtered[*start..*start + seconds(rate, 0.04)];
            let peak = window.iter().fold(0.0_f64, |m, v| m.max(v.abs()));
            let reference = start
                + window
                    .iter()
                    .position(|v| v.abs() >= settings.audio.onset_fraction * peak)
                    .expect("reference onset");
            let found = candidates(&settings, rate, &signal);
            assert_eq!(found.len(), 1, "rate {rate}: {found:?}");
            let error = found[0].onset_index as i64 - reference as i64;
            assert!(
                error.abs() <= 1,
                "rate {rate} start {start}: error {error} samples"
            );
            assert!((found[0].features.peak_db + 10.0).abs() < 0.6);
            assert!(found[0].features.rise_ms <= settings.audio.max_rise_ms);
        }
    }
}

/// AT-SHOT-02: a 200 Hz thump at −10 dBFS is rejected by the high-pass
/// (no trigger) and, with the high-pass off, by the rise gate.
#[test]
fn fr_shot_001_at_shot_02_low_frequency_thump_is_rejected() {
    for rate in RATES {
        let mut signal = synth::pink_noise(rate, 1.0, -70.0, 1);
        synth::mix(&mut signal, &synth::thump(rate, -10.0), seconds(rate, 0.3));
        let decisions = decide(&Settings::default(), rate, &signal, None, |_| {
            AimingContext::Aiming
        });
        assert!(
            decisions
                .iter()
                .all(|(_, d)| matches!(d.reason, Some(RejectReason::Level | RejectReason::Rise))),
            "rate {rate}: {decisions:?}"
        );
        let mut no_hp = Settings::default();
        no_hp.audio.hp_hz = 0.0;
        let decisions = decide(&no_hp, rate, &signal, None, |_| AimingContext::Aiming);
        assert_eq!(decisions.len(), 1, "rate {rate}");
        assert_eq!(
            decisions[0].1.reason,
            Some(RejectReason::Rise),
            "rate {rate}"
        );
    }
}

/// AT-SHOT-03: a click while the aiming state is NO_TARGET (reloading).
#[test]
fn fr_shot_004_at_shot_03_click_while_not_aiming() {
    for rate in RATES {
        let mut signal = synth::pink_noise(rate, 1.0, -65.0, 2);
        synth::mix(
            &mut signal,
            &synth::shot(rate, -12.0, 7),
            seconds(rate, 0.5),
        );
        let decisions = decide(&Settings::default(), rate, &signal, None, |_| {
            AimingContext::NotAiming
        });
        assert_eq!(decisions.len(), 1);
        assert_eq!(decisions[0].1.reason, Some(RejectReason::NotAiming));
    }
}

/// AT-SHOT-04: a neighbour click 15 dB quieter than the median of the
/// last 5 accepted shots.
#[test]
fn fr_shot_004_at_shot_04_quieter_neighbour_rejected() {
    for rate in RATES {
        let mut signal = synth::pink_noise(rate, 7.0, -65.0, 3);
        for k in 0..5 {
            synth::mix(
                &mut signal,
                &synth::shot(rate, -6.0, k),
                seconds(rate, 0.5 + k as f64),
            );
        }
        synth::mix(
            &mut signal,
            &synth::neighbour(rate, -6.0, 15.0, 6000.0, 99),
            seconds(rate, 6.0),
        );
        let decisions = decide(&Settings::default(), rate, &signal, None, |_| {
            AimingContext::Aiming
        });
        assert_eq!(decisions.len(), 6, "rate {rate}: {decisions:?}");
        assert!(
            decisions[..5].iter().all(|(_, d)| d.accepted()),
            "{decisions:?}"
        );
        assert_eq!(decisions[5].1.reason, Some(RejectReason::RelativeLevel));
    }
}

/// AT-SHOT-05: a second click 120 ms after an accepted shot.
#[test]
fn fr_shot_004_at_shot_05_second_click_within_refractory() {
    for rate in RATES {
        let mut signal = synth::pink_noise(rate, 1.5, -65.0, 4);
        synth::mix(
            &mut signal,
            &synth::click(rate, -10.0, 1.0),
            seconds(rate, 0.4),
        );
        synth::mix(
            &mut signal,
            &synth::click(rate, -10.0, 1.0),
            seconds(rate, 0.52),
        );
        let decisions = decide(&Settings::default(), rate, &signal, None, |_| {
            AimingContext::Aiming
        });
        assert_eq!(decisions.len(), 2, "rate {rate}: {decisions:?}");
        assert!(decisions[0].1.accepted());
        assert_eq!(decisions[1].1.reason, Some(RejectReason::Refractory));
        let gap = decisions[1].0.onset_index - decisions[0].0.onset_index;
        assert!((gap as i64 - seconds(rate, 0.12) as i64).abs() <= 2);
    }
}

/// Corpus: a live air session with a pink-noise bed, 10 own shots,
/// neighbour shots at −20 dB arriving later and darker, and handling noise
/// (thumps, rustle and a reload click while not aiming). Only own shots
/// are accepted; every other candidate has its reason.
#[test]
fn fr_shot_004_nfr_acc_007_corpus_session_with_neighbours_and_handling() {
    for rate in RATES {
        let mut signal = synth::pink_noise(rate, 32.0, -60.0, 10);
        let mut own = Vec::new();
        for k in 0..10 {
            let at = seconds(rate, 1.0 + 3.0 * k as f64);
            synth::mix(&mut signal, &synth::shot(rate, -8.0, 100 + k), at);
            own.push(at as u64);
            if k >= 3 {
                // A neighbour 1.3 s later, 16 dB down and darker.
                let late = seconds(rate, 2.3 + 3.0 * k as f64);
                synth::mix(
                    &mut signal,
                    &synth::neighbour(rate, -8.0, 16.0, 5000.0, 200 + k),
                    late,
                );
            }
            if k % 3 == 1 {
                // Handling while lowering the gun.
                synth::mix(
                    &mut signal,
                    &synth::thump(rate, -8.0),
                    seconds(rate, 2.0 + 3.0 * k as f64),
                );
                synth::mix(
                    &mut signal,
                    &synth::rustle(rate, -25.0, k),
                    seconds(rate, 2.6 + 3.0 * k as f64),
                );
            }
        }
        // A loud reload click while the gun points away.
        let reload = seconds(rate, 31.0) as u64;
        synth::mix(&mut signal, &synth::click(rate, -6.0, 0.3), reload as usize);
        let not_aiming_from = reload - seconds(rate, 0.01) as u64;
        let decisions = decide(&Settings::default(), rate, &signal, None, |onset| {
            if onset >= not_aiming_from {
                AimingContext::NotAiming
            } else {
                AimingContext::Aiming
            }
        });
        let accepted: Vec<u64> = decisions
            .iter()
            .filter(|(_, d)| d.accepted())
            .map(|(c, _)| c.onset_index)
            .collect();
        assert_eq!(accepted.len(), 10, "rate {rate}: {decisions:#?}");
        for (onset, truth) in accepted.iter().zip(&own) {
            assert!(
                onset.abs_diff(*truth) <= 2,
                "rate {rate}: onset {onset} vs {truth}"
            );
        }
        let reasons: Vec<RejectReason> = decisions.iter().filter_map(|(_, d)| d.reason).collect();
        // Neighbours either stay below the trigger or fail G5.
        assert!(
            reasons
                .iter()
                .filter(|r| **r == RejectReason::RelativeLevel)
                .count()
                >= 5,
            "rate {rate}: {reasons:?}"
        );
        assert!(reasons.contains(&RejectReason::NotAiming), "{reasons:?}");
        assert!(
            reasons.iter().all(|r| matches!(
                r,
                RejectReason::RelativeLevel
                    | RejectReason::NotAiming
                    | RejectReason::Rise
                    | RejectReason::Level
            )),
            "{reasons:?}"
        );
    }
}

/// Corpus: quiet dry-fire clicks at −45 dBFS need the `ultra_sensitive`
/// preset; a clipped (overloaded) shot is still one sample-accurate onset.
#[test]
fn fr_shot_001_corpus_quiet_dry_fire_and_clipping() {
    for rate in RATES {
        let mut signal = synth::pink_noise(rate, 4.0, -75.0, 11);
        for k in 0..3 {
            synth::mix(
                &mut signal,
                &synth::click(rate, -45.0, 0.5),
                seconds(rate, 0.5 + k as f64),
            );
        }
        let standard = Settings::default();
        assert!(candidates(&standard, rate, &signal).is_empty());
        let ultra = standard
            .apply_patch(&super::gates::preset_patch(AudioPreset::UltraSensitive))
            .expect("preset");
        let decisions = decide(&ultra, rate, &signal, None, |_| AimingContext::Aiming);
        assert_eq!(decisions.len(), 3, "rate {rate}: {decisions:?}");
        assert!(decisions.iter().all(|(_, d)| d.accepted()), "{decisions:?}");

        let mut loud = synth::pink_noise(rate, 1.0, -60.0, 12);
        let at = seconds(rate, 0.3);
        synth::mix(&mut loud, &synth::shot(rate, 6.0, 13), at);
        synth::clip(&mut loud);
        let decisions = decide(&standard, rate, &loud, None, |_| AimingContext::Aiming);
        assert_eq!(decisions.len(), 1, "rate {rate}: {decisions:?}");
        assert!(decisions[0].1.accepted());
        assert!(decisions[0].0.onset_index.abs_diff(at as u64) <= 2);
    }
}

/// Corpus: a loud noise bed raises the trigger to nf + 20 dB, so the bed
/// itself never triggers while shots still do.
#[test]
fn fr_shot_001_corpus_noise_bed_adapts_the_threshold() {
    for rate in RATES {
        let mut signal = synth::pink_noise(rate, 6.0, -35.0, 14);
        for k in 0..4 {
            synth::mix(
                &mut signal,
                &synth::shot(rate, -6.0, 300 + k),
                seconds(rate, 1.0 + k as f64 * 1.2),
            );
        }
        let found = candidates(&Settings::default(), rate, &signal);
        assert_eq!(found.len(), 4, "rate {rate}: {found:?}");
        for candidate in &found {
            let nf = candidate.noise_floor_db.expect("floor");
            assert!(candidate.threshold_db > -30.0, "{candidate:?}");
            assert!((candidate.threshold_db - (nf + 20.0)).abs() < 1e-9);
            assert!(candidate.features.snr_db > 20.0);
        }
    }
}

/// Corpus: a fingerprint trained on 5 own shots rejects a neighbour of the
/// same level but a different sound (G6), with `shot.gates.fingerprint` on
/// and G5 off (NFR-ACC-007).
#[test]
fn fr_shot_005_nfr_acc_007_corpus_fingerprint_rejects_a_different_sound() {
    for rate in RATES {
        let mut training = synth::pink_noise(rate, 6.0, -65.0, 15);
        for k in 0..5 {
            synth::mix(
                &mut training,
                &synth::shot(rate, -12.0, 400 + k),
                seconds(rate, 0.5 + k as f64),
            );
        }
        let features: Vec<_> = candidates(&Settings::default(), rate, &training)
            .iter()
            .map(|c| c.features)
            .collect();
        let print = Fingerprint::train(&features, false).expect("fingerprint");
        let mut settings = Settings::default();
        settings.shot.gates.fingerprint = true;
        settings.shot.gates.relative_level = false;
        let mut signal = synth::pink_noise(rate, 3.0, -65.0, 16);
        synth::mix(
            &mut signal,
            &synth::shot(rate, -12.0, 500),
            seconds(rate, 0.5),
        );
        // Same level, but a dry-fire tone click: a different sound.
        synth::mix(
            &mut signal,
            &synth::click(rate, -12.0, 0.5),
            seconds(rate, 1.5),
        );
        let decisions = decide(&settings, rate, &signal, Some(&print), |_| {
            AimingContext::Aiming
        });
        assert_eq!(decisions.len(), 2, "rate {rate}: {decisions:?}");
        assert!(decisions[0].1.accepted(), "{decisions:?}");
        assert!(decisions[0].1.similarity.expect("similarity") >= 0.6);
        assert_eq!(decisions[1].1.reason, Some(RejectReason::Fingerprint));
    }
}

/// FR-PAR-009: the `ultra_sensitive` bundle (docs/09 §5.1a) detects quiet
/// dry-fire clicks at −45 dBFS while the shooter aims. With the `standard`
/// preset no click is a candidate. The preset relies on G4 and G6.
#[test]
fn fr_par_009_ultra_sensitive_bundle_accepts_quiet_clicks() {
    let standard = Settings::default();
    let ultra = standard
        .apply_patch(&super::gates::preset_patch(AudioPreset::UltraSensitive))
        .expect("preset");
    assert_eq!(ultra.audio.preset, AudioPreset::UltraSensitive);
    assert_eq!(ultra.audio.abs_threshold_db, -50.0);
    assert_eq!(ultra.audio.snr_margin_db, 12.0);
    assert_eq!(ultra.audio.max_rise_ms, 5.0);
    for mode in FireMode::ALL {
        let params = GateParams::from_settings(&ultra, mode);
        assert!(params.gates.aiming && params.gates.fingerprint, "{mode:?}");
    }
    for rate in RATES {
        let mut signal = synth::pink_noise(rate, 4.0, -75.0, 11);
        for k in 0..3 {
            synth::mix(
                &mut signal,
                &synth::click(rate, -45.0, 0.5),
                seconds(rate, 0.5 + k as f64),
            );
        }
        assert!(
            candidates(&standard, rate, &signal).is_empty(),
            "rate {rate}"
        );
        let decisions = decide(&ultra, rate, &signal, None, |_| AimingContext::Aiming);
        assert_eq!(decisions.len(), 3, "rate {rate}: {decisions:?}");
        assert!(decisions.iter().all(|(_, d)| d.accepted()), "{decisions:?}");
        // G4 is on: the same clicks are rejected when the shooter does not aim.
        let decisions = decide(&ultra, rate, &signal, None, |_| AimingContext::NotAiming);
        assert_eq!(decisions.len(), 3, "rate {rate}: {decisions:?}");
        assert!(
            decisions
                .iter()
                .all(|(_, d)| d.reason == Some(RejectReason::NotAiming)),
            "{decisions:?}"
        );
    }
}
