//! A camera that answers slowly must not stop the other work of the station
//! (NFR-REL-008, OpenSpec change `camera-calls-off-async`). The async
//! runtime has 4 workers, and each test keeps more camera requests open.

mod common;

use common::{json_request, start, Station};
use serde_json::{json, Value};
use std::time::{Duration, Instant};

const SCENARIO: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../testdata/scenarios/basic_ap10.json"
);
const API: &str = "/api/v1";
/// The time of each answer of the camera.
const ANSWER: Duration = Duration::from_millis(1500);
/// More requests than workers.
const REQUESTS: usize = 6;
/// The longest answer of the station while the camera is busy. An answer
/// takes some milliseconds; a blocked station needs `ANSWER`.
const LIMIT: Duration = Duration::from_millis(700);

async fn station(name: &str) -> Station {
    let folder = std::env::temp_dir().join(format!("oosst-slow-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).expect("temporary folder");
    let text = std::fs::read_to_string(SCENARIO).expect("scenario");
    let mut scenario: Value = serde_json::from_str(&text).expect("JSON");
    scenario["fps"] = json!(20);
    scenario["camera"]["answer_ms"] = json!(ANSWER.as_millis());
    let path = folder.join("scenario.json");
    std::fs::write(&path, scenario.to_string()).expect("scenario file");
    start(&folder, &["--simulate", path.to_str().expect("UTF-8 path")]).await
}

/// Sends `REQUESTS` equal camera requests, and gives the longest answer time
/// of another request during that time.
async fn answer_beside(
    station: &Station,
    method: &'static str,
    path: &str,
    body: Option<Value>,
) -> Duration {
    let port = station.port;
    let slow: Vec<_> = (0..REQUESTS)
        .map(|_| {
            let (path, body) = (path.to_owned(), body.clone());
            tokio::spawn(async move {
                let started = Instant::now();
                let (status, answer) = json_request(port, method, &path, body).await;
                (status, answer, started.elapsed())
            })
        })
        .collect();
    tokio::time::sleep(Duration::from_millis(150)).await;
    let mut longest = Duration::ZERO;
    for _ in 0..5 {
        let started = Instant::now();
        let (status, _) = json_request(port, "GET", "/api/v1/info", None).await;
        assert_eq!(status, 200);
        longest = longest.max(started.elapsed());
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    for request in slow {
        let (status, answer, elapsed) = request.await.expect("camera request");
        assert_eq!(status, 200, "{method} {path}: {answer}");
        assert!(elapsed >= ANSWER, "the camera answered after {elapsed:?}");
    }
    longest
}

macro_rules! beside_a_slow_camera {
    ($($name:ident: $method:literal $path:literal, $body:expr;)*) => {$(
        #[tokio::test(flavor = "multi_thread", worker_threads = 4)]
        async fn $name() {
            let station = station(stringify!($name)).await;
            let path = format!("{API}{}", $path);
            let longest = answer_beside(&station, $method, &path, $body).await;
            assert!(longest < LIMIT, "an answer beside the camera took {longest:?}");
        }
    )*};
}

beside_a_slow_camera! {
    nfr_rel_008_the_station_answers_while_the_cameras_are_listed:
        "GET" "/devices/cameras", None;
    nfr_rel_008_the_station_answers_while_the_camera_reads_its_modes:
        "GET" "/devices/cameras/oosst-sim-camera/modes", None;
    nfr_rel_008_the_station_answers_while_the_camera_reads_its_controls:
        "GET" "/devices/cameras/oosst-sim-camera/controls", None;
    nfr_rel_008_the_station_answers_while_the_camera_writes_a_control:
        "PUT" "/devices/cameras/oosst-sim-camera/controls/9963776", Some(json!({"value": 100}));
    nfr_rel_008_the_station_answers_while_a_client_selects_the_camera:
        "PUT" "/settings/camera", Some(json!({"device_id": "oosst-sim-camera"}));
    nfr_rel_008_the_station_answers_during_a_target_check:
        "GET" "/devices/cameras/oosst-sim-camera/detection", None;
}
