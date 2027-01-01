//! The upgrade from each published release (NFR-DATA-001, NFR-DATA-002,
//! docs/19 §2.10).
//!
//! `testdata/releases/<version>/` has the library, the settings files and a
//! session file that the released program wrote, and `expected.json`: the
//! facts that the same program gave over the REST API. The script
//! `tools/release-fixture/make_fixture.py` makes one folder. This test
//! starts the current station with a copy of each folder and compares the
//! facts. A fact is a complete answer of the released station, so a lost or
//! different value fails, also in a field that this file does not name.

mod common;

use common::{http, request, start_isolated, Station};
use oosst_core::settings::Settings;
use serde_json::{json, Map, Value};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

const SCENARIO: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../testdata/scenarios/basic_ap10.json"
);

/// The settings that have no value any more, with the reason. Only the
/// project owner retires a setting (`oosst_core::settings::RETIRED_KEYS`).
const RETIRED: [(&str, &str); 7] = [
    ("lens.k1", "FR-CAL-008 removed on 2026-12-15 (docs/21 §12)"),
    (
        "lens.focal_px",
        "FR-CAL-008 removed on 2026-12-15 (docs/21 §12)",
    ),
    (
        "d4.enabled",
        "FR-DET-004 removed on 2026-12-15 (docs/21 §12)",
    ),
    (
        "network.https",
        "FR-NET-007 removed on 2026-12-15 (docs/21 §12)",
    ),
    (
        "calibration.scale_ema_alpha",
        "removed on 2027-01-01: no part of the station read it",
    ),
    (
        "calibration.reference_px",
        "removed on 2027-01-01: no control set it",
    ),
    (
        "shot.delay_us.cartridge",
        "one delay for live shots: the gun type of the profile selects `air`",
    ),
];

/// The settings with a new name and the same value (docs/14 appendix A,
/// "Conversion"). The newest session of the profile has the fire mode `air`.
const RENAMED: [(&str, &str); 8] = [
    ("shot.delay_us.air", "shot.delay_us.live"),
    ("shot.gates.air.G1", "shot.gates.session"),
    ("shot.gates.air.G2", "shot.gates.level"),
    ("shot.gates.air.G3", "shot.gates.refractory"),
    ("shot.gates.air.G4", "shot.gates.aiming"),
    ("shot.gates.air.G5", "shot.gates.relative_level"),
    ("shot.gates.air.G6", "shot.gates.fingerprint"),
    ("shot.gates.cartridge.G7", "shot.gates.recoil"),
];

/// The settings in camera pixels that are now in % of the image width
/// (FR-DET-008).
const PERCENT_OF_WIDTH: [(&str, &str); 4] = [
    ("gate.jump_px", "gate.jump_pct"),
    ("d1.r_min_px", "d1.r_min_pct"),
    ("d1.r_max_px", "d1.r_max_pct"),
    ("d2.inlier_tol_px", "d2.inlier_tol_pct"),
];

/// The image width of the saved mode of the simulated camera, px.
const CAMERA_WIDTH: f64 = 640.0;
/// The image width of the camera mode of the second equipment profile, px.
const SECOND_WIDTH: f64 = 1280.0;

/// The largest difference of a position that the station calculates again
/// from the raw detection, mm. The stored centre of the disc is in `f32`
/// (docs/16 §5.3): at 512 px or less, the rounding is 1.5e-5 px in each
/// direction, which is 1e-5 mm at 1.7 px/mm. Both ends of the interpolation
/// and the zero of the correction have this rounding. The score uses steps
/// of 1e-3 mm.
const POSITION_TOLERANCE_MM: f64 = 5e-5;

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// One folder of `testdata/releases`.
struct Fixture {
    version: String,
    folder: PathBuf,
    expected: Value,
}

fn fixtures() -> Vec<Fixture> {
    let mut folders: Vec<PathBuf> = std::fs::read_dir(root().join("testdata/releases"))
        .expect("testdata/releases")
        .map(|entry| entry.expect("entry").path())
        .filter(|path| path.is_dir())
        .collect();
    folders.sort();
    folders.into_iter().map(Fixture::read).collect()
}

impl Fixture {
    fn read(folder: PathBuf) -> Self {
        let text = std::fs::read(folder.join("expected.json")).expect("expected.json");
        let expected: Value = serde_json::from_slice(&text).expect("JSON");
        assert_eq!(expected["schema"], "oosst.release_fixture.v1");
        let version = text_of(&expected["version"]).to_owned();
        assert!(folder.ends_with(&version), "{}", folder.display());
        Self {
            version,
            folder,
            expected,
        }
    }

    fn unpacked(&self, name: &str) -> Vec<u8> {
        let file = std::fs::File::open(self.folder.join(name)).expect("packed file");
        zstd::decode_all(file).expect("zstd data")
    }

    /// Copies the files of the user to a new folder.
    fn install(&self) -> PathBuf {
        let folder = new_folder(&self.version);
        std::fs::write(folder.join("oosst.db"), self.unpacked("oosst.db.zst")).expect("library");
        let settings = ["settings.v2.json", "settings.v1.json"]
            .map(|name| self.folder.join(name))
            .into_iter()
            .find(|path| path.is_file())
            .expect("settings file");
        std::fs::copy(settings, folder.join("app-settings.json")).expect("settings");
        std::fs::copy(
            self.folder.join("station-settings.v1.json"),
            folder.join("station-settings.json"),
        )
        .expect("camera settings");
        folder
    }

    /// True when the station calculates the derived values of the stored
    /// sessions again (FR-SCO-009): another core version made them.
    fn is_recomputed(&self) -> bool {
        self.version != env!("CARGO_PKG_VERSION")
    }
}

fn new_folder(name: &str) -> PathBuf {
    let id = uuid::Uuid::now_v7();
    let folder = std::env::temp_dir().join(format!("oosst-upgrade-{name}-{id}"));
    std::fs::create_dir_all(&folder).expect("folder");
    folder
}

async fn start(folder: &Path) -> Station {
    start_isolated(folder, &["--simulate", SCENARIO]).await
}

async fn get(port: u16, path: &str) -> Value {
    request(port, "GET", &format!("/api/v1{path}"), None).await
}

fn text_of(value: &Value) -> &str {
    value.as_str().unwrap_or_else(|| panic!("no text: {value}"))
}

fn list(value: &Value) -> &Vec<Value> {
    value
        .as_array()
        .unwrap_or_else(|| panic!("no list: {value}"))
}

/// Adds a text for each value of `expected` that `actual` does not have. A
/// new field of an object is not a difference.
fn differences(path: &str, expected: &Value, actual: &Value, found: &mut Vec<String>) {
    match (expected, actual) {
        (Value::Object(expected), Value::Object(actual)) => {
            for (name, value) in expected {
                let path = format!("{path}.{name}");
                match actual.get(name) {
                    Some(actual) => differences(&path, value, actual, found),
                    None => found.push(format!("{path}: {value} is missing")),
                }
            }
        }
        (Value::Array(expected), Value::Array(actual)) if expected.len() == actual.len() => {
            for (index, (expected, actual)) in expected.iter().zip(actual).enumerate() {
                differences(&format!("{path}[{index}]"), expected, actual, found);
            }
        }
        (Value::Number(a), Value::Number(b)) if a.as_f64() == b.as_f64() => {}
        _ if expected == actual => {}
        _ => found.push(format!("{path}: {expected} is now {actual}")),
    }
}

fn sha256(bytes: &[u8]) -> Value {
    let sha256: String = Sha256::digest(bytes)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect();
    json!({"bytes": bytes.len(), "sha256": sha256})
}

/// The chunks of a stream without the derived values: x and y of each
/// `aim.v1` record are 0, as in `recorded_bytes` of the script.
fn recorded_bytes(kind: &str, mut data: Vec<u8>) -> Vec<u8> {
    const LENGTH: usize = 4;
    const HEADER: usize = 32;
    const RECORD: usize = 28;
    if kind != "aim.v1" {
        return data;
    }
    let sizes: Vec<usize> = oosst_core::stream::split_chunks(&data)
        .expect("chunks")
        .iter()
        .map(|chunk| chunk.len())
        .collect();
    let mut start = 0;
    for size in sizes {
        let chunk = &mut data[start + LENGTH..start + LENGTH + size];
        for record in chunk[HEADER..].as_chunks_mut::<RECORD>().0 {
            record[4..12].fill(0);
        }
        start += LENGTH + size;
    }
    data
}

/// The facts of one session, as `session_facts` of the script makes them.
async fn session_facts(port: u16, id: &str) -> Value {
    let base = format!("/sessions/{id}");
    let mut facts = json!({
        "session": get(port, &base).await,
        "shots": get(port, &format!("{base}/shots?include_deleted=true")).await,
        "sound_events": get(port, &format!("{base}/sound-events")).await,
        "detail": get(port, &format!("/history/sessions/{id}")).await,
    });
    for name in [
        "series",
        "phases",
        "episodes",
        "annotations",
        "audit",
        "streams",
    ] {
        facts[name] = get(port, &format!("{base}/{name}")).await;
    }
    let bytes = async |path: String| {
        let (status, bytes) = http(port, "GET", &format!("/api/v1{base}/{path}"), None)
            .await
            .expect("answer");
        assert_eq!(status, 200, "{path}");
        bytes
    };
    let mut chunks = Map::new();
    for stream in list(&facts["streams"]) {
        let id = text_of(&stream["id"]);
        let data = bytes(format!("streams/{id}/chunks")).await;
        let data = recorded_bytes(text_of(&stream["kind"]), data);
        chunks.insert(id.to_owned(), sha256(&data));
    }
    let mut attachments = Map::new();
    for event in list(&facts["sound_events"]) {
        if let Some(id) = event["snippet_attachment_id"].as_str() {
            let data = bytes(format!("attachments/{id}")).await;
            attachments.insert(id.to_owned(), sha256(&data));
        }
    }
    facts["chunks"] = chunks.into();
    facts["attachments"] = attachments.into();
    facts
}

/// Removes `name` from an object of the facts and gives its value.
fn take(value: &mut Value, name: &str) -> Value {
    value
        .as_object_mut()
        .and_then(|object| object.remove(name))
        .unwrap_or(Value::Null)
}

/// Compares the values that a recompute calculates again, and removes them
/// from `expected` (FR-SCO-009, docs/16 §6). Each score and each total stays
/// in `expected`, so [`differences`] compares them exactly. The metrics
/// follow the formulas of the current version, so each metric must be
/// there, but its value can change.
fn take_derived(path: &str, expected: &mut Value, actual: &mut Value, found: &mut Vec<String>) {
    let old = take(&mut expected["session"], "computed_with");
    let now = &actual["session"]["computed_with"];
    if *now != json!(env!("CARGO_PKG_VERSION")) {
        found.push(format!("{path}: computed_with {old} is now {now}"));
    }
    // The recompute writes its own entry after the former entries.
    let count = list(&expected["audit"]).len();
    if let Some(entries) = actual["audit"].as_array_mut() {
        let added = entries.split_off(count.min(entries.len()));
        // One recompute for an upgrade, also after more starts.
        if added.len() > 1 {
            found.push(format!("{path}: {} new audit entries", added.len()));
        }
        for entry in added {
            let reference = entry["ref"].as_str().unwrap_or_default();
            if entry["action"] != "rescore" || !reference.starts_with("recompute:") {
                found.push(format!("{path}: new audit entry {entry}"));
            }
        }
    }
    let shots = expected["shots"].as_array_mut().expect("shots");
    for (index, shot) in shots.iter_mut().enumerate() {
        let path = format!("{path}.shots[{index}]");
        let actual = &actual["shots"][index];
        for (name, value) in take(shot, "metrics").as_object().expect("metrics") {
            if actual["metrics"][name].is_number() != value.is_number() {
                found.push(format!("{path}.metrics.{name}: {value} is missing"));
            }
        }
        for name in ["x_mm", "y_mm", "dist_mm"] {
            let old = take(shot, name);
            let now = &actual[name];
            let equal = match (old.as_f64(), now.as_f64()) {
                (Some(old), Some(now)) => (old - now).abs() <= POSITION_TOLERANCE_MM,
                _ => old == *now,
            };
            if !equal {
                found.push(format!("{path}.{name}: {old} is now {now}"));
            }
        }
        // These values follow from the position and from the samples.
        take(shot, "direction_deg");
        take(shot, "interp");
    }
}

/// Removes the values that the station calculates for each answer and does
/// not store, and the state of the controls. Such a value must be there.
fn take_calculated(path: &str, expected: &mut Value, actual: &Value, found: &mut Vec<String>) {
    for name in ["analysis", "timing"] {
        let value = take(&mut expected["detail"], name);
        if actual["detail"][name].is_null() != value.is_null() {
            found.push(format!("{path}.detail.{name}: {value} is missing"));
        }
    }
    for name in ["actions", "timer"] {
        take(&mut expected["detail"]["snapshot"], name);
    }
    let episodes = expected["episodes"].as_array_mut().expect("episodes");
    for (index, episode) in episodes.iter_mut().enumerate() {
        let metrics = take(episode, "metrics");
        if actual["episodes"][index]["metrics"].is_null() != metrics.is_null() {
            found.push(format!(
                "{path}.episodes[{index}].metrics: {metrics} is missing"
            ));
        }
    }
}

/// Compares one stored session with its facts.
async fn compare_session(
    fixture: &Fixture,
    port: u16,
    path: &str,
    facts: &Value,
    found: &mut Vec<String>,
) {
    let mut expected = facts.clone();
    let mut actual = session_facts(port, text_of(&expected["session"]["id"])).await;
    if fixture.is_recomputed() {
        take_derived(path, &mut expected, &mut actual, found);
    }
    take_calculated(path, &mut expected, &actual, found);
    differences(path, &expected, &actual, found);
}

/// Waits until the station calculated each stored session again. It does
/// this after the start, one session at a time (FR-SCO-009).
async fn wait_for_recompute(fixture: &Fixture, port: u16) {
    let deadline = Instant::now() + Duration::from_secs(60);
    for facts in list(&fixture.expected["sessions"]) {
        let path = format!("/sessions/{}", text_of(&facts["session"]["id"]));
        while get(port, &path).await["computed_with"] != env!("CARGO_PKG_VERSION") {
            assert!(Instant::now() < deadline, "{}: {path}", fixture.version);
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
    }
}

async fn compare_sessions(fixture: &Fixture, port: u16, found: &mut Vec<String>) {
    wait_for_recompute(fixture, port).await;
    for (index, expected) in list(&fixture.expected["sessions"]).iter().enumerate() {
        let path = format!("session {}", index + 1);
        compare_session(fixture, port, &path, expected, found).await;
    }
    let sessions = get(port, "/history/sessions").await;
    let count = sessions.as_array().map(Vec::len);
    if count != fixture.expected["sessions"].as_array().map(Vec::len) {
        found.push(format!("the history has {count:?} sessions"));
    }
}

async fn compare_library(fixture: &Fixture, port: u16, found: &mut Vec<String>) {
    let expected = &fixture.expected;
    let shooters = get(port, "/shooters?include_archived=true").await;
    differences(
        "shooters",
        &expected["shooters"],
        &shooters["shooters"],
        found,
    );
    let equipment = get(port, "/equipment").await;
    differences("equipment", &expected["equipment"], &equipment, found);
    for name in ["targets", "presets"] {
        for document in list(&expected[name]) {
            let path = format!("/{name}/{}", text_of(&document["id"]));
            differences(&path, document, &get(port, &path).await, found);
        }
    }
    for entry in list(&expected["calibration"]) {
        let path = format!("/calibration-profiles/{}", text_of(&entry["profile"]["id"]));
        let profile = get(port, &path).await;
        differences(&path, &entry["profile"], &profile, found);
        let versions = get(port, &format!("{path}/versions")).await;
        differences(&path, &entry["versions"], &versions["versions"], found);
    }
    if !expected["comparisons"].is_null() {
        let comparisons = get(port, "/comparisons").await;
        differences("comparisons", &expected["comparisons"], &comparisons, found);
    }
}

/// The value and the layer of each setting that the user changed, with the
/// current names and units. `width` converts a value in px.
fn current_settings(former: &Value, width: f64) -> BTreeMap<String, (Value, String)> {
    let new_name = |table: &[(&str, &str)], key: &str| {
        table
            .iter()
            .find(|(old, _)| *old == key)
            .map(|(_, new)| (*new).to_owned())
    };
    let mut settings = BTreeMap::new();
    for (key, entry) in former.as_object().expect("settings") {
        if RETIRED.iter().any(|(retired, _)| retired == key) {
            continue;
        }
        let (key, value) = if let Some(key) = new_name(&PERCENT_OF_WIDTH, key) {
            let px = entry["value"].as_f64().expect("px");
            (key, json!(px * 100.0 / width))
        } else {
            let key = new_name(&RENAMED, key).unwrap_or_else(|| key.clone());
            (key, entry["value"].clone())
        };
        settings.insert(key, (value, text_of(&entry["source"]).to_owned()));
    }
    settings
}

/// Each setting of the user has its value, and each other setting has the
/// current default.
fn compare_settings(
    what: &str,
    expected: &BTreeMap<String, (Value, String)>,
    answer: &Value,
    found: &mut Vec<String>,
) {
    if !answer["load_error"].is_null() {
        found.push(format!("{what}: load error {}", answer["load_error"]));
    }
    let known: BTreeSet<String> = Settings::leaves()
        .into_iter()
        .map(|leaf| leaf.key)
        .collect();
    for key in expected.keys().filter(|key| !known.contains(*key)) {
        found.push(format!("{what}: the setting {key} does not exist"));
    }
    for leaf in Settings::leaves() {
        let key = &leaf.key;
        let pointer = format!("/settings/{}", key.replace('.', "/"));
        let now = answer.pointer(&pointer).unwrap_or(&Value::Null);
        let source = answer["sources"][key].as_str();
        let (value, layer) = match expected.get(key) {
            // The app layer does not store a value that is the default now.
            Some((value, _)) if *value == leaf.default && source.is_none() => (value, None),
            Some((value, layer)) => (value, Some(layer.as_str())),
            None => (&leaf.default, None),
        };
        differences(&format!("{what}: {key}"), value, now, found);
        if source != layer {
            found.push(format!(
                "{what}: layer of {key}: {layer:?} is now {source:?}"
            ));
        }
    }
}

/// The schema version of the library and its migrations.
fn migrations(folder: &Path) -> (i64, Vec<(i64, String)>) {
    let flags = rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY;
    let database =
        rusqlite::Connection::open_with_flags(folder.join("oosst.db"), flags).expect("library");
    let version = database
        .query_row("PRAGMA user_version", [], |row| row.get(0))
        .expect("user_version");
    let rows = database
        .prepare("SELECT version, applied_utc FROM schema_migration ORDER BY version")
        .and_then(|mut statement| {
            statement
                .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?
                .collect()
        })
        .expect("migrations");
    (version, rows)
}

/// What a second start must not change: the settings files, the migrations
/// and the backups that a migration writes.
fn stored_state(folder: &Path) -> Value {
    let text = |name| std::fs::read_to_string(folder.join(name)).expect("settings file");
    let backups: BTreeSet<String> = std::fs::read_dir(folder.join("backups"))
        .expect("backups")
        .map(|entry| entry.expect("entry").file_name())
        .map(|name| name.to_string_lossy().into_owned())
        .filter(|name| name.starts_with("pre-migration"))
        .collect();
    json!({
        "app settings": text("app-settings.json"),
        "camera settings": text("station-settings.json"),
        "migrations": migrations(folder),
        "backups": backups,
    })
}

fn check(version: &str, step: &str, found: &[String]) {
    assert!(
        found.is_empty(),
        "{version}, {step}: {} differences\n{}",
        found.len(),
        found.join("\n")
    );
}

/// The first start, the second start, a changed setting, the second
/// equipment profile and the import of the session file.
async fn upgrade(fixture: &Fixture) {
    let version = &fixture.version;
    let folder = fixture.install();
    let former_settings = std::fs::read(folder.join("app-settings.json")).expect("settings");
    let (former_schema, _) = migrations(&folder);
    let mut settings = current_settings(&fixture.expected["settings"], CAMERA_WIDTH);
    let mut first = None;
    for step in ["first start", "second start"] {
        let station = start(&folder).await;
        let port = station.port;
        let mut found = Vec::new();
        compare_library(fixture, port, &mut found).await;
        compare_sessions(fixture, port, &mut found).await;
        let answer = get(port, "/settings/app").await;
        compare_settings("settings", &settings, &answer, &mut found);
        check(version, step, &found);
        drop(station);
        let state = stored_state(&folder);
        let (schema, rows) = migrations(&folder);
        let steps = former_schema + 1..=schema;
        for step in steps.clone() {
            assert!(
                rows.iter().any(|(row, _)| *row == step),
                "{version}: {step}"
            );
        }
        if !steps.is_empty() {
            let name = format!("pre-migration-v{former_schema}.db");
            assert_eq!(state["backups"], json!([name]), "{version}");
        }
        match &first {
            None => first = Some(state),
            Some(first) => assert_eq!(*first, state, "{version}: the second start"),
        }
    }

    // The first change writes the complete file in the current format.
    let station = start(&folder).await;
    let port = station.port;
    let patch = json!({"metrics": {"control_time_ms": 1234}});
    request(port, "PATCH", "/api/v1/settings/app", Some(patch)).await;
    let key = "metrics.control_time_ms".to_owned();
    settings.insert(key, (json!(1234), "app".to_owned()));
    if fixture.folder.join("settings.v1.json").is_file() {
        // The copy for the former version (A12).
        let copy = std::fs::read(folder.join("app-settings.v1.json")).expect("copy");
        assert!(copy == former_settings, "{version}: the copy is different");
    }
    // The library has the session of the file. After a recompute, the two
    // differ, so the station asks the user and changes nothing (FR-DATA-005).
    let file = fixture.unpacked("session.oosst.zst");
    let (status, answer) = import(port, &file).await;
    if fixture.is_recomputed() {
        assert_eq!(status, 409, "{version}: {answer}");
        assert_eq!(answer["error"]["code"], "conflict", "{version}: {answer}");
    } else {
        assert_eq!(status, 200, "{version}: {answer}");
        assert_eq!(answer["status"], "identical", "{version}: {answer}");
    }
    drop(station);

    let station = start(&folder).await;
    let port = station.port;
    let mut found = Vec::new();
    compare_library(fixture, port, &mut found).await;
    compare_sessions(fixture, port, &mut found).await;
    let answer = get(port, "/settings/app").await;
    compare_settings("settings", &settings, &answer, &mut found);
    let second = &fixture.expected["second_profile"];
    let body = json!({"id": second["id"]});
    request(port, "PUT", "/api/v1/equipment/current", Some(body)).await;
    let answer = get(port, "/settings/app").await;
    let layer: BTreeMap<_, _> = current_settings(&second["settings"], SECOND_WIDTH)
        .into_iter()
        .filter(|(_, (_, layer))| layer == "equipment")
        .collect();
    settings.retain(|_, (_, layer)| layer == "app");
    settings.extend(layer);
    compare_settings("second profile", &settings, &answer, &mut found);
    check(version, "after a changed setting", &found);
    drop(station);
    let _ = std::fs::remove_dir_all(folder);
}

async fn import(port: u16, file: &[u8]) -> (u16, Value) {
    let (status, body) = common::send_file(port, "/api/v1/history/import", file)
        .await
        .expect("import");
    (status, serde_json::from_slice(&body).unwrap_or(Value::Null))
}

#[tokio::test(flavor = "multi_thread")]
async fn nfr_data_002_an_upgrade_from_each_release_keeps_data_and_settings() {
    for fixture in fixtures() {
        upgrade(&fixture).await;
    }
}

/// A new station, for example on another computer, imports the session file
/// of each release.
#[tokio::test(flavor = "multi_thread")]
async fn nfr_data_002_a_session_file_of_each_release_imports() {
    for fixture in fixtures() {
        let folder = new_folder(&format!("import-{}", fixture.version));
        let station = start(&folder).await;
        let port = station.port;
        let (status, answer) = import(port, &fixture.unpacked("session.oosst.zst")).await;
        assert_eq!(status, 200, "{}: {answer}", fixture.version);
        assert_eq!(answer["status"], "imported", "{}", fixture.version);
        let mut found = Vec::new();
        let facts = &fixture.expected["sessions"][0];
        compare_session(&fixture, port, "session", facts, &mut found).await;
        check(&fixture.version, "import", &found);
        drop(station);
        let _ = std::fs::remove_dir_all(folder);
    }
}

/// The versions of `CHANGELOG.md` that need a fixture, newest first. The
/// pull request of a release adds its section and deletes each changelog
/// fragment. The release is not published yet, so it has no fixture. The
/// next change of the product adds a fragment, and then the fixture of the
/// release must be there. A release candidate needs no fixture.
fn versions_with_a_fixture(changelog: &str, fragments: usize) -> Vec<String> {
    let versions: Vec<String> = changelog
        .lines()
        .filter_map(|line| line.strip_prefix("## [")?.split_once("] - "))
        .map(|(version, _)| version.to_owned())
        .collect();
    let published = if fragments == 0 {
        versions.get(1..).unwrap_or_default()
    } else {
        &versions[..]
    };
    published
        .iter()
        .filter(|version| !version.contains('-'))
        .cloned()
        .collect()
}

#[test]
fn nfr_data_002_each_published_release_has_a_fixture() {
    let changelog = std::fs::read_to_string(root().join("CHANGELOG.md")).expect("CHANGELOG.md");
    let fragments = std::fs::read_dir(root().join("changelog.d"))
        .expect("changelog.d")
        .map(|entry| entry.expect("entry").file_name())
        .filter(|name| {
            let name = name.to_string_lossy();
            name.ends_with(".md") && name != "README.md"
        })
        .count();
    let present: BTreeSet<String> = fixtures().into_iter().map(|f| f.version).collect();
    let needed = versions_with_a_fixture(&changelog, fragments);
    assert!(
        needed.iter().any(|version| version == "0.8.0"),
        "{needed:?}"
    );
    for version in needed {
        assert!(
            present.contains(&version),
            "testdata/releases/{version} is missing. Run \
             `python3 tools/release-fixture/make_fixture.py {version}` (RELEASING.md)."
        );
    }
}

#[test]
fn nfr_data_002_only_a_release_in_work_has_no_fixture() {
    let text = "## [Unreleased]\n\n## [1.1.0] - 2027-02-01\n\n## [1.1.0-rc.1] - 2027-01-20\n\n\
                ## [1.0.0] - 2027-01-10\n";
    assert_eq!(versions_with_a_fixture(text, 0), ["1.0.0"]);
    assert_eq!(versions_with_a_fixture(text, 3), ["1.1.0", "1.0.0"]);
}
