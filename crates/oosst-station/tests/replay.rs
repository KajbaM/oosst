//! FR-DATA-009 (docs/19 §3.2): `replay` plays a recorded dataset through
//! the station pipeline and emits its shots and sound decisions. Two
//! replays of one dataset agree within the docs/19 §3.3 tolerances.

use std::path::Path;
use std::process::Command;

const SCENARIO: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../testdata/scenarios/accuracy_ap10.json"
);

/// The tests of this file run one at a time. Each records with the
/// simulated devices in real time, and two recordings at the same time
/// load the CPU and can drop frames in the recording.
static SERIAL: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// Runs the station and returns its console output.
fn station_with(folder: &Path, args: &[&std::ffi::OsStr], env: &[(&str, &str)]) -> String {
    let output = Command::new(env!("CARGO_BIN_EXE_oosst-station"))
        .args(args)
        .env("OOSST_HISTORY_PATH", folder.join("oosst.db"))
        .env("OOSST_SETTINGS_PATH", folder.join("station-settings.json"))
        .env("OOSST_APP_SETTINGS_PATH", folder.join("app-settings.json"))
        .env("OOSST_NO_TRAY", "1")
        .envs(env.iter().copied())
        .output()
        .expect("station runs");
    let stdout = String::from_utf8_lossy(&output.stdout).into_owned();
    println!("{stdout}");
    assert!(
        output.status.success(),
        "{args:?}: {}\n{}",
        output.status,
        String::from_utf8_lossy(&output.stderr)
    );
    stdout
}

fn station(folder: &Path, args: &[&std::ffi::OsStr]) -> String {
    station_with(folder, args, &[])
}

/// Records a 15 s dataset of the accuracy scenario into `folder/dataset`.
fn record(folder: &Path) -> std::path::PathBuf {
    let _ = std::fs::remove_dir_all(folder);
    std::fs::create_dir_all(folder).expect("temporary folder");
    let dataset = folder.join("dataset");
    station(
        &folder.join("record"),
        &[
            "record-raw".as_ref(),
            "--out".as_ref(),
            dataset.as_os_str(),
            "--duration".as_ref(),
            "15".as_ref(),
            "--simulate".as_ref(),
            SCENARIO.as_ref(),
        ],
    );
    dataset
}

/// Replays `dataset` and returns its result and console output.
fn replay(
    folder: &Path,
    dataset: &Path,
    name: &str,
    env: &[(&str, &str)],
) -> (oosst_core::dataset::Expected, String) {
    let emit = folder.join(format!("expected-{name}.json"));
    let home = folder.join(format!("replay-{name}"));
    std::fs::create_dir_all(&home).expect("replay folder");
    let stdout = station_with(
        &home,
        &[
            "replay".as_ref(),
            dataset.as_os_str(),
            "--emit".as_ref(),
            emit.as_os_str(),
        ],
        env,
    );
    (expected(&emit), stdout)
}

/// The value of `name` in the counts line of a replay.
fn count(stdout: &str, name: &str) -> u64 {
    let line = stdout
        .lines()
        .find(|line| line.starts_with("OOSST replay counts:"))
        .expect("counts line");
    line.split([':', ','])
        .find_map(|part| part.trim().strip_prefix(name))
        .and_then(|value| value.trim().parse().ok())
        .unwrap_or_else(|| panic!("{name} in {line}"))
}

fn expected(path: &Path) -> oosst_core::dataset::Expected {
    serde_json::from_str(&std::fs::read_to_string(path).expect("expected.json")).expect("json")
}

#[test]
fn fr_data_009_replay_emits_the_shots_and_repeats_within_tolerance() {
    let _serial = SERIAL
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let folder = std::env::temp_dir().join(format!("oosst-replay-{}", std::process::id()));
    let dataset = record(&folder);
    let runs: Vec<oosst_core::dataset::Expected> = (0..2)
        .map(|run| replay(&folder, &dataset, &run.to_string(), &[]).0)
        .collect();
    let (first, second) = (&runs[0], &runs[1]);
    assert_eq!(first.schema, "oosst.expected.v1");
    assert!(!first.shots.is_empty(), "no shot in 15 s: {first:?}");
    assert!(first.sound_events.len() >= first.shots.len(), "{first:?}");
    // A synthetic recording uses the synthetic tolerances (docs/19 §3.3).
    assert_eq!(first.tolerances.position_mm, 0.05);
    assert_eq!(
        first.shots.len(),
        second.shots.len(),
        "{first:?}\n{second:?}"
    );
    for (a, b) in first.shots.iter().zip(&second.shots) {
        assert!(
            (a.t_us - b.t_us).abs() <= first.tolerances.shot_time_us,
            "{a:?} vs {b:?}"
        );
        let distance = libm::hypot(a.x_mm - b.x_mm, a.y_mm - b.y_mm);
        assert!(distance <= first.tolerances.position_mm, "{a:?} vs {b:?}");
    }
    // The replay matches the ground truth of the scenario (`truth.json`)
    // within the docs/19 §3.3 tolerances (docs/19 §3.2).
    let truth = expected(&dataset.join("truth.json"));
    assert_eq!(truth.shots.len(), first.shots.len(), "{truth:?}\n{first:?}");
    let target = oosst_core::Target::load(include_str!(
        "../../../data/targets/issf_10m_air_pistol.json"
    ))
    .expect("target");
    let differences = oosst_core::dataset::compare(&truth, first, Some(&target));
    // A recording that lost frames gives other positions than the ground
    // truth: the simulated camera of `record-raw` runs in real time
    // (openspec/GAPS.md, `fr_cap_011`). The message names the frame count.
    let manifest: serde_json::Value = serde_json::from_str(
        &std::fs::read_to_string(dataset.join("manifest.json")).expect("manifest.json"),
    )
    .expect("json");
    assert!(
        differences.is_empty(),
        "{differences:?}; the recording has {} frames in {} s, complete {}",
        manifest["frames"],
        manifest["duration_s"],
        manifest["complete"]
    );
    let _ = std::fs::remove_dir_all(&folder);
}

/// FR-DATA-009 "Replay with a slow pipeline": a vision thread that takes
/// 30 ms per frame (3 times the frame period) loses no frame and no audio
/// sample, and gives the same shots and sound decisions as a fast replay.
#[test]
fn fr_data_009_replay_with_a_slow_pipeline_gives_the_same_decisions() {
    let _serial = SERIAL
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let folder = std::env::temp_dir().join(format!("oosst-replay-slow-{}", std::process::id()));
    let dataset = record(&folder);
    let (fast, fast_out) = replay(&folder, &dataset, "fast", &[]);
    let (slow, slow_out) = replay(
        &folder,
        &dataset,
        "slow",
        &[("OOSST_REPLAY_VISION_DELAY_US", "30000")],
    );
    for stdout in [&fast_out, &slow_out] {
        assert_eq!(count(stdout, "dropped frames"), 0, "{stdout}");
        assert_eq!(count(stdout, "dropped audio samples"), 0, "{stdout}");
        assert_eq!(count(stdout, "dropped audio periods"), 0, "{stdout}");
        assert_eq!(count(stdout, "cursor jumps"), 0, "{stdout}");
    }
    assert!(!fast.shots.is_empty(), "no shot in 15 s: {fast:?}");
    let target = oosst_core::Target::load(include_str!(
        "../../../data/targets/issf_10m_air_pistol.json"
    ))
    .expect("target");
    let differences = oosst_core::dataset::compare(&fast, &slow, Some(&target));
    assert!(
        differences.is_empty(),
        "{differences:?}\n{fast:?}\n{slow:?}"
    );
    let _ = std::fs::remove_dir_all(&folder);
}

/// FR-DATA-009 "Replay with late audio": the audio of a replay starts 6 s
/// late, longer than the frame history (512 frames, 5.1 s at 100 fps). The
/// camera waits for the audio, so the first shot still finds its frames.
#[test]
fn fr_data_009_replay_with_late_audio_gives_the_same_decisions() {
    let _serial = SERIAL
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let folder = std::env::temp_dir().join(format!("oosst-replay-late-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).expect("temporary folder");
    let dataset = Path::new(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../testdata/golden/synthetic_ap10_steady"
    ));
    let (late, stdout) = replay(
        &folder,
        dataset,
        "late",
        &[("OOSST_REPLAY_AUDIO_DELAY_US", "6000000")],
    );
    for name in [
        "dropped frames",
        "dropped audio samples",
        "dropped audio periods",
        "cursor jumps",
    ] {
        assert_eq!(count(&stdout, name), 0, "{stdout}");
    }
    let target = oosst_core::Target::load(include_str!(
        "../../../data/targets/issf_10m_air_pistol.json"
    ))
    .expect("target");
    let golden = expected(&dataset.join("expected.json"));
    let differences = oosst_core::dataset::compare(&golden, &late, Some(&target));
    assert!(differences.is_empty(), "{differences:?}\n{late:?}");
    let _ = std::fs::remove_dir_all(&folder);
}
