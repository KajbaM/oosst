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
    let status = Command::new(env!("CARGO_BIN_EXE_oosst-station"))
        .args(["record-raw", "--out"])
        .arg(&out)
        .args(["--duration", "3", "--simulate", SCENARIO])
        .env("OOSST_HISTORY_PATH", folder.join("oosst.db"))
        .env("OOSST_SETTINGS_PATH", folder.join("station-settings.json"))
        .env("OOSST_APP_SETTINGS_PATH", folder.join("app-settings.json"))
        .env("OOSST_NO_TRAY", "1")
        .status()
        .expect("record-raw runs");
    assert!(status.success(), "{status}");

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
    let _ = std::fs::remove_dir_all(&folder);
}
