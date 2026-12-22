//! Storage locations (docs/16 §2, NFR-INST-007, FR-SET-001): the portable
//! mode keeps the settings and the library in `data/` beside the
//! executable, and `station.data_dir` moves the library. The test runs a
//! copy of the station binary without the `OOSST_*_PATH` overrides, with
//! the OS folders in a temporary folder (XDG and `HOME`, or `APPDATA` and
//! `LOCALAPPDATA` on Windows).

mod common;

use common::{free_port, http, json_request, APP_FOLDER};
use serde_json::json;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

fn station(exe: &Path, os: &Path, port: u16, args: &[&str]) -> Child {
    Command::new(exe)
        .args(["--no-tray", "--no-open", "--port", &port.to_string()])
        .args(args)
        .env_remove("OOSST_PORT")
        .env_remove("OOSST_HISTORY_PATH")
        .env_remove("OOSST_SETTINGS_PATH")
        .env_remove("OOSST_APP_SETTINGS_PATH")
        .env_remove("APPIMAGE")
        .env("XDG_CONFIG_HOME", os.join("config"))
        .env("XDG_DATA_HOME", os.join("data"))
        .env("HOME", os)
        .env("APPDATA", os.join("config"))
        .env("LOCALAPPDATA", os.join("data"))
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .expect("station")
}

async fn library_path(port: u16) -> PathBuf {
    let deadline = Instant::now() + Duration::from_secs(30);
    while http(port, "GET", "/api/v1/info", None).await.is_err() {
        assert!(Instant::now() < deadline, "the station does not answer");
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    let (status, doc) = json_request(port, "GET", "/api/v1/data", None).await;
    assert_eq!(status, 200, "{doc}");
    PathBuf::from(doc["library_path"].as_str().expect("library path"))
}

fn stop(mut child: Child) {
    let _ = child.kill();
    let _ = child.wait();
}

#[tokio::test]
async fn nfr_inst_007_fr_set_001_portable_mode_and_data_dir() {
    let root = std::env::temp_dir().join(format!("oosst-locations-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let (bin, os) = (root.join("bin"), root.join("os"));
    std::fs::create_dir_all(&bin).expect("bin folder");
    std::fs::create_dir_all(&os).expect("os folder");
    let config = os.join("config").join(APP_FOLDER);
    let exe = bin.join(format!("oosst-station{}", std::env::consts::EXE_SUFFIX));
    std::fs::copy(env!("CARGO_BIN_EXE_oosst-station"), &exe).expect("copy station");

    // Default: the OS data folder.
    let port = free_port();
    let child = station(&exe, &os, port, &[]);
    assert_eq!(
        library_path(port).await,
        os.join("data").join(APP_FOLDER).join("oosst.db")
    );
    stop(child);

    // --portable: the settings and the library in data/ beside the binary.
    let port = free_port();
    let child = station(&exe, &os, port, &["--portable"]);
    assert_eq!(library_path(port).await, bin.join("data/oosst.db"));
    let (status, body) = json_request(
        port,
        "PATCH",
        "/api/v1/settings/app",
        Some(json!({"station": {"lane_number": 7}})),
    )
    .await;
    assert_eq!(status, 200, "{body}");
    stop(child);
    assert!(bin.join("data/settings.v2.json").is_file());
    assert!(!config.join("settings.v2.json").exists());

    // station.data_dir in the OS settings moves the library. A version 1
    // file without a version 2 file is read (change `simple-shot-trigger`).
    let chosen = root.join("chosen");
    std::fs::create_dir_all(&config).expect("config folder");
    std::fs::write(
        config.join("settings.v1.json"),
        json!({"schema": "oosst.settings.v1", "settings": {
            "station": {"data_dir": chosen.display().to_string()}
        }})
        .to_string(),
    )
    .expect("settings file");
    let port = free_port();
    let child = station(&exe, &os, port, &[]);
    assert_eq!(library_path(port).await, chosen.join("oosst.db"));
    stop(child);

    // station.portable moves only the library; the settings stay.
    std::fs::write(
        config.join("settings.v1.json"),
        json!({"schema": "oosst.settings.v1", "settings": {"station": {"portable": true}}})
            .to_string(),
    )
    .expect("settings file");
    let port = free_port();
    let child = station(&exe, &os, port, &[]);
    assert_eq!(library_path(port).await, bin.join("data/oosst.db"));
    stop(child);
    let _ = std::fs::remove_dir_all(&root);
}

/// Runs the station with `args` and without the `OOSST_*_PATH` overrides.
/// The OS folders are in `os`, and the temporary folder is `temporary`.
fn dataset_run(os: &Path, temporary: &Path, args: &[&std::ffi::OsStr]) {
    let output = Command::new(env!("CARGO_BIN_EXE_oosst-station"))
        .args(args)
        .env_remove("OOSST_HISTORY_PATH")
        .env_remove("OOSST_SETTINGS_PATH")
        .env_remove("OOSST_APP_SETTINGS_PATH")
        .env_remove("APPIMAGE")
        .env("OOSST_NO_TRAY", "1")
        .env("XDG_CONFIG_HOME", os.join("config"))
        .env("XDG_DATA_HOME", os.join("data"))
        .env("HOME", os)
        .env("APPDATA", os.join("config"))
        .env("LOCALAPPDATA", os.join("data"))
        .env("TMPDIR", temporary)
        .env("TMP", temporary)
        .env("TEMP", temporary)
        .output()
        .expect("station runs");
    assert!(
        output.status.success(),
        "{args:?}: {}\n{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
}

#[test]
fn fr_data_009_dataset_runs_do_not_change_the_library_of_the_user() {
    let root = std::env::temp_dir().join(format!("oosst-dataset-run-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let (os, temporary) = (root.join("os"), root.join("tmp"));
    std::fs::create_dir_all(&os).expect("os folder");
    std::fs::create_dir_all(&temporary).expect("temporary folder");
    let (dataset, emit) = (root.join("dataset"), root.join("actual.json"));
    let scenario = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../testdata/scenarios/accuracy_ap10.json"
    );
    dataset_run(
        &os,
        &temporary,
        &[
            "record-raw".as_ref(),
            "--out".as_ref(),
            dataset.as_os_str(),
            "--duration".as_ref(),
            "3".as_ref(),
            "--simulate".as_ref(),
            scenario.as_ref(),
        ],
    );
    dataset_run(
        &os,
        &temporary,
        &[
            "replay".as_ref(),
            dataset.as_os_str(),
            "--emit".as_ref(),
            emit.as_os_str(),
        ],
    );
    assert!(emit.is_file());
    let entries = |folder: &Path| -> Vec<PathBuf> {
        std::fs::read_dir(folder)
            .expect("folder")
            .map(|entry| entry.expect("entry").path())
            .collect()
    };
    // No settings file and no library in the folders of the user.
    assert_eq!(entries(&os), Vec::<PathBuf>::new());
    // The runs deleted their temporary folders.
    assert_eq!(entries(&temporary), Vec::<PathBuf>::new());
    let _ = std::fs::remove_dir_all(&root);
}
