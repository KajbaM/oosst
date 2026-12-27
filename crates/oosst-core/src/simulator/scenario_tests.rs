//! Tests of the scenario-driven simulator (FR-SIM-001, FR-SIM-002,
//! FR-CAP-011; docs/19 §4).

use super::render::FrameRenderer;
use super::scenario::{
    clock_jump_us, in_fault, Event, FaultDevice, PixelFormat, Scenario, MAX_FRAME_LOOP,
};
use super::sound::{scheduled_sounds, MicSynth, SoundKind};
use super::trajectory::{Phase, Trajectory};
use super::truth::ground_truth;
use crate::audio::{OnsetConfig, OnsetDetector};
use crate::settings::Settings;
use crate::vision::d2::D2;
use crate::vision::d3::D3;
use crate::vision::fusion::FusedDetector;
use crate::vision::live_d1::LiveD1;
use crate::vision::{Detector, Hints, LumaFrame};
use crate::{camera_to_aim, AimPosition, Target};

const BASIC: &str = include_str!("../../../../testdata/scenarios/basic_ap10.json");
const ACCURACY: &str = include_str!("../../../../testdata/scenarios/accuracy_ap10.json");
const E2E: &str = include_str!("../../../../testdata/scenarios/e2e_disconnect.json");
const DEVICES: &str = include_str!("../../../../testdata/scenarios/e2e_devices.json");
const AP: &str = include_str!("../../../../data/targets/issf_10m_air_pistol.json");

fn target() -> Target {
    Target::load(AP).expect("target")
}

fn scenario(json: &str) -> Scenario {
    Scenario::from_json(json).expect("scenario")
}

fn trajectory(scenario: &Scenario) -> Trajectory {
    Trajectory::new(scenario, target().black.diameter_mm)
}

#[test]
fn fr_sim_001_bundled_scenarios_parse_and_bad_files_are_rejected() {
    for json in [BASIC, ACCURACY, E2E, DEVICES] {
        let parsed = scenario(json);
        assert_eq!(parsed.target_id, "issf_10m_air_pistol");
    }
    let basic = scenario(BASIC);
    assert_eq!(basic.format, PixelFormat::Mjpeg);
    assert_eq!(basic.frame_interval(), (1, 100));
    assert_eq!(basic.events.len(), 3);
    let mut value: serde_json::Value = serde_json::from_str(BASIC).expect("json");
    value["shooter"]["hold_sigma"] = 1.0.into();
    let error = Scenario::from_json(&value.to_string()).expect_err("unknown field");
    assert!(error.contains("hold_sigma"), "{error}");
    let mut value: serde_json::Value = serde_json::from_str(BASIC).expect("json");
    // Quarter turns are valid (docs/21 Q-SIM-2); other angles are not.
    value["orientation"]["rotate"] = 180.into();
    assert!(Scenario::from_json(&value.to_string()).is_ok());
    value["orientation"]["rotate"] = 100.into();
    assert!(Scenario::from_json(&value.to_string())
        .expect_err("rotation")
        .contains("orientation.rotate"));
    let mut value: serde_json::Value = serde_json::from_str(BASIC).expect("json");
    value["exposure_us"] = 20_000.into();
    assert!(
        Scenario::from_json(&value.to_string()).is_err(),
        "exposure longer than the frame"
    );
    let mut value: serde_json::Value = serde_json::from_str(BASIC).expect("json");
    value["events"][0]["type"] = "meteor".into();
    assert!(Scenario::from_json(&value.to_string()).is_err());
}

#[test]
fn fr_sim_001_trajectory_follows_the_cycle_and_is_deterministic() {
    let basic = scenario(BASIC);
    let path = trajectory(&basic);
    let again = trajectory(&basic);
    assert_eq!(path.cycles().len(), 20, "20 shots fit in 360 s");
    let park = path.park();
    let frame_half_mm = 320.0 / 1.7;
    assert!(
        park.y_mm > frame_half_mm + 29.75,
        "park point is outside the frame"
    );
    let mut previous_end = 0;
    for cycle in path.cycles() {
        let off_s = (cycle.approach_start_us - cycle.start_us) as f64 / 1e6;
        let approach_s = (cycle.hold_start_us - cycle.approach_start_us) as f64 / 1e6;
        let aim_s = (cycle.shot_us - cycle.hold_start_us) as f64 / 1e6;
        assert!((3.0..=8.0).contains(&off_s), "off target {off_s}");
        assert!((1.0..=2.0).contains(&approach_s), "approach {approach_s}");
        assert!((4.0..=9.0).contains(&aim_s), "aim time {aim_s}");
        assert_eq!(cycle.follow_end_us - cycle.shot_us, 1_500_000);
        assert_eq!(cycle.start_us, previous_end);
        previous_end = cycle.follow_end_us;
        assert_eq!(path.phase_at(cycle.start_us + 700_000), Phase::OffTarget);
        assert_eq!(path.aim_at(cycle.start_us + 700_000), park);
        assert_eq!(path.phase_at(cycle.shot_us), Phase::Hold);
        assert_eq!(path.phase_at(cycle.shot_us + 1), Phase::FollowThrough);
    }
    // Pure function of time, continuous at the 1 ms scale.
    let (mut previous, mut largest_step) = (path.aim_at(0), 0.0_f64);
    for t_us in (0..basic.duration_us()).step_by(1000) {
        let aim = path.aim_at(t_us);
        assert_eq!(aim, again.aim_at(t_us));
        largest_step = largest_step.max(libm::hypot(
            aim.x_mm - previous.x_mm,
            aim.y_mm - previous.y_mm,
        ));
        previous = aim;
    }
    assert!(largest_step < 2.0, "largest 1 ms step {largest_step} mm");
}

#[test]
fn fr_sim_001_hold_spread_matches_hold_sigma() {
    let mut basic = scenario(BASIC);
    basic.shots.count = 400;
    basic.duration_s = 10_000.0;
    basic.shooter.tremor_mm = 0.0;
    basic.shooter.pulse_mm = 0.0;
    basic.shooter.breath_mm = 0.0;
    basic.shooter.flinch_mm = 0.0;
    basic.shooter.corrections_per_s = 0.0;
    let path = trajectory(&basic);
    let shots: Vec<_> = path
        .cycles()
        .iter()
        .map(|c| path.aim_at(c.shot_us))
        .collect();
    let n = shots.len() as f64;
    let sd = |pick: fn(&crate::AimPosition) -> f64| {
        let mean = shots.iter().map(pick).sum::<f64>() / n;
        libm::sqrt(
            shots
                .iter()
                .map(|a| (pick(a) - mean) * (pick(a) - mean))
                .sum::<f64>()
                / n,
        )
    };
    let (sx, sy) = (sd(|a| a.x_mm), sd(|a| a.y_mm));
    assert!(
        (sx - 4.0).abs() < 0.6 && (sy - 4.0).abs() < 0.6,
        "sd {sx} {sy}"
    );
}

#[test]
fn fr_sim_001_recoil_flips_the_muzzle_out_of_the_frame_and_returns() {
    let mut basic = scenario(BASIC);
    basic.shots.recoil = true;
    let path = trajectory(&basic);
    let cycle = &path.cycles()[0];
    let at_shot = path.aim_at(cycle.shot_us);
    let peak = (cycle.shot_us..cycle.shot_us + 60_000)
        .step_by(1000)
        .map(|t| path.aim_at(t).y_mm - at_shot.y_mm)
        .fold(0.0_f64, f64::max);
    assert!((300.0..=1500.0).contains(&peak), "flip {peak} mm");
    let settled = path.aim_at(cycle.shot_us + 700_000);
    assert!(
        (settled.y_mm - at_shot.y_mm).abs() < 15.0,
        "returned to the hold"
    );
}

/// FR-SHOT-014: the drift monitor on the recoil and the hold of the
/// simulator at 100 fps. The target is not visible more than 150 mm from
/// the centre. The median is the error of the A/V offset, at most 5 ms
/// later, because the recoil must be larger than the hold.
#[test]
fn fr_shot_014_drift_monitor_measures_the_offset_error_of_simulated_recoil() {
    use crate::audio::drift::{recoil_onset_us, DriftMonitor, DriftSample};
    let mut basic = scenario(BASIC);
    basic.shots.recoil = true;
    let path = trajectory(&basic);
    for (error_us, suggested) in [(0_i64, false), (20_000, true), (-15_000, true)] {
        let mut monitor = DriftMonitor::default();
        let mut suggestions = 0;
        for cycle in path.cycles() {
            // The recoil starts at the true shot time, `error_us` after the
            // time that the wrong offset gives.
            let sound_us = cycle.shot_us - error_us;
            let samples: Vec<DriftSample> = (sound_us / 10_000 - 60..sound_us / 10_000 + 60)
                .map(|frame| (frame * 10_000, path.aim_at(frame * 10_000)))
                .filter(|(_, aim)| libm::hypot(aim.x_mm, aim.y_mm) < 150.0)
                .map(|(t_us, aim)| DriftSample {
                    t_us,
                    x_mm: aim.x_mm,
                    y_mm: aim.y_mm,
                })
                .collect();
            let recoil_us = recoil_onset_us(&samples, sound_us, 300.0).expect("recoil");
            suggestions += usize::from(monitor.add(0, recoil_us - sound_us).is_some());
        }
        let median_us = monitor.median_us().expect("10 shots");
        assert!(
            (error_us - 1_000..=error_us + 5_000).contains(&median_us),
            "error {error_us} µs: median {median_us} µs"
        );
        assert_eq!(suggestions, usize::from(suggested), "error {error_us} µs");
    }
}

/// FR-SHOT-014: before the user teaches the shots, each shot is `live`.
/// The hold, the flinch and the follow-through of dry shots are not recoil,
/// also for a shooter with a large hold and with one missing frame.
#[test]
fn fr_shot_014_dry_shots_of_the_simulator_have_no_recoil() {
    use crate::audio::drift::{recoil_onset_us, DriftSample};
    let mut basic = scenario(BASIC);
    basic.shots.recoil = false;
    basic.shooter.hold_sigma_mm = 12.0;
    basic.shooter.flinch_mm = 3.0;
    let path = trajectory(&basic);
    assert!(path.cycles().len() >= 10);
    for cycle in path.cycles() {
        let first = cycle.shot_us / 10_000 - 60;
        let samples: Vec<DriftSample> = (first..first + 120)
            .filter(|frame| *frame != first + 61)
            .map(|frame| {
                let aim = path.aim_at(frame * 10_000);
                DriftSample {
                    t_us: frame * 10_000,
                    x_mm: aim.x_mm,
                    y_mm: aim.y_mm,
                }
            })
            .collect();
        let onset = recoil_onset_us(&samples, cycle.shot_us, 300.0);
        assert_eq!(onset, None, "shot {}", cycle.index);
    }
}

/// FR-CAL-013: rendered frames of live shots with recoil and holes. The
/// detector finds the holes at the true aim plus the zero error, and the
/// zero rule goes to the zero error.
#[test]
fn fr_cal_013_holes_of_simulated_shots_give_the_zero_error() {
    use crate::geometry::{AimTransform, HoleZero, Orientation};
    use crate::vision::hole::{find_hole, TargetPatch, TargetToImage, HIGH_CONFIDENCE};
    const ORIGIN: AimPosition = AimPosition {
        x_mm: 0.0,
        y_mm: 0.0,
    };
    let offset = AimPosition {
        x_mm: 6.0,
        y_mm: -4.0,
    };
    let mut basic = scenario(BASIC);
    basic.shots.recoil = true;
    basic.shots.holes = true;
    basic.shots.hole_offset_mm = [offset.x_mm, offset.y_mm];
    let path = trajectory(&basic);
    let renderer = FrameRenderer::new(&basic, &target());
    let [width, height] = basic.resolution;
    let map = TargetToImage::new(&AimTransform {
        orientation: Orientation::default(),
        raw_width_px: width,
        raw_height_px: height,
        reference_px: None,
        px_per_mm: basic.px_per_mm,
        roll_deg: 0.0,
        zero: ORIGIN,
    })
    .expect("map");
    let detector = cascade(&Settings::default());
    let average = |from_us: i64| {
        let mut patch = TargetPatch::new(80.0, 4.5);
        for k in 0..8 {
            let t_us = from_us + k * 40_000;
            let luma = renderer.render(&path, t_us, t_us as u64);
            let frame = LumaFrame::packed(width, height, &luma).expect("frame");
            let found = detector.detect(&frame, &frame.full_roi(), &Hints::default());
            if let Some(found) = found.first() {
                patch.add(&frame, found.u, found.v, &map);
            }
        }
        patch
    };
    let mut zero = HoleZero::default();
    let mut current = ORIGIN;
    let mut used = 0;
    for cycle in &path.cycles()[..10] {
        // The recoil ends 0.64 s after the shot at the latest.
        let before = average(cycle.shot_us - 400_000);
        let after = average(cycle.shot_us + 700_000);
        let Ok(hole) = find_hole(&before, &after, 4.5) else {
            continue;
        };
        // A hole that is partly in an old hole has a low confidence.
        if hole.confidence < HIGH_CONFIDENCE {
            continue;
        }
        used += 1;
        let aim = path.aim_at(cycle.shot_us);
        let error = libm::hypot(
            hole.position.x_mm - aim.x_mm - offset.x_mm,
            hole.position.y_mm - aim.y_mm - offset.y_mm,
        );
        assert!(error <= 0.5, "shot {}: {error} mm, {hole:?}", cycle.index);
        let shot = AimPosition {
            x_mm: aim.x_mm + current.x_mm,
            y_mm: aim.y_mm + current.y_mm,
        };
        if let Some(new) = zero.add(hole.position, shot, current, current, 0.5, 3) {
            current = new;
        }
    }
    assert!(used >= 6, "{used} of 10 holes have a high confidence");
    let left = libm::hypot(current.x_mm - offset.x_mm, current.y_mm - offset.y_mm);
    assert!(left < 0.7, "{current:?}: {left} mm");
}

fn cascade(settings: &Settings) -> FusedDetector {
    FusedDetector::new(
        settings.detector.clone(),
        vec![
            Box::new(LiveD1::new(settings.d1.clone(), None)),
            Box::new(D2::from_settings(settings)),
            Box::new(D3::from_settings(settings)),
        ],
    )
}

#[test]
fn fr_cap_011_rendered_frames_detect_at_the_true_aim() {
    let accuracy = scenario(ACCURACY);
    let path = trajectory(&accuracy);
    let renderer = FrameRenderer::new(&accuracy, &target());
    let settings = Settings::default();
    let detector = cascade(&settings);
    let [width, height] = accuracy.resolution;
    let mut worst = 0.0_f64;
    for (index, cycle) in path.cycles().iter().enumerate() {
        for offset_us in [-400_000, -10_000, 0, 7_000] {
            let t_us = cycle.shot_us + offset_us;
            let luma = renderer.render(&path, t_us, index as u64 * 10 + 1);
            assert_eq!(luma, renderer.render(&path, t_us, index as u64 * 10 + 1));
            let frame = LumaFrame::packed(width, height, &luma).expect("frame");
            let found = detector.detect(&frame, &frame.full_roi(), &Hints::default());
            let circle = found.first().expect("target found");
            assert!(
                (circle.r - renderer.radius_px()).abs() < 0.5,
                "radius {}",
                circle.r
            );
            let aim = camera_to_aim(
                circle.u,
                circle.v,
                width,
                height,
                accuracy.px_per_mm,
                0.0,
                0.0,
            )
            .expect("aim");
            let truth = path.aim_at(t_us);
            worst = worst.max(libm::hypot(aim.x_mm - truth.x_mm, aim.y_mm - truth.y_mm));
        }
    }
    assert!(
        worst < 0.05,
        "worst detection error {worst} mm (docs/19 §3.3)"
    );
    let parked = renderer.render(&path, path.cycles()[0].start_us + 100_000, 3);
    let frame = LumaFrame::packed(width, height, &parked).expect("frame");
    assert!(detector
        .detect(&frame, &frame.full_roi(), &Hints::default())
        .is_empty());
}

#[test]
fn fr_cap_004_simulated_formats_pack_the_luma_plane() {
    let luma: Vec<u8> = (0..16).collect();
    assert_eq!(PixelFormat::Grey.pack(&luma, 4, 4), luma);
    assert_eq!(PixelFormat::Yuyv.pack(&luma, 4, 4)[..4], [0, 128, 1, 128]);
    assert_eq!(PixelFormat::Uyvy.pack(&luma, 4, 4)[..4], [128, 0, 128, 1]);
    assert_eq!(PixelFormat::Y16.pack(&luma, 4, 4)[2..4], [4, 0]);
    assert_eq!(PixelFormat::Nv12.pack(&luma, 4, 4).len(), 24);
    assert_eq!(PixelFormat::I420.fourcc(), "YU12");
    assert_eq!(PixelFormat::Yuyv.stride(640), 1280);
}

#[test]
fn fr_sim_001_microphone_onsets_match_the_true_shot_time() {
    let mut basic = scenario(BASIC);
    basic.shots.count = 3;
    basic.events.clear();
    for fire_mode in [
        super::scenario::SimFireMode::Dry,
        super::scenario::SimFireMode::Air,
    ] {
        basic.shots.fire_mode = fire_mode;
        let path = trajectory(&basic);
        let sounds = scheduled_sounds(&basic, &path);
        assert_eq!(sounds.len(), 3);
        let mut mic = MicSynth::new(&basic, &sounds);
        let config = OnsetConfig::from_settings(&Settings::default().audio);
        let mut detector = OnsetDetector::new(config, mic.rate()).expect("detector");
        let last = path.cycles()[2].shot_us + 500_000;
        let mut found = Vec::new();
        let mut block = vec![0.0_f32; 256];
        while mic.us_at_sample(mic.position()) < last as f64 {
            let first = mic.position();
            mic.fill(&mut block);
            for (offset, value) in block.iter().enumerate() {
                detector.process(*value, first + offset as u64, &mut |candidate| {
                    found.push(candidate)
                });
            }
        }
        assert_eq!(
            found.len(),
            3,
            "{fire_mode:?}: one candidate per shot, none from noise"
        );
        for (candidate, sound) in found.iter().zip(&sounds) {
            let onset_us = mic.us_at_sample(candidate.onset_index);
            let truth_us = sound.onset_us as f64;
            assert!(
                (onset_us - truth_us).abs() <= 100.0,
                "{fire_mode:?} onset error {} µs",
                onset_us - truth_us
            );
            assert!(matches!(sound.kind, SoundKind::OwnShot { .. }));
        }
    }
}

#[test]
fn fr_sim_002_ground_truth_lists_shots_scores_sounds_and_path() {
    let basic = scenario(BASIC);
    let path = trajectory(&basic);
    let sounds = scheduled_sounds(&basic, &path);
    let truth = ground_truth(
        &basic,
        &path,
        &target(),
        &sounds,
        &basic.events,
        Some((0, 10_000, 1000)),
    );
    assert_eq!(truth.schema, "oosst.sim.truth.v1");
    assert_eq!(truth.shots.len(), 20);
    assert_eq!(truth.av_offset_us, 14_000);
    assert_eq!(
        truth.sounds.len(),
        22,
        "20 own shots, one neighbour, one handling noise"
    );
    let first = &truth.shots[0];
    assert_eq!(first.number, 1);
    assert_eq!(first.onset_us, first.t_us - 14_000);
    let aim = path.aim_at(first.t_us);
    assert_eq!((first.x_mm, first.y_mm), (aim.x_mm, aim.y_mm));
    assert!(first.score_tenths.is_some_and(|tenths| tenths <= 109));
    let samples = truth.path.as_ref().expect("path");
    assert_eq!(samples.x_mm.len(), 11);
    let json = serde_json::to_value(&truth).expect("json");
    assert_eq!(json["sounds"][0]["kind"], "own_shot");
    assert_eq!(json["events"][2]["type"], "camera_disconnect");
}

#[test]
fn fr_sim_001_fault_windows_and_clock_jumps() {
    let events = vec![
        Event::CameraDisconnect {
            t_s: 10.0,
            duration_s: 2.0,
        },
        Event::AudioDropout {
            t_s: 20.0,
            duration_s: 0.5,
        },
        Event::ClockJump {
            t_s: 30.0,
            jump_ms: 40.0,
        },
        Event::MicrophoneDisconnect {
            t_s: 40.0,
            duration_s: 3.0,
        },
    ];
    assert!(!in_fault(&events, 9_999_999, FaultDevice::Camera));
    assert!(in_fault(&events, 10_000_000, FaultDevice::Camera));
    assert!(!in_fault(&events, 12_000_000, FaultDevice::Camera));
    assert!(!in_fault(&events, 11_000_000, FaultDevice::Microphone));
    assert!(in_fault(&events, 20_100_000, FaultDevice::Microphone));
    assert!(!in_fault(&events, 20_100_000, FaultDevice::MicrophoneLink));
    assert!(in_fault(&events, 41_000_000, FaultDevice::MicrophoneLink));
    assert!(!in_fault(&events, 41_000_000, FaultDevice::Microphone));
    assert!(!in_fault(&events, 43_000_000, FaultDevice::MicrophoneLink));
    assert_eq!(
        serde_json::to_value(&events[3]).expect("json")["type"],
        "microphone_disconnect"
    );
    assert_eq!(clock_jump_us(&events, 29_999_999), 0);
    assert_eq!(clock_jump_us(&events, 30_000_000), 40_000);
}

/// `soak-frame-loop`: `camera.frame_loop` is 0 by default, and a value
/// above [`MAX_FRAME_LOOP`] is refused with the field name.
#[test]
fn fr_sim_001_frame_loop_is_off_by_default_and_bounded() {
    assert_eq!(scenario(BASIC).camera.frame_loop, 0);
    let mut value: serde_json::Value = serde_json::from_str(BASIC).expect("json");
    value["camera"] = serde_json::json!({"frame_loop": 100});
    let parsed = Scenario::from_json(&value.to_string()).expect("scenario");
    assert_eq!(parsed.camera.frame_loop, 100);
    value["camera"]["frame_loop"] = serde_json::json!(MAX_FRAME_LOOP + 1);
    let error = Scenario::from_json(&value.to_string()).expect_err("refused");
    assert!(error.contains("camera.frame_loop"), "{error}");
}

/// `soak-frame-loop`: in the hold and the follow-through of each shot,
/// each frame index maps to one of the n frames from the hold start of the
/// first shot, and in the other phases to frame 0 without the target. The
/// map is a function of the scenario only (A15).
#[test]
fn fr_sim_001_frame_loop_follows_the_phase_of_each_shot() {
    let parsed = scenario(BASIC);
    let trajectory = trajectory(&parsed);
    let fps = parsed.fps;
    let first_frame = |t_us: i64| libm::ceil(t_us as f64 * fps / 1e6) as u64;
    let time = |index: u64| libm::round(index as f64 * 1e6 / fps) as i64;
    let frames = 50;
    let anchor = first_frame(trajectory.cycles()[0].hold_start_us);
    assert_eq!(trajectory.phase_at(0), Phase::OffTarget);
    for cycle in &trajectory.cycles()[..3] {
        let hold = first_frame(cycle.hold_start_us);
        for k in [0, 1, 49, 50, 51, 120] {
            let index = hold + k;
            assert_eq!(
                trajectory.loop_frame_index(fps, frames, index),
                anchor + k % frames,
                "cycle {} frame {k}",
                cycle.index
            );
        }
        let shot = first_frame(cycle.shot_us);
        let mapped = trajectory.loop_frame_index(fps, frames, shot);
        assert_eq!(trajectory.phase_at(time(mapped)), Phase::Hold);
        for t_us in [
            cycle.start_us + 1,
            cycle.approach_start_us,
            cycle.lift_end_us - 1,
        ] {
            assert_eq!(
                trajectory.loop_frame_index(fps, frames, first_frame(t_us)),
                0
            );
        }
    }
    // Without a loop each index is its own frame.
    assert_eq!(trajectory.loop_frame_index(fps, 0, 123_456), 123_456);
}

/// `thread-priority` design D5: the simulated camera renders the loop
/// frames before its first frame, so each frame that the loop gives is in
/// the list of sources.
#[test]
fn fr_sim_001_frame_loop_sources_hold_each_loop_frame() {
    let parsed = scenario(BASIC);
    let trajectory = trajectory(&parsed);
    let fps = parsed.fps;
    let frames = 50;
    let sources = trajectory.loop_frame_sources(fps, frames);
    assert_eq!(sources.len(), 51, "frame 0 and the loop frames");
    assert!(sources.windows(2).all(|pair| pair[0] < pair[1]));
    let last = libm::ceil(trajectory.cycles()[3].shot_us as f64 * fps / 1e6) as u64;
    for index in 0..last {
        let source = trajectory.loop_frame_index(fps, frames, index);
        assert!(sources.binary_search(&source).is_ok(), "frame {index}");
    }
    assert!(trajectory.loop_frame_sources(fps, 0).is_empty());
}

/// Check values of the ground truth from before the simulated sensors.
#[test]
fn fr_sen_008_a_scenario_without_sensors_keeps_its_ground_truth() {
    for (json, expected) in [
        (BASIC, 0xbf4e_1807),
        (ACCURACY, 0xed90_15f9),
        (E2E, 0x6af9_a479),
        (DEVICES, 0x1e38_a3a7),
    ] {
        let scenario = scenario(json);
        let trajectory = trajectory(&scenario);
        let sounds = scheduled_sounds(&scenario, &trajectory);
        let truth = ground_truth(
            &scenario,
            &trajectory,
            &target(),
            &sounds,
            &scenario.events,
            Some((0, scenario.duration_us(), 20_000)),
        );
        let text = serde_json::to_string(&truth).expect("json");
        assert!(!text.contains("sensors"));
        let crc = crate::sensor::wire::crc32(text.as_bytes());
        assert_eq!(crc, expected, "{}", scenario.name);
    }
}

/// Errors of the shot position over 200 or more simulated shots, sorted, mm.
/// The target is not visible when its centre is outside a 640×480 image.
fn shot_position_errors(recoil: bool, fps: i64) -> Vec<f64> {
    use crate::geometry::{shot_position, InterpolationLimits, ShotPosition, TimedSample};
    let period_us = 1_000_000 / fps;
    let limits = InterpolationLimits {
        gap_break_us: (period_us * 7 / 2).max(40_000),
        interp_max_us: period_us * 5 / 2,
    };
    let mut errors = Vec::new();
    for seed in 0..10 {
        let mut basic = scenario(BASIC);
        basic.shots.recoil = recoil;
        basic.seed = seed;
        let path = trajectory(&basic);
        for cycle in path.cycles() {
            let shot_us = cycle.shot_us;
            // The shot is at another place between two frames each time.
            let first_us = shot_us - (shot_us * 7919) % period_us - 40 * period_us;
            let samples: Vec<TimedSample> = (0..46)
                .map(|seq| (seq, first_us + seq as i64 * period_us))
                .map(|(seq, t_us)| (seq, t_us, path.aim_at(t_us)))
                .filter(|(_, _, aim)| aim.x_mm.abs() < 188.0 && aim.y_mm.abs() < 141.0)
                .map(|(seq, t_us, aim)| TimedSample {
                    seq,
                    t_us,
                    x: aim.x_mm,
                    y: aim.y_mm,
                })
                .collect();
            let truth = path.aim_at(shot_us);
            let position = shot_position(&samples, shot_us, limits, Some(1.0)).expect("samples");
            let (ShotPosition::Interpolated { x, y, .. } | ShotPosition::Approx { x, y, .. }) =
                position
            else {
                panic!("the target is visible before the shot");
            };
            errors.push(libm::hypot(x - truth.x_mm, y - truth.y_mm));
        }
    }
    assert!(errors.len() >= 200, "{} shots", errors.len());
    errors.sort_by(f64::total_cmp);
    errors
}

/// FR-SHOT-016: the muzzle flip between the shot and the next frame does not
/// move the shot. An interpolation to this frame gives a median error of
/// 9 mm at 100 fps.
#[test]
fn fr_shot_016_the_correction_keeps_recoil_out_of_the_position() {
    for (fps, median_mm, worst_mm) in [(60, 0.3, 2.5), (100, 0.15, 1.5), (200, 0.1, 1.2)] {
        let errors = shot_position_errors(true, fps);
        let (median, worst) = (errors[errors.len() / 2], errors[errors.len() - 1]);
        assert!(median <= median_mm, "{fps} fps: median {median:.2} mm");
        assert!(worst <= worst_mm, "{fps} fps: worst {worst:.2} mm");
    }
}

/// FR-SHOT-016: shots without recoil keep the interpolated position.
#[test]
fn fr_shot_016_shots_without_recoil_keep_the_interpolation() {
    for (fps, worst_mm) in [(30, 0.6), (60, 0.2), (100, 0.1), (200, 0.05)] {
        let errors = shot_position_errors(false, fps);
        let worst = errors[errors.len() - 1];
        assert!(worst <= worst_mm, "{fps} fps: worst {worst:.2} mm");
    }
}
