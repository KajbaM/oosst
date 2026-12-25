//! Tests of the simulated sensors (FR-SEN-008, docs/design/19 §4.6).

use super::scenario::{in_fault, Event, FaultDevice, Scenario};
use super::sensor_model::SensorModel;
use super::sensors::{sensor_clock_jump_us, SimSensor};
use super::trajectory::Trajectory;
use super::truth::ground_truth;
use crate::sensor::clock::{SensorClock, StreamClock};
use crate::Target;
use serde_json::{json, Value};

const SENSORS: &str = include_str!("../../../../testdata/scenarios/sensors_ap10.json");
const AP: &str = include_str!("../../../../data/targets/issf_10m_air_pistol.json");

fn patched(patch: Value) -> Result<Scenario, String> {
    let mut value: Value = serde_json::from_str(SENSORS).expect("json");
    for (key, part) in patch.as_object().expect("object") {
        value[key] = part.clone();
    }
    Scenario::from_json(&value.to_string())
}

fn load(patch: Value) -> (Scenario, Trajectory, SensorModel) {
    let scenario = patched(patch).expect("scenario");
    let target = Target::load(AP).expect("target");
    let trajectory = Trajectory::new(&scenario, target.black.diameter_mm);
    let model = SensorModel::new(&scenario, &trajectory).expect("sensors");
    (scenario, trajectory, model)
}

/// A shooter with one kind of motion.
fn only(key: &str, mm: f64) -> Value {
    let mut shooter = json!({
        "hold_sigma_mm": 0, "tremor_mm": 0, "pulse_mm": 0, "breath_mm": 0,
        "flinch_mm": 0, "corrections_per_s": 0
    });
    shooter[key] = json!(mm);
    json!({ "shooter": shooter })
}

#[test]
fn fr_sen_008_the_same_seed_gives_the_same_samples() {
    let run = |patch: Value, backwards: bool| {
        let (_, _, model) = load(patch);
        let mut order: Vec<u64> = (0..30_000).step_by(7).collect();
        if backwards {
            order.reverse();
        }
        let mut samples: Vec<_> = order
            .iter()
            .map(|&index| {
                (
                    model.imu_sample(index).expect("imu"),
                    model.force_sample(index).expect("force"),
                    model.resp_sample(index).expect("resp"),
                )
            })
            .collect();
        if backwards {
            samples.reverse();
        }
        (samples, model.beats(0, 120_000_000))
    };
    let first = run(json!({}), false);
    // The order of the calls does not change a sample.
    assert_eq!(first, run(json!({}), true));
    let other = run(json!({"seed": 43}), false);
    assert_ne!(first.0, other.0);
    assert_ne!(first.1, other.1);
}

#[test]
fn fr_sen_008_beats_are_the_pulse_of_the_aim_trace() {
    let (scenario, trajectory, model) = load(only("pulse_mm", 1.0));
    let beats = model.beats(0, scenario.duration_us());
    for pair in beats.windows(2) {
        let rr_ms = (pair[1].t_us - pair[0].t_us) as f64 / 1000.0;
        assert_eq!(pair[1].rr_ms, rr_ms, "no beat is lost or added");
        assert!((400.0..1500.0).contains(&rr_ms), "RR {rr_ms} ms");
    }
    let mut checked = 0;
    for cycle in trajectory.cycles() {
        for beat in model.beats(cycle.hold_start_us, cycle.follow_end_us) {
            // The pulse moves the aim from its centre at each beat.
            let aim = trajectory.aim_at(beat.t_us);
            assert!(libm::hypot(aim.x_mm, aim.y_mm) < 1e-4, "{aim:?}");
            checked += 1;
        }
        // The rate of the sensor is the rate of the last 8 beats.
        let bpm = model.bpm(cycle.shot_us);
        assert!((40.0..150.0).contains(&bpm), "{bpm} beats/min");
        assert_eq!(
            f64::from(model.bpm_record(cycle.shot_us).bpm),
            libm::round(bpm)
        );
    }
    assert!(checked > 30, "{checked} beats in the holds");
    // Intervals that touch give each beat once.
    let mut parts = Vec::new();
    for k in 0..1200 {
        parts.extend(model.beats(k * 100_000, (k + 1) * 100_000));
    }
    assert_eq!(parts, beats);
}

#[test]
fn fr_sen_008_the_breath_is_the_breath_of_the_aim_trace() {
    let (scenario, trajectory, model) = load(only("breath_mm", 3.0));
    for cycle in trajectory.cycles() {
        let mut t_us = cycle.hold_start_us;
        while t_us < cycle.follow_end_us {
            let breath = model.breath(t_us);
            let aim = trajectory.aim_at(t_us);
            assert!((aim.y_mm - 3.0 * breath.position).abs() < 1e-6);
            t_us += 50_000;
        }
        // The shooter holds the breath at the shot and breathes before.
        assert!(model.breath(cycle.shot_us).depth < 0.1);
        assert_eq!(model.breath(cycle.hold_start_us - 1).depth, 1.0);
    }
    // No step in the signal, also between two shots.
    let mut last = model.breath(0).position;
    for t_us in (10_000..scenario.duration_us()).step_by(10_000) {
        let position = model.breath(t_us).position;
        assert!((position - last).abs() < 0.05, "step at {t_us} µs");
        last = position;
        let rate = model.resp_rate_record(t_us).per_min;
        assert!((5.0..40.0).contains(&rate), "{rate} breaths/min");
    }
    let (t_us, value) = model.resp_sample(250).expect("sample");
    assert_eq!(t_us, 10_000_000);
    assert!((f64::from(value) - model.breath(t_us).position).abs() < 0.06);
}

#[test]
fn fr_sen_008_the_trigger_breaks_at_the_shot() {
    let (scenario, trajectory, model) = load(json!({}));
    let mut last = model.force_n(0);
    assert_eq!(last, 0.0);
    for t_us in (1000..scenario.duration_us()).step_by(1000) {
        let force = model.force_n(t_us);
        assert!((0.0..=6.5).contains(&force), "{force} N");
        assert!((force - last).abs() < 0.6, "step at {t_us} µs");
        last = force;
    }
    for cycle in trajectory.cycles() {
        assert_eq!(model.force_n(cycle.shot_us), 5.0);
        assert!(model.force_n(cycle.shot_us - 100_000) >= 3.5);
        assert!(model.force_n(cycle.shot_us + 5_000) < 3.6);
        assert_eq!(model.force_n(cycle.hold_start_us), 0.0);
        assert_eq!(model.force_n(cycle.follow_end_us), 0.0);
    }
}

#[test]
fn fr_sen_008_the_angular_rate_is_the_motion_of_the_aim() {
    let mut patch = only("hold_sigma_mm", 4.0);
    patch["sensors"] = json!({"imu": {
        "acc_noise_g": 0, "gyro_noise_dps": 0, "shock_g": 0, "cant_deg": 10
    }});
    let (_, trajectory, model) = load(patch);
    let imu = model.sensors().imu.clone().expect("imu");
    let shot_us = trajectory.cycles()[0].shot_us;
    let first = shot_us as u64 / 1000 - 1000;
    let mut angle = [0.0; 3];
    for index in first..first + 1000 {
        let (_, record) = model.imu_sample(index).expect("imu");
        for (sum, counts) in angle.iter_mut().zip(record.gyro) {
            *sum += f64::from(counts) / imu.gyro_lsb_per_dps() / 1000.0;
        }
    }
    let half = |index: u64| trajectory.aim_at(index as i64 * 1000 - 500);
    let (from, to) = (half(first), half(first + 1000));
    let degrees = |mm: f64| (mm / 10_000.0).to_degrees();
    let (right, up) = (degrees(to.x_mm - from.x_mm), degrees(to.y_mm - from.y_mm));
    let (sin, cos) = (
        libm::sin(10_f64.to_radians()),
        libm::cos(10_f64.to_radians()),
    );
    // One count is 0.0076 °/s, so the sum of 1 s is exact to 0.004°.
    assert_eq!(angle[0], 0.0);
    assert!((angle[1] - (-up * cos - right * sin)).abs() < 0.004);
    assert!((angle[2] - (up * sin - right * cos)).abs() < 0.004);
    // Gravity gives the cant.
    let (_, record) = model.imu_sample(first).expect("imu");
    let cant = libm::atan2(f64::from(record.acc[1]), f64::from(record.acc[2]));
    assert!((cant.to_degrees() - 10.0).abs() < 0.01);
}

#[test]
fn fr_sen_008_the_release_shocks_the_imu_and_the_range_is_kept() {
    let (_, trajectory, model) = load(json!({"sensors": {"imu": {"shock_g": 50}}}));
    let shot = trajectory.cycles()[0].shot_us as u64 / 1000;
    let peak = |from: u64| {
        (from..from + 5)
            .map(|index| model.imu_sample(index).expect("imu").1.acc[0])
            .max()
    };
    assert!(peak(shot - 100) < Some(200));
    assert_eq!(peak(shot), Some(i16::MAX));
}

#[test]
fn fr_sen_008_a_script_has_sensors_too() {
    let (_, trajectory, model) = load(json!({
        "duration_s": 10,
        "shots": {"count": 2},
        "script": {
            "path": [{"t_s": 0, "x_mm": 1, "y_mm": 2}],
            "shots": [{"t_s": 4}, {"t_s": 4.2}]
        }
    }));
    let beats = model.beats(0, 10_000_000);
    assert_eq!(beats.len(), 12, "72 beats/min");
    for cycle in trajectory.cycles() {
        assert_eq!(model.force_n(cycle.shot_us), 5.0);
    }
    assert_eq!(model.breath(5_000_000).depth, 1.0);
}

#[test]
fn fr_sen_008_the_ground_truth_has_beats_breath_and_force() {
    let (scenario, trajectory, model) = load(json!({}));
    let target = Target::load(AP).expect("target");
    let shot_us = trajectory.cycles()[0].shot_us;
    let path = Some((shot_us - 100_000, shot_us, 1000));
    let truth = ground_truth(&scenario, &trajectory, &target, &[], &[], path);
    let sensors = truth.sensors.expect("sensors");
    let beats = model.beats(0, scenario.duration_us());
    assert_eq!(sensors.beats_us.len(), beats.len());
    assert_eq!(sensors.beats_us[5], beats[5].t_us);
    let path = sensors.path.expect("path");
    assert_eq!(path.breath_phase.len(), 101);
    assert_eq!(path.breath_phase[100], model.breath(shot_us).phase);
    assert_eq!(path.breath_depth[100], model.breath(shot_us).depth);
    assert_eq!(path.force_n[100], 5.0);
}

#[test]
fn fr_sen_008_faults_act_on_one_sensor_or_on_all() {
    let scenario = patched(json!({"events": [
        {"t_s": 1, "type": "sensor_disconnect", "duration_s": 2, "sensor": "imu"},
        {"t_s": 5, "type": "sensor_drop", "duration_s": 1},
        {"t_s": 8, "type": "sensor_clock_jump", "jump_ms": -250, "sensor": "trigger_force"}
    ]}))
    .expect("scenario");
    let events = &scenario.events;
    let link = |t_us, sensor| in_fault(events, t_us, FaultDevice::SensorLink(sensor));
    let samples = |t_us, sensor| in_fault(events, t_us, FaultDevice::SensorSamples(sensor));
    assert!(link(1_000_000, SimSensor::Imu) && !link(3_000_000, SimSensor::Imu));
    assert!(!link(1_000_000, SimSensor::Hr) && !samples(1_000_000, SimSensor::Imu));
    assert!(samples(5_500_000, SimSensor::Hr) && samples(5_500_000, SimSensor::Imu));
    assert!(!in_fault(events, 1_500_000, FaultDevice::Camera));
    let jump = |t_us, sensor| sensor_clock_jump_us(events, sensor, t_us);
    assert_eq!(jump(7_999_999, SimSensor::TriggerForce), 0);
    assert_eq!(jump(8_000_000, SimSensor::TriggerForce), -250_000);
    assert_eq!(jump(8_000_000, SimSensor::Imu), 0);
    assert_eq!(events[0].t_us(), 1_000_000);
    let json = serde_json::to_value(events).expect("json");
    let back: Vec<Event> = serde_json::from_value(json).expect("events");
    assert_eq!(&back, events);
}

#[test]
fn fr_sen_008_wrong_values_are_refused() {
    for (sensors, text) in [
        (json!({"imu": {"rate_hz": 0}}), "sensors.imu.rate_hz"),
        (
            json!({"trigger_force": {"first_stage_n": 9}}),
            "first_stage_n",
        ),
        (json!({"drift_ppm": 900}), "sensors.drift_ppm"),
        (json!({"ecg": {}}), "unknown field"),
    ] {
        let error = patched(json!({ "sensors": sensors })).expect_err("refused");
        assert!(error.contains(text), "{error}");
    }
}

#[test]
fn fr_sen_008_the_clock_model_follows_a_simulated_device() {
    let (scenario, _, model) = load(json!({}));
    let sensors = model.sensors();
    let mut clock = SensorClock::new();
    let mut stream = StreamClock::default();
    let mut segment = None;
    let mut worst_us = 0;
    for frame in 0..6000_u64 {
        // One frame of 10 samples each 10 ms.
        let first_us = frame as i64 * 10_000;
        let last_us = first_us + 9_000;
        let device = |t_us| sensors.device_us(&scenario.events, SimSensor::Imu, t_us);
        let arrival_us = last_us + sensors.latency_us(scenario.seed, SimSensor::Imu, frame);
        clock.arrival(device(last_us), arrival_us);
        let (first, last) = (device(first_us), device(last_us));
        segment = stream.frame(&clock, first, last, arrival_us).or(segment);
        if frame > 500 {
            let used = segment.as_ref().expect("segment");
            worst_us = worst_us.max((used.time_us(first as i64) - first_us).abs());
        }
    }
    // Arrivals alone cannot show the shortest delay of 2 ms.
    assert!(worst_us < 2_500, "{worst_us} µs");
}
