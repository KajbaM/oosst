//! NFR-PERF-003 (docs/05): total station CPU ≤ 35 % of one core at 100 fps
//! (MJPEG 640×480, audio on, 2 connected clients, preview off).
//!
//! The simulated camera renders its frames in the station process, which
//! costs more CPU than a real camera. So the test first records an MJPEG
//! dataset with `record-raw`, then measures the CPU of `replay`, which
//! plays the recorded frames through the live pipeline without rendering.
//! `replay` serves no HTTP, so the two clients of the requirement are not
//! part of this measurement (`openspec/GAPS.md`). The test is ignored in the
//! normal run; the nightly workflow runs it in release mode (a debug build
//! is not optimised).

#[cfg(target_os = "linux")]
#[path = "common/threads.rs"]
mod threads;

use serde_json::{json, Value};
use std::process::{Child, Command};
use std::time::{Duration, Instant};

const BASE: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../testdata/scenarios/accuracy_ap10.json"
);

fn station(folder: &std::path::Path) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_oosst-station"));
    command
        .env("OOSST_HISTORY_PATH", folder.join("oosst.db"))
        .env("OOSST_SETTINGS_PATH", folder.join("station-settings.json"))
        .env("OOSST_APP_SETTINGS_PATH", folder.join("app-settings.json"))
        .env("OOSST_NO_TRAY", "1");
    command
}

/// User plus system CPU time of a process, seconds (Linux `/proc`).
fn cpu_seconds(child: &Child) -> f64 {
    let stat = std::fs::read_to_string(format!("/proc/{}/stat", child.id())).unwrap_or_default();
    // The fields after the command name in parentheses.
    let rest = stat.rsplit(") ").next().unwrap_or_default();
    let fields: Vec<&str> = rest.split_whitespace().collect();
    let ticks = |index: usize| {
        fields
            .get(index)
            .and_then(|v| v.parse::<f64>().ok())
            .unwrap_or(0.0)
    };
    // utime and stime are fields 14 and 15 of the full line (11 and 12 here).
    let clock_ticks = 100.0;
    (ticks(11) + ticks(12)) / clock_ticks
}

#[tokio::test]
#[ignore = "release-mode CPU measurement; the nightly workflow runs it"]
async fn nfr_perf_003_station_cpu_at_100_fps_mjpeg_is_at_most_35_pct() {
    let folder = std::env::temp_dir().join(format!("oosst-cpu-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(folder.join("record")).expect("folder");
    let mut scenario: Value =
        serde_json::from_str(&std::fs::read_to_string(BASE).expect("scenario")).expect("json");
    scenario["format"] = json!("MJPEG");
    scenario["resolution"] = json!([640, 480]);
    scenario["fps"] = json!(100);
    let path = folder.join("mjpeg.json");
    std::fs::write(&path, scenario.to_string()).expect("scenario file");
    let dataset = folder.join("dataset");
    let status = station(&folder.join("record"))
        .args(["record-raw", "--out"])
        .arg(&dataset)
        .args(["--duration", "20", "--simulate"])
        .arg(&path)
        .status()
        .expect("record-raw");
    assert!(status.success());

    std::fs::create_dir_all(folder.join("replay")).expect("folder");
    let mut child = station(&folder.join("replay"))
        .arg("replay")
        .arg(&dataset)
        .arg("--emit")
        .arg(folder.join("actual.json"))
        .spawn()
        .expect("replay");
    tokio::time::sleep(Duration::from_secs(4)).await;
    // Measure 10 s in the middle of the 20 s dataset.
    #[cfg(target_os = "linux")]
    let threads0 = threads::thread_cpu(child.id());
    let (cpu0, wall0) = (cpu_seconds(&child), Instant::now());
    tokio::time::sleep(Duration::from_secs(10)).await;
    let (cpu1, wall1) = (cpu_seconds(&child), Instant::now());
    let pct = (cpu1 - cpu0) / (wall1 - wall0).as_secs_f64() * 100.0;
    eprintln!("station CPU at 100 fps MJPEG 640x480: {pct:.1} % of one core");
    // NFR-PERF-009: the CPU time of each thread kind in the window.
    #[cfg(target_os = "linux")]
    eprintln!(
        "station CPU for each thread kind:\n{}",
        threads::table(
            &threads::difference(&threads0, &threads::thread_cpu(child.id())),
            (wall1 - wall0).as_secs_f64()
        )
    );
    let _ = child.wait();
    let _ = std::fs::remove_dir_all(&folder);
    assert!(pct > 0.0, "no CPU measured");
    assert!(pct <= 35.0, "station CPU {pct:.1} % of one core");
}
