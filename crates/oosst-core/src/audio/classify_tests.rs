//! Tests of the live or dry label (FR-SHOT-015, docs/09 §5.1b).

use super::classify::{
    classify, classify_candidate, GunType, Label, SessionFireMode, TaughtFingerprints,
};
use super::event_record::RecordedGateInput;
use super::features::Features;
use super::fingerprint::{Fingerprint, FingerprintTerm};
use super::gates::{
    evaluate, AcceptedHistory, AimingContext, FireMode, GateInputs, GateParams, GateStatus,
    RejectReason, SessionGate,
};
use super::onset::Candidate;
use super::what_if::what_if;
use crate::settings::{FireKind, Settings};
use rand_chacha::ChaCha8Rng;
use rand_core::{Rng, SeedableRng};

/// `audio.fingerprint_min` of the scenarios.
const MIN: f64 = 0.6;

/// A template of one term with mean 0 and σ 1: its similarity to a value
/// z of `feature` is exp(−z²/2).
fn print_of(feature: &str) -> Fingerprint {
    Fingerprint {
        shots: 5,
        uses_peak: false,
        terms: vec![FingerprintTerm {
            feature: feature.to_owned(),
            mean: 0.0,
            sigma: 1.0,
        }],
    }
}

/// The value z whose similarity to [`print_of`] is `similarity`.
fn z_of(similarity: f64) -> f64 {
    libm::sqrt(-2.0 * libm::log(similarity))
}

/// Features whose similarity to `print_of("crest")` is `live` and to
/// `print_of("decay_ms")` is `dry`.
fn features(live: f64, dry: f64) -> Features {
    Features {
        crest: z_of(live),
        decay_ms: z_of(dry),
        ..Features::default()
    }
}

fn close(value: Option<f64>, expected: f64) -> bool {
    value.is_some_and(|value| (value - expected).abs() < 1e-9)
}

#[test]
fn fr_shot_015_no_fingerprint_gives_the_untaught_fire_kind() {
    let none = TaughtFingerprints::default();
    let candidate = features(0.9, 0.9);
    // Default settings (`shot.untaught_fire_kind` live) and a pistol_22
    // profile: live with the fire mode cartridge.
    let mut settings = Settings::default();
    assert_eq!(settings.shot.untaught_fire_kind, FireKind::Live);
    let label = classify_candidate(&settings, &candidate, none);
    assert_eq!(label.kind, FireKind::Live);
    assert_eq!(label.similarity_dry, None);
    assert_eq!(label.similarity_live, None);
    assert_eq!(label.best_similarity(), None);
    let pistol = GunType::Pistol22.live_fire_mode();
    assert_eq!(label.fire_mode(pistol), FireMode::Cartridge);
    // No equipment profile: live with the fire mode air.
    assert_eq!(
        label.fire_mode(GunType::live_fire_mode_of(None)),
        FireMode::Air
    );
    // `shot.untaught_fire_kind` dry: dry with the fire mode dry.
    settings.shot.untaught_fire_kind = FireKind::Dry;
    let label = classify_candidate(&settings, &candidate, none);
    assert_eq!(label.kind, FireKind::Dry);
    assert_eq!(label.fire_mode(pistol), FireMode::Dry);
}

#[test]
fn fr_shot_015_one_fingerprint_decides_by_the_minimum_similarity() {
    let live = print_of("crest");
    let prints = TaughtFingerprints {
        dry: None,
        live: Some(&live),
    };
    let high = classify(&features(0.8, 0.9), prints, MIN, FireKind::Live);
    assert_eq!(high.kind, FireKind::Live);
    assert!(close(high.similarity_live, 0.8), "{high:?}");
    assert_eq!(high.similarity_dry, None);
    let low = classify(&features(0.4, 0.9), prints, MIN, FireKind::Live);
    assert_eq!(low.kind, FireKind::Dry);
    assert!(close(low.best_similarity(), 0.4), "{low:?}");
    // The same rule with only the dry fingerprint.
    let dry = print_of("decay_ms");
    let prints = TaughtFingerprints {
        dry: Some(&dry),
        live: None,
    };
    assert_eq!(
        classify(&features(0.9, 0.8), prints, MIN, FireKind::Live).kind,
        FireKind::Dry
    );
    assert_eq!(
        classify(&features(0.9, 0.4), prints, MIN, FireKind::Dry).kind,
        FireKind::Live
    );
    // A similarity equal to the minimum keeps the fire kind of the print.
    assert_eq!(
        classify(&features(0.9, MIN), prints, MIN, FireKind::Live).kind,
        FireKind::Dry
    );
}

#[test]
fn fr_shot_015_two_fingerprints_take_the_higher_similarity_and_a_tie_is_dry() {
    let (live, dry) = (print_of("crest"), print_of("decay_ms"));
    let prints = TaughtFingerprints {
        dry: Some(&dry),
        live: Some(&live),
    };
    let label = classify(&features(0.7, 0.5), prints, MIN, FireKind::Dry);
    assert_eq!(label.kind, FireKind::Live);
    assert!(close(label.similarity(FireKind::Live), 0.7), "{label:?}");
    assert!(close(label.similarity(FireKind::Dry), 0.5), "{label:?}");
    assert!(close(label.best_similarity(), 0.7), "{label:?}");
    // Both below the minimum: still the higher similarity.
    assert_eq!(
        classify(&features(0.2, 0.3), prints, MIN, FireKind::Live).kind,
        FireKind::Dry
    );
    // Equal similarities: dry.
    let same = TaughtFingerprints {
        dry: Some(&live),
        live: Some(&live),
    };
    let tie = classify(&features(0.7, 0.5), same, MIN, FireKind::Live);
    assert_eq!(tie.similarity_dry, tie.similarity_live);
    assert_eq!(tie.kind, FireKind::Dry);
}

fn uniform(rng: &mut ChaCha8Rng) -> f64 {
    (rng.next_u64() >> 11) as f64 * (1.0 / (1u64 << 53) as f64)
}

fn random_features(rng: &mut ChaCha8Rng) -> Features {
    let mut bands = [None; 5];
    for band in &mut bands {
        *band = Some(-30.0 + 30.0 * uniform(rng));
    }
    Features {
        peak_db: -40.0 + 40.0 * uniform(rng),
        rise_ms: 3.0 * uniform(rng),
        decay_ms: 60.0 * uniform(rng),
        crest: 2.0 + 8.0 * uniform(rng),
        bands_db: bands,
        centroid_hz: 500.0 + 8000.0 * uniform(rng),
        zcr: 10.0 * uniform(rng),
        snr_db: 60.0 * uniform(rng),
    }
}

/// A trained template of 5 random shots, or none (one case in four).
fn random_print(rng: &mut ChaCha8Rng) -> Option<Fingerprint> {
    if rng.next_u32().is_multiple_of(4) {
        return None;
    }
    let shots: Vec<Features> = (0..5).map(|_| random_features(rng)).collect();
    Fingerprint::train(&shots, rng.next_u32().is_multiple_of(2)).ok()
}

/// One random case: features, the two fingerprints and the untaught kind.
pub(super) type RandomCase = (Features, Option<Fingerprint>, Option<Fingerprint>, FireKind);

/// 1000 seeded random cases (A15).
pub(super) fn random_cases() -> Vec<RandomCase> {
    let mut rng = ChaCha8Rng::seed_from_u64(0x00F1_2E15);
    (0..1000)
        .map(|_| {
            let untaught = if rng.next_u32().is_multiple_of(2) {
                FireKind::Live
            } else {
                FireKind::Dry
            };
            (
                random_features(&mut rng),
                random_print(&mut rng),
                random_print(&mut rng),
                untaught,
            )
        })
        .collect()
}

fn labels(cases: &[RandomCase]) -> Vec<Label> {
    cases
        .iter()
        .map(|(features, dry, live, untaught)| {
            let prints = TaughtFingerprints {
                dry: dry.as_ref(),
                live: live.as_ref(),
            };
            classify(features, prints, MIN, *untaught)
        })
        .collect()
}

fn candidate(features: Features, onset_us: i64) -> RecordedGateInput {
    RecordedGateInput {
        fire_mode: FireMode::Air,
        session: SessionGate::Accepting,
        candidate: Candidate {
            trigger_index: 0,
            onset_index: 0,
            peak_index: 0,
            noise_floor_db: Some(-70.0),
            threshold_db: -30.0,
            features,
        },
        onset_us,
        rapid_fire: false,
        aiming: AimingContext::Aiming,
        motion: None,
    }
}

#[test]
fn fr_shot_015_deterministic_label() {
    let cases = random_cases();
    let first = labels(&cases);
    let second = labels(&random_cases());
    assert_eq!(first, second);
    // The what-if replay gives the label of the live decision for the same
    // fingerprints: one record for each case, replayed alone.
    for ((features, dry, live, untaught), label) in cases.iter().zip(&first) {
        let mut settings = Settings::default();
        settings.audio.fingerprint_min = MIN;
        settings.shot.untaught_fire_kind = *untaught;
        let prints = TaughtFingerprints {
            dry: dry.as_ref(),
            live: live.as_ref(),
        };
        let replayed = what_if(
            &settings,
            &[candidate(*features, 1_000_000)],
            prints,
            FireMode::Cartridge,
        );
        assert_eq!(replayed.len(), 1);
        assert_eq!(&replayed[0].label, label);
        assert_eq!(replayed[0].fire_mode, label.fire_mode(FireMode::Cartridge));
        assert_eq!(replayed[0].decision.similarity, label.best_similarity());
    }
    // The cases cover both fire kinds and each rule.
    assert!(first.iter().any(|label| label.kind == FireKind::Live));
    assert!(first.iter().any(|label| label.kind == FireKind::Dry));
    assert!(first.iter().any(|label| label.best_similarity().is_none()));
    assert!(first
        .iter()
        .any(|label| label.similarity_dry.is_some() && label.similarity_live.is_some()));
}

#[test]
fn fr_shot_015_fire_mode_of_the_equipment_profile() {
    let expected = [
        ("air_pistol", FireMode::Air),
        ("air_rifle", FireMode::Air),
        ("pistol_22", FireMode::Cartridge),
        ("rifle_22", FireMode::Cartridge),
        ("pistol_cf", FireMode::Cartridge),
        ("other", FireMode::Air),
    ];
    assert_eq!(GunType::NAMES.len(), expected.len());
    for ((name, mode), gun) in expected.into_iter().zip(GunType::ALL) {
        assert_eq!(gun.as_str(), name);
        assert_eq!(GunType::parse(name), Some(gun));
        assert_eq!(gun.live_fire_mode(), mode, "{name}");
        assert_eq!(GunType::live_fire_mode_of(Some(gun)), mode);
        assert_eq!(serde_json::to_value(gun).expect("json"), name);
    }
    assert_eq!(GunType::parse("crossbow"), None);
    assert_eq!(GunType::live_fire_mode_of(None), FireMode::Air);
    // The fire kind of each fire mode, and the fire mode of each fire kind.
    assert_eq!(FireMode::Dry.fire_kind(), FireKind::Dry);
    assert_eq!(FireMode::Air.fire_kind(), FireKind::Live);
    assert_eq!(FireMode::Cartridge.fire_kind(), FireKind::Live);
    assert_eq!(FireKind::Dry.fire_mode(FireMode::Cartridge), FireMode::Dry);
    assert_eq!(FireKind::Live.fire_mode(FireMode::Air), FireMode::Air);
    assert_eq!(FireKind::Live.other(), FireKind::Dry);
    assert_eq!(FireKind::Dry.as_str(), "dry");
    assert_eq!(serde_json::to_value(FireKind::Live).expect("json"), "live");
}

/// "Session fire mode": one value when all shots have it, `mixed` when
/// they differ, none without a shot.
#[test]
fn fr_shot_015_session_fire_mode() {
    let rifle = GunType::Rifle22.live_fire_mode();
    let dry = [FireMode::Dry, FireMode::Dry];
    let live = [rifle, rifle, rifle];
    let both = [FireMode::Dry, rifle, FireMode::Dry];
    assert_eq!(SessionFireMode::of_shots(dry), Some(SessionFireMode::Dry));
    assert_eq!(
        SessionFireMode::of_shots(live),
        Some(SessionFireMode::Cartridge)
    );
    assert_eq!(
        SessionFireMode::of_shots(both),
        Some(SessionFireMode::Mixed)
    );
    assert_eq!(SessionFireMode::of_shots([]), None);
    // The stored values: the three fire modes of a shot and `mixed`.
    for (mode, name) in [
        (SessionFireMode::Dry, "dry"),
        (SessionFireMode::Air, "air"),
        (SessionFireMode::Cartridge, "cartridge"),
        (SessionFireMode::Mixed, "mixed"),
    ] {
        assert_eq!(mode.as_str(), name);
        assert_eq!(serde_json::to_value(mode).expect("json"), name);
        assert_eq!(
            serde_json::from_value::<SessionFireMode>(name.into()).expect("parse"),
            mode
        );
    }
    assert_eq!(SessionFireMode::Air.single(), Some(FireMode::Air));
    assert_eq!(SessionFireMode::Mixed.single(), None);
    assert_eq!(SessionFireMode::from(FireMode::Dry), SessionFireMode::Dry);
}

/// "G6 with fingerprints": G6 uses the best similarity of the label.
#[test]
fn fr_shot_015_g6_with_fingerprints() {
    let mut settings = Settings::default();
    settings.shot.gates.fingerprint = true;
    settings.audio.fingerprint_min = MIN;
    let params = GateParams::from_settings(&settings, FireMode::Air);
    let (live, dry) = (print_of("crest"), print_of("decay_ms"));
    let prints = TaughtFingerprints {
        dry: Some(&dry),
        live: Some(&live),
    };
    let decide = |features: Features, prints: TaughtFingerprints<'_>| {
        let label = classify_candidate(&settings, &features, prints);
        let candidate = Candidate {
            trigger_index: 0,
            onset_index: 0,
            peak_index: 0,
            noise_floor_db: Some(-70.0),
            threshold_db: -90.0,
            features: Features {
                rise_ms: 0.5,
                ..features
            },
        };
        let history = AcceptedHistory::default();
        evaluate(
            &params,
            &GateInputs {
                session: SessionGate::Accepting,
                candidate: &candidate,
                onset_us: 1_000_000,
                rapid_fire: false,
                history: &history,
                similarity: label.best_similarity(),
                aiming: AimingContext::Aiming,
                motion: None,
            },
        )
    };
    // Both fingerprints, best similarity 0.4 below 0.6: rejected.
    let rejected = decide(features(0.4, 0.3), prints);
    assert_eq!(rejected.reason, Some(RejectReason::Fingerprint));
    assert_eq!(rejected.statuses[5], GateStatus::Fail);
    assert!(close(rejected.similarity, 0.4), "{rejected:?}");
    // A best similarity of 0.7 passes.
    let accepted = decide(features(0.3, 0.7), prints);
    assert!(accepted.accepted(), "{accepted:?}");
    assert_eq!(accepted.statuses[5], GateStatus::Pass);
    // No fingerprint: G6 is skipped.
    let untaught = decide(features(0.4, 0.3), TaughtFingerprints::default());
    assert!(untaught.accepted(), "{untaught:?}");
    assert_eq!(untaught.statuses[5], GateStatus::Skipped);
    assert_eq!(untaught.similarity, None);
    // With the default gates G6 is off.
    let defaults = GateParams::from_settings(&Settings::default(), FireMode::Air);
    assert!(!defaults.gates.fingerprint);
}
