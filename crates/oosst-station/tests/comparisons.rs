//! FR-REP-012: the imported comparison results over
//! `/api/v1/comparisons` (docs/17 §4.3).

mod common;

use common::{json_request, start};
use serde_json::{json, Value};

const PATH: &str = "/api/v1/comparisons";

fn club() -> Value {
    json!({
        "schema": "oosst.comparisons.v1", "name": "Our club", "updated": "2026-12-28",
        "results": [{
            "id": "club_2026", "kind": "field", "discipline_id": "10m_air_pistol",
            "name": "club championship", "year": 2026, "shots": 40, "scoring": "integer",
            "scores_tenths": [3800, 3700], "source": "The result list of the club"
        }]
    })
}

#[tokio::test]
async fn fr_rep_012_imported_results_stay_after_a_restart_and_can_be_removed() {
    let folder = std::env::temp_dir().join(format!("oosst-compare-{}", uuid::Uuid::now_v7()));
    let station = start(&folder, &[]).await;
    let port = station.port;
    let (status, body) = json_request(port, "GET", PATH, None).await;
    assert_eq!((status, &body), (200, &json!({"imported": null})));

    let (status, body) = json_request(port, "PUT", PATH, Some(club())).await;
    assert_eq!(status, 200, "{body}");
    assert_eq!(body["imported"]["name"], "Our club");

    // A document that is not valid changes nothing.
    let mut wrong = club();
    wrong["results"][0]["scores_tenths"] = json!([3700, 3800]);
    let mut unknown = club();
    unknown["athletes"] = json!(["A name"]);
    for document in [wrong, unknown, json!([])] {
        let (status, body) = json_request(port, "PUT", PATH, Some(document)).await;
        assert_eq!(status, 400, "{body}");
        assert_eq!(body["error"]["code"], "invalid_args", "{body}");
    }
    drop(station);

    let station = start(&folder, &[]).await;
    let port = station.port;
    let (_, body) = json_request(port, "GET", PATH, None).await;
    assert_eq!(body["imported"]["results"][0]["id"], "club_2026", "{body}");
    let (status, _) = json_request(port, "DELETE", PATH, None).await;
    assert_eq!(status, 204);
    let (_, body) = json_request(port, "GET", PATH, None).await;
    assert_eq!(body, json!({"imported": null}));
    drop(station);
    let _ = std::fs::remove_dir_all(folder);
}
