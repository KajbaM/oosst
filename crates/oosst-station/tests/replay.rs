//! FR-DATA-009 (docs/19 §3.2): `replay` plays a recorded dataset through
//! the station pipeline and emits its shots and sound decisions. Two
//! replays of one dataset agree within the docs/19 §3.3 tolerances.

use std::path::Path;
use std::process::Command;

const SCENARIO: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../testdata/scenarios/accuracy_ap10.json"
);

fn station(folder: &Path, args: &[&std::ffi::OsStr]) {
    let status = Command::new(env!("CARGO_BIN_EXE_oosst-station"))
        .args(args)
        .env("OOSST_HISTORY_PATH", folder.join("oosst.db"))
        .env("OOSST_SETTINGS_PATH", folder.join("station-settings.json"))
        .env("OOSST_APP_SETTINGS_PATH", folder.join("app-settings.json"))
        .env("OOSST_NO_TRAY", "1")
        .status()
        .expect("station runs");
    assert!(status.success(), "{args:?}: {status}");
}

fn expected(path: &Path) -> oosst_core::dataset::Expected {
    serde_json::from_str(&std::fs::read_to_string(path).expect("expected.json")).expect("json")
}

#[test]
fn fr_data_009_replay_emits_the_shots_and_repeats_within_tolerance() {
    let folder = std::env::temp_dir().join(format!("oosst-replay-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).expect("temporary folder");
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
    let runs: Vec<oosst_core::dataset::Expected> = (0..2)
        .map(|run| {
            let emit = folder.join(format!("expected-{run}.json"));
            let home = folder.join(format!("replay-{run}"));
            std::fs::create_dir_all(&home).expect("replay folder");
            station(
                &home,
                &[
                    "replay".as_ref(),
                    dataset.as_os_str(),
                    "--emit".as_ref(),
                    emit.as_os_str(),
                ],
            );
            expected(&emit)
        })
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
    // The replay finds the shots of the ground truth (`truth.json`) at their
    // times (docs/19 §3.3: ±0.5 ms). The positions differ from the truth by
    // about 0.35 mm, more than the 0.05 mm tolerance: `openspec/GAPS.md`
    // records this, and the golden gate keeps the full comparison.
    let truth = expected(&dataset.join("truth.json"));
    assert_eq!(truth.shots.len(), first.shots.len(), "{truth:?}\n{first:?}");
    for (want, got) in truth.shots.iter().zip(&first.shots) {
        assert!(
            (got.t_us - want.t_us).abs() <= truth.tolerances.shot_time_us,
            "{want:?} vs {got:?}"
        );
    }
    let _ = std::fs::remove_dir_all(&folder);
}
