//! Random commands on the shots and the sessions of a simulator station
//! (NFR-REL-001, FR-SES-005, FR-SES-009, FR-DATA-002, docs/19 §2.9).
//!
//! The test sends random commands that a client can send: shots, deleted and
//! excluded shots, kinds, corrections, zero, phases, discard, undo, and
//! changes of an ended session. At some steps it kills the station and
//! starts it again. After the commands it checks:
//!
//! - The totals of a session agree with its shots.
//! - The library has the same shots and totals as the live state.
//! - After a kill, the library has each change that the station confirmed.
//! - A recompute and a refused command change nothing.
//! - The History list and the Progress page agree with the shots.
//!
//! A failure prints the seed and the last commands.

mod common;

use common::{json_request, start, Station};
use rand_chacha::{
    rand_core::{Rng, SeedableRng},
    ChaCha8Rng,
};
use serde_json::{json, Value};
use std::{
    collections::{BTreeMap, VecDeque},
    path::PathBuf,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

/// The fields of a shot that the live state and the library must share.
const SHOT_FIELDS: [&str; 14] = [
    "id",
    "number",
    "display_number",
    "x_mm",
    "y_mm",
    "score_int",
    "score_tenths",
    "inner_ten",
    "counted_int",
    "counted_tenths",
    "series_index",
    "status",
    "kind",
    "excluded_reason",
];

/// Shots, integer total and total in tenths of one kind of shot.
type Totals = BTreeMap<String, [i64; 3]>;

struct Run {
    station: Station,
    folder: PathBuf,
    random: ChaCha8Rng,
    seed: u64,
    /// The last commands, for the message of a failure.
    log: VecDeque<String>,
    /// Commands that the station accepted, and all commands.
    accepted: u32,
    commands: u32,
    kills: u32,
}

impl Run {
    async fn new(seed: u64) -> Self {
        let folder =
            std::env::temp_dir().join(format!("oosst-random-{}-{seed}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&folder).expect("folder");
        Self {
            station: start(&folder, &[]).await,
            folder,
            random: ChaCha8Rng::seed_from_u64(seed),
            seed,
            log: VecDeque::new(),
            accepted: 0,
            commands: 0,
            kills: 0,
        }
    }

    /// A random number from 0 to `limit` − 1.
    fn below(&mut self, limit: usize) -> usize {
        self.random.next_u32() as usize % limit
    }

    fn chance(&mut self, percent: usize) -> bool {
        self.below(100) < percent
    }

    fn pick<'a, T>(&mut self, from: &'a [T]) -> &'a T {
        &from[self.below(from.len())]
    }

    /// A position from −30 mm to 30 mm.
    fn position(&mut self) -> f64 {
        (self.below(6001) as f64 - 3000.0) / 100.0
    }

    fn note(&mut self, line: String) {
        self.log.push_back(line);
        if self.log.len() > 8 {
            self.log.pop_front();
        }
    }

    fn fail(&self, text: &str) -> ! {
        let log: Vec<&str> = self.log.iter().map(String::as_str).collect();
        panic!(
            "seed {}: {text}\nlast commands:\n  {}",
            self.seed,
            log.join("\n  ")
        );
    }

    async fn get(&self, path: &str) -> Value {
        let (status, body) = json_request(self.station.port, "GET", path, None).await;
        if status != 200 {
            self.fail(&format!("GET {path} gives {status}: {body}"));
        }
        body
    }

    async fn live(&self) -> Value {
        self.get("/api/v1/session").await
    }

    /// Sends a command. The station can refuse it (4xx).
    async fn post(&mut self, path: &str, body: Value) -> bool {
        let path = format!("/api/v1{path}");
        let (status, answer) =
            json_request(self.station.port, "POST", &path, Some(body.clone())).await;
        self.note(format!("{path} {body} {status}"));
        if !(200..500).contains(&status) {
            self.fail(&format!("{status}: {answer}"));
        }
        self.commands += 1;
        self.accepted += u32::from(status < 300);
        status < 300
    }

    async fn action(&mut self, name: &str, args: Value) -> bool {
        self.post("/session/action", json!({"name": name, "args": args}))
            .await
    }

    /// Makes and starts a session of free training or of a random preset.
    async fn new_session(&mut self) {
        let mut body = json!({"title": "random", "input_mode": "simulator",
            "target_id": self.pick(&["issf_10m_air_pistol", "issf_10m_air_rifle"])});
        if self.chance(50) {
            let presets = self.get("/api/v1/presets").await;
            let preset = self.pick(presets.as_array().expect("presets")).clone();
            body["preset"] = preset["id"].clone();
            body["target_id"] = preset["target_id"].clone();
        }
        if !self.post("/session", body).await {
            self.fail("the station refused a session");
        }
        self.action("session.start", json!({})).await;
    }

    /// The totals and the numbers of a session agree with its shots.
    fn check_totals(&self, session: &Value, place: &str) {
        let mut want = Totals::new();
        for shot in shots(session) {
            let valid = shot["status"] == "valid";
            if valid {
                let total = want.entry(text(&shot["kind"])).or_default();
                total[0] += 1;
                total[1] += number(&shot["counted_int"]);
                total[2] += number(&shot["counted_tenths"]);
            }
            let same_score = shot["score_int"] == shot["counted_int"]
                && shot["score_tenths"] == shot["counted_tenths"];
            if valid && shot["out_of_window"] != true && !same_score {
                self.fail(&format!(
                    "{place}: the counted score is not the score: {shot}"
                ));
            }
            if (shot["status"] == "deleted") != shot["display_number"].is_null() {
                self.fail(&format!("{place}: wrong display number: {shot}"));
            }
        }
        let have = totals(session);
        if want != have {
            self.fail(&format!("{place}: shots {want:?}, totals {have:?}"));
        }
    }

    /// The first shots of `now` are the shots of `before`. Without `more`,
    /// `now` has no other shot and the same totals.
    fn check_same(&self, before: &Value, now: &Value, more: bool, place: &str) {
        let (old, new) = (rows(before), rows(now));
        if new.len() < old.len() || (!more && new.len() > old.len()) {
            self.fail(&format!("{place}: {} shots, now {}", old.len(), new.len()));
        }
        if let Some((a, b)) = old.iter().zip(&new).find(|(a, b)| a != b) {
            self.fail(&format!("{place}: shot\n{a:?}\nis now\n{b:?}"));
        }
        if new.len() == old.len() && totals(before) != totals(now) {
            self.fail(&format!(
                "{place}: totals {:?}, now {:?}",
                totals(before),
                totals(now)
            ));
        }
    }

    async fn stored(&self, id: &str) -> Value {
        self.get(&format!("/api/v1/history/sessions/{id}")).await["snapshot"].clone()
    }

    /// The History list and the Progress page show the result of the match
    /// shots, else of the practice shots, else (list only) of the sighters.
    async fn check_views(&self, id: &str, session: &Value) {
        let good: Vec<&Value> = shots(session)
            .iter()
            .filter(|shot| shot["status"] == "valid" && shot["kind"] != "calibration")
            .collect();
        let kind = ["match", "practice"]
            .into_iter()
            .find(|kind| good.iter().any(|shot| shot["kind"] == *kind));
        for (path, list) in [
            ("/api/v1/history/sessions", true),
            ("/api/v1/history/progress", false),
        ] {
            let answer = self.get(path).await;
            let row = answer
                .as_array()
                .and_then(|rows| rows.iter().find(|row| row["id"] == id));
            let Some(row) = row else {
                self.fail(&format!("{path} has no session {id}"));
            };
            let result: Vec<&&Value> = good
                .iter()
                .filter(|shot| kind.map_or(list, |kind| shot["kind"] == kind))
                .collect();
            let sum = |field: &str| result.iter().map(|shot| number(&shot[field])).sum::<i64>();
            let want = [
                result.len() as i64,
                sum("counted_int"),
                sum("counted_tenths"),
            ];
            let (row, count) = if list {
                (&row["analysis"], "shots")
            } else {
                (row, "result_shots")
            };
            let have = [count, "total_int", "total_tenths"].map(|field| number(&row[field]));
            if want != have {
                self.fail(&format!("{path}: shots {want:?}, result {have:?}"));
            }
        }
    }

    /// Kills the station directly after an answer and starts it again. The
    /// library must have each change that the station confirmed. The
    /// simulator can fire one more shot before the kill.
    async fn kill(&mut self) {
        let before = self.live().await;
        self.station.child.kill().expect("SIGKILL");
        self.station.child.wait().expect("exit");
        self.station = start(&self.folder, &[]).await;
        self.kills += 1;
        self.note("SIGKILL".to_owned());
        let (Some(id), false) = (
            before["session_id"].as_str(),
            before["status"] == "discarded",
        ) else {
            return;
        };
        let stored = self.stored(id).await;
        let want = if before["status"] == "ended" {
            "ended"
        } else {
            "recovered"
        };
        if stored["status"] != want {
            self.fail(&format!(
                "after a kill the session is {}, not {want}",
                stored["status"]
            ));
        }
        self.check_totals(&stored, "recovered");
        self.check_same(&before, &stored, true, "kill");
        self.check_views(id, &stored).await;
    }

    /// One random command on a session that is not ended.
    async fn change_live(&mut self, session: &Value) {
        let ids: Vec<Value> = shots(session)
            .iter()
            .map(|shot| shot["id"].clone())
            .collect();
        let shot = if ids.is_empty() {
            json!(0)
        } else {
            self.pick(&ids).clone()
        };
        let sounds: Vec<Value> = session["sound_events"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|event| event["id"].clone())
            .collect();
        let (x, y) = (self.position(), self.position());
        match self.below(14) {
            0 => self.action("shot.delete", json!({"shot_id": shot})).await,
            1 => self.action("shot.restore", json!({"shot_id": shot})).await,
            2 => self.action("shot.exclude", json!({"shot_id": shot})).await,
            3 => self.action("shot.include", json!({"shot_id": shot})).await,
            4 => self.action("shot.undo", json!({})).await,
            5 => {
                let kind = *self.pick(&KINDS);
                self.action("shot.set_kind", json!({"shot_id": shot, "kind": kind}))
                    .await
            }
            6 => {
                let on = self.chance(50);
                self.action("session.sighter", json!({"on": on})).await
            }
            7 => self.action("session.pause", json!({})).await,
            8 | 9 => self.action("session.resume", json!({})).await,
            10 => {
                let scope = *self.pick(&SCOPES);
                self.post(
                    "/session/correct-shot",
                    json!({"x_mm": x, "y_mm": y, "scope": scope}),
                )
                .await
            }
            11 => {
                let scope = *self.pick(&["from_now", "series", "session"]);
                let change = json!({"kind": "set", "x_mm": x / 10.0, "y_mm": y / 10.0});
                self.post("/session/zero", json!({"change": change, "scope": scope}))
                    .await
            }
            12 => {
                let name = *self.pick(&["session.phase.next", "timer.skip"]);
                self.action(name, json!({})).await
            }
            _ if sounds.is_empty() => false,
            _ => {
                let sound = self.pick(&sounds).clone();
                self.action("shot.promote", json!({"sound_event_id": sound}))
                    .await
            }
        };
    }

    /// One random change of an ended session in the library.
    async fn change_stored(&mut self, id: &str, before: &Value) {
        let numbers: Vec<Value> = shots(before)
            .iter()
            .map(|shot| shot["number"].clone())
            .collect();
        let shot = if numbers.is_empty() {
            json!(1)
        } else {
            self.pick(&numbers).clone()
        };
        let (x, y) = (self.position(), self.position());
        let (name, body) = match self.below(5) {
            0 => {
                let scope = *self.pick(&SCOPES);
                (
                    "correct-shot",
                    json!({"shot_number": shot, "x_mm": x, "y_mm": y, "scope": scope}),
                )
            }
            1 => {
                let excluded = self.chance(60);
                (
                    "exclude-shot",
                    json!({"shot_number": shot, "excluded": excluded}),
                )
            }
            2 => {
                let kind = *self.pick(&KINDS);
                ("set-kind", json!({"shot_number": shot, "kind": kind}))
            }
            3 => {
                let delay = self.below(20_000);
                ("shot-delay", json!({"delay_us": delay}))
            }
            _ => ("recompute", json!({})),
        };
        let accepted = self.post(&format!("/sessions/{id}/{name}"), body).await;
        let stored = self.stored(id).await;
        self.check_totals(&stored, "stored");
        if name == "recompute" || !accepted {
            self.check_same(before, &stored, false, "no change expected");
        }
        let live = self.live().await;
        if live["session_id"] == id {
            self.check_same(&live, &stored, false, "live state and library");
        }
    }

    /// One random step, and the checks of the state after it.
    async fn step(&mut self) {
        if self.chance(1) {
            self.kill().await;
        }
        let session = self.live().await;
        self.check_totals(&session, "live");
        let id = text(&session["session_id"]);
        match session["status"].as_str() {
            Some("created" | "running" | "paused") => {
                if self.chance(35) {
                    if !self.action("sim.shot", json!({})).await {
                        // The simulator needs some time between two shots.
                        tokio::time::sleep(Duration::from_millis(100)).await;
                    }
                } else if shots(&session).len() > 2 && self.chance(15) {
                    self.action("session.end", json!({})).await;
                } else {
                    self.change_live(&session).await;
                }
            }
            Some("ended") => match self.below(10) {
                0..=2 => {
                    self.action("session.discard", json!({"confirm": true}))
                        .await;
                }
                3 => self.new_session().await,
                _ => self.change_stored(&id, &session).await,
            },
            Some("discarded") if self.chance(15) => {
                self.action("session.discard.undo", json!({})).await;
            }
            Some("discarded") => self.change_live(&session).await,
            _ => self.new_session().await,
        }
        let session = self.live().await;
        let id = text(&session["session_id"]);
        // No new shot comes in these states.
        if session["status"] == "paused" || session["status"] == "ended" {
            let stored = self.stored(&id).await;
            self.check_same(&session, &stored, false, "library");
        }
        if session["status"] == "ended" && self.chance(50) {
            self.check_views(&id, &session).await;
        }
    }

    async fn run_for(mut self, time: Duration) {
        let end = Instant::now() + time;
        self.new_session().await;
        while Instant::now() < end {
            self.step().await;
        }
        self.kill().await;
        eprintln!(
            "seed {}: {} commands, {} accepted, {} kills",
            self.seed, self.commands, self.accepted, self.kills
        );
        assert!(self.accepted > 10, "the station refused the commands");
        drop(self.station);
        let _ = std::fs::remove_dir_all(&self.folder);
    }
}

const KINDS: [&str; 4] = ["match", "sighter", "practice", "calibration"];
const SCOPES: [&str; 3] = ["from_shot", "series", "session"];

fn shots(session: &Value) -> &[Value] {
    session["shots"].as_array().map_or(&[], Vec::as_slice)
}

fn text(value: &Value) -> String {
    value.as_str().unwrap_or_default().to_owned()
}

fn number(value: &Value) -> i64 {
    value.as_i64().unwrap_or_default()
}

/// The compared fields of each shot, with the positions in µm.
fn rows(session: &Value) -> Vec<Vec<Value>> {
    let field = |shot: &Value, name: &str| match (name, shot[name].as_f64()) {
        ("x_mm" | "y_mm", Some(mm)) => json!((mm * 1000.0).round()),
        _ => shot[name].clone(),
    };
    shots(session)
        .iter()
        .map(|shot| SHOT_FIELDS.iter().map(|name| field(shot, name)).collect())
        .collect()
}

/// The totals in the summary of the session, for each kind with shots.
fn totals(session: &Value) -> Totals {
    session["summary"]["by_kind"]
        .as_object()
        .into_iter()
        .flatten()
        .map(|(kind, total)| {
            let total = ["shots", "total_int", "total_tenths"].map(|field| number(&total[field]));
            (kind.clone(), total)
        })
        .filter(|(_, total)| total[0] > 0)
        .collect()
}

/// A number of an environment variable.
fn variable(name: &str) -> Option<u64> {
    std::env::var(name).ok()?.parse().ok()
}

#[tokio::test(flavor = "multi_thread")]
async fn nfr_rel_001_fr_ses_005_random_commands_and_kills_keep_shots_totals_and_library_equal() {
    Run::new(1).await.run_for(Duration::from_secs(10)).await;
}

/// The long run of the Nightly: a new seed each day. `OOSST_RANDOM_SEED`
/// runs the seed of a failure again, `OOSST_RANDOM_SECONDS` sets the time.
#[tokio::test(flavor = "multi_thread")]
#[ignore = "5 min; the Nightly runs it"]
async fn nfr_rel_001_fr_ses_005_random_commands_for_minutes() {
    let today = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("time")
        .as_secs()
        / 86_400;
    let seed = variable("OOSST_RANDOM_SEED").unwrap_or(today);
    let seconds = variable("OOSST_RANDOM_SECONDS").unwrap_or(300);
    eprintln!("OOSST_RANDOM_SEED={seed}");
    Run::new(seed)
        .await
        .run_for(Duration::from_secs(seconds))
        .await;
}
