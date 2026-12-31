//! FR-DATA-009 (docs/19 §3.2): `oosst-station record-raw` records the raw
//! frames and the audio of the simulated devices into a dataset folder.

use std::process::Command;

const SCENARIO: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../testdata/scenarios/basic_ap10.json"
);

#[test]
fn fr_data_009_record_raw_writes_a_complete_dataset() {
    let folder = std::env::temp_dir().join(format!("oosst-record-raw-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).expect("temporary folder");
    let out = folder.join("dataset");
    let record = || {
        Command::new(env!("CARGO_BIN_EXE_oosst-station"))
            .args(["record-raw", "--out"])
            .arg(&out)
            .args(["--duration", "3", "--simulate", SCENARIO])
            .env("OOSST_HISTORY_PATH", folder.join("oosst.db"))
            .env("OOSST_SETTINGS_PATH", folder.join("station-settings.json"))
            .env("OOSST_APP_SETTINGS_PATH", folder.join("app-settings.json"))
            .env("OOSST_NO_TRAY", "1")
            .output()
            .expect("record-raw runs")
    };
    let first = record();
    assert!(first.status.success(), "{first:?}");

    let manifest: serde_json::Value = serde_json::from_str(
        &std::fs::read_to_string(out.join("manifest.json")).expect("manifest"),
    )
    .expect("json");
    assert_eq!(manifest["schema"], "oosst.dataset.v1");
    assert_eq!(manifest["complete"], true, "{manifest}");
    assert_eq!(manifest["target_id"], "issf_10m_air_pistol");
    // 3 s of the 100 fps simulated camera.
    let frames = manifest["frames"].as_u64().unwrap_or(0);
    assert!((250..=320).contains(&frames), "{manifest}");
    let rate = manifest["audio_rate"].as_u64().unwrap_or(0);
    let samples = manifest["audio"]["samples"].as_u64().unwrap_or(0);
    assert!(rate > 0, "{manifest}");
    let seconds = samples as f64 / rate as f64;
    assert!((2.5..=3.3).contains(&seconds), "{manifest}");

    // The frame stream decodes to the manifest count, in time order.
    let raw = zstd::stream::decode_all(
        std::fs::File::open(out.join("frames.raw.zst")).expect("frames file"),
    )
    .expect("zstd");
    let records = oosst_core::dataset::decode_all(&raw).expect("records");
    assert_eq!(records.len() as u64, frames);
    assert!(records.windows(2).all(|pair| pair[0].t_us < pair[1].t_us));
    assert!(records
        .iter()
        .all(|record| record.width > 0 && !record.bytes.is_empty()));
    assert!(out.join("audio.flac").is_file());

    // A second recording into the same folder must not replace the first.
    let files = || {
        [
            "manifest.json",
            "frames.raw.zst",
            "audio.flac",
            "truth.json",
        ]
        .map(|name| std::fs::read(out.join(name)).expect(name))
    };
    let before = files();
    let second = record();
    assert!(!second.status.success(), "{second:?}");
    let error = String::from_utf8_lossy(&second.stderr).into_owned();
    assert!(error.contains("Select a new folder"), "{error}");
    assert!(files() == before, "the first recording changed");
    let _ = std::fs::remove_dir_all(&folder);
}

const ACCURACY: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../testdata/scenarios/accuracy_ap10.json"
);

/// Runs the station in `home` and returns its console output.
fn station(home: &std::path::Path, args: &[&std::ffi::OsStr], env: &[(&str, &str)]) -> String {
    std::fs::create_dir_all(home).expect("station folder");
    let output = Command::new(env!("CARGO_BIN_EXE_oosst-station"))
        .args(args)
        .env("OOSST_HISTORY_PATH", home.join("oosst.db"))
        .env("OOSST_SETTINGS_PATH", home.join("station-settings.json"))
        .env("OOSST_APP_SETTINGS_PATH", home.join("app-settings.json"))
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

/// The value of `name` in the console line that starts with `prefix`.
fn count(stdout: &str, prefix: &str, name: &str) -> Option<u64> {
    let line = stdout.lines().find(|line| line.starts_with(prefix))?;
    line.split([':', ','])
        .find_map(|part| part.trim().strip_prefix(name))
        .and_then(|value| value.split_whitespace().next())
        .and_then(|value| value.parse().ok())
}

/// FR-DATA-009 "Simulated recording with a slow pipeline": `record-raw
/// --simulate` with a vision thread that takes 30 ms per frame (3 times the
/// frame period) loses no frame and no audio sample, and a replay of the
/// dataset gives the shots of the scenario ground truth.
#[test]
fn fr_data_009_simulated_recording_with_a_slow_pipeline_loses_no_data() {
    let folder = std::env::temp_dir().join(format!("oosst-record-raw-slow-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    let dataset = folder.join("dataset");
    let recorded = station(
        &folder.join("record"),
        &[
            "record-raw".as_ref(),
            "--out".as_ref(),
            dataset.as_os_str(),
            "--duration".as_ref(),
            "15".as_ref(),
            "--simulate".as_ref(),
            ACCURACY.as_ref(),
        ],
        &[("OOSST_REPLAY_VISION_DELAY_US", "30000")],
    );
    let manifest: serde_json::Value = serde_json::from_str(
        &std::fs::read_to_string(dataset.join("manifest.json")).expect("manifest"),
    )
    .expect("json");
    let summary = format!(
        "the recording has {} frames in {} s, complete {}",
        manifest["frames"], manifest["duration_s"], manifest["complete"]
    );
    assert_eq!(manifest["complete"], true, "{summary}: {manifest}");
    // The simulated camera skipped no late frame.
    assert_eq!(
        count(&recorded, "OOSST record-raw:", "late frames"),
        Some(0),
        "{summary}: {recorded}"
    );

    // Each frame of the scenario: the scenario drops no frame and has no
    // jitter, so the sequence numbers follow each other and the frame
    // times are 10 ms apart for the whole duration.
    let raw = zstd::stream::decode_all(
        std::fs::File::open(dataset.join("frames.raw.zst")).expect("frames file"),
    )
    .expect("zstd");
    let records = oosst_core::dataset::decode_all(&raw).expect("records");
    assert_eq!(
        records.len() as u64,
        manifest["frames"].as_u64().unwrap_or(0)
    );
    for pair in records.windows(2) {
        assert_eq!(pair[1].seq, pair[0].seq + 1, "{summary}");
        assert_eq!(pair[1].t_us - pair[0].t_us, 10_000, "{summary}");
    }
    let (first, last) = match (records.first(), records.last()) {
        (Some(first), Some(last)) => (first.t_us, last.t_us),
        _ => panic!("no frame: {summary}"),
    };
    assert!(last - first >= 14_990_000, "{summary}");

    // The audio covers the whole duration.
    let rate = manifest["audio_rate"].as_u64().unwrap_or(0);
    let samples = manifest["audio"]["samples"].as_u64().unwrap_or(0);
    assert!(rate > 0, "{manifest}");
    let audio_s = samples as f64 / rate as f64;
    assert!(audio_s >= 15.0, "{summary}: {manifest}");
    // One time window holds the frames and the audio (design D8), so the
    // counts do not depend on the load.
    assert_eq!((records.len(), samples), (1501, 720_000), "{summary}");
    let frame_s = (last - first) as f64 / 1e6;
    assert!(
        (audio_s - frame_s).abs() <= 0.1,
        "{audio_s} s of audio for {frame_s} s of frames; {summary}"
    );

    // A replay of the dataset gives the shots of `truth.json` within the
    // docs/19 §3.3 tolerances.
    let emit = folder.join("expected.json");
    station(
        &folder.join("replay"),
        &[
            "replay".as_ref(),
            dataset.as_os_str(),
            "--emit".as_ref(),
            emit.as_os_str(),
        ],
        &[],
    );
    let read = |path: &std::path::Path| -> oosst_core::dataset::Expected {
        serde_json::from_str(&std::fs::read_to_string(path).expect("expected")).expect("json")
    };
    let (truth, replayed) = (read(&dataset.join("truth.json")), read(&emit));
    assert!(!truth.shots.is_empty(), "no shot in 15 s: {truth:?}");
    let target = oosst_core::Target::load(include_str!(
        "../../../data/targets/issf_10m_air_pistol.json"
    ))
    .expect("target");
    let differences = oosst_core::dataset::compare(&truth, &replayed, Some(&target));
    assert!(differences.is_empty(), "{differences:?}; {summary}");
    let _ = std::fs::remove_dir_all(&folder);
}
