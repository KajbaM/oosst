//! FR-NET-010 (docs/17 §3.4, §3.6): each change of the shot list sends one
//! `shot.*` message with the next `shots_revision`, so a client that
//! applies the messages has the full shot list of the session.

use super::tests::{act, run_simulator, simulator_actor};
use super::view::SoundSource;
use super::*;
use oosst_core::correction::CorrectionScope;
use std::sync::Arc;

/// A client that applies the `shot.*` messages by the rules of the
/// `state-recent-shots` design (D4).
#[derive(Default)]
struct Client {
    revision: u64,
    shots: Vec<Value>,
}

impl Client {
    fn apply(&mut self, event: &ServerEvent) {
        if !event.kind.starts_with("shot.") {
            return;
        }
        let revision = event.data["shots_revision"]
            .as_u64()
            .unwrap_or_else(|| panic!("{} has no shots_revision", event.kind));
        assert_eq!(
            revision,
            self.revision + 1,
            "{} skips a revision",
            event.kind
        );
        self.revision = revision;
        let mut record = event.data.clone();
        if let Some(fields) = record.as_object_mut() {
            fields.remove("shots_revision");
            fields.remove("index");
        }
        match event.kind {
            "shot.created" => {
                let index = event.data["index"].as_u64().expect("index") as usize;
                self.shots.insert(index, record);
            }
            "shot.updated" => {
                let slot = self
                    .shots
                    .iter_mut()
                    .find(|shot| shot["id"] == record["id"])
                    .expect("updated shot is known");
                *slot = record;
            }
            "shot.metrics_patch" => {
                let patch = event.data["metrics"].as_object().expect("metrics");
                for (key, values) in patch {
                    for (id, value) in values.as_object().expect("values by id") {
                        let id: u64 = id.parse().expect("shot id");
                        let shot = self
                            .shots
                            .iter_mut()
                            .find(|shot| shot["id"] == id)
                            .expect("patched shot is known");
                        if shot["metrics"].is_null() {
                            shot["metrics"] = json!({});
                        }
                        shot["metrics"][key] = value.clone();
                    }
                }
            }
            other => panic!("unknown shot message {other}"),
        }
    }

    /// Applies the waiting messages, then compares with the snapshot.
    fn check(
        &mut self,
        actor: &Actor,
        receiver: &mut broadcast::Receiver<ServerEvent>,
        step: &str,
    ) {
        while let Ok(event) = receiver.try_recv() {
            self.apply(&event);
        }
        assert_eq!(
            self.revision, actor.snapshot.shots_revision,
            "{step}: revision"
        );
        let expected = serde_json::to_value(&actor.snapshot.shots).expect("shots");
        assert_eq!(Value::Array(self.shots.clone()), expected, "{step}: shots");
    }
}

#[test]
fn fr_net_010_shot_messages_rebuild_the_full_list() {
    let (mut actor, mut receiver) = simulator_actor("issf_10m_air_pistol");
    let mut client = Client::default();
    assert_eq!(actor.snapshot.shots_revision, 0);
    assert_eq!(actor.snapshot.shots_offset, 0);

    // Automatic shots, each with its follow-through and its metrics patch.
    let cycle_us = oosst_core::simulator_cycle(1).shot_us - oosst_core::simulator_cycle(0).shot_us;
    let mut until_us = 0;
    for _ in 0..22 {
        until_us += cycle_us;
        run_simulator(&mut actor, until_us);
        client.check(&actor, &mut receiver, "automatic shot");
    }
    assert!(
        actor.snapshot.shots.len() >= 20,
        "{}",
        actor.snapshot.shots.len()
    );

    // A late shot: a rejected decision before the last shot is promoted
    // (docs/09 §5.3), so the station inserts it before the last shot.
    let last_us = actor.snapshot.shots.last().expect("shot").t_us;
    let late_us = last_us - 2_000_000;
    assert!(actor
        .decide_shot(
            late_us,
            SoundSource::Simulator,
            super::tests::camera_aim(1.0, 1.0),
            false,
        )
        .is_err());
    let rejected = actor
        .snapshot
        .sound_events
        .iter()
        .rev()
        .find(|event| !event.accepted)
        .expect("rejected decision")
        .id;
    actor
        .action("shot.promote", &json!({"sound_event_id": rejected}))
        .expect("promote");
    let index = actor
        .snapshot
        .shots
        .iter()
        .position(|shot| shot.t_us == late_us)
        .expect("late shot is stored");
    assert!(
        index + 1 < actor.snapshot.shots.len(),
        "the late shot is not last"
    );
    client.check(&actor, &mut receiver, "late shot");

    // Its follow-through.
    until_us += cycle_us;
    run_simulator(&mut actor, until_us);
    client.check(&actor, &mut receiver, "follow-through");

    // A placement correction (FR-CAL-014) moves the shots of the session:
    // one `shot.updated` for each moved shot.
    actor
        .correct_last_shot(None, 0.5, -0.5, CorrectionScope::Session)
        .expect("correction");
    let before = client.revision;
    let counted = actor
        .snapshot
        .shots
        .iter()
        .filter(|shot| shot.counts_in_statistics())
        .count() as u64;
    client.check(&actor, &mut receiver, "correction");
    // One `shot.updated` for each moved shot, then at most one metrics
    // patch: no duplicate messages.
    let steps = client.revision - before;
    assert!(
        steps == counted || steps == counted + 1,
        "{steps} messages for {counted} moved shots"
    );

    // A deletion and a restore.
    let id = actor.snapshot.shots[3].id;
    actor
        .action("shot.delete", &json!({"shot_id": id}))
        .expect("delete");
    client.check(&actor, &mut receiver, "deletion");
    actor
        .action("shot.restore", &json!({"shot_id": id}))
        .expect("restore");
    client.check(&actor, &mut receiver, "restore");

    // More shots up to 25 and beyond.
    while actor.snapshot.shots.len() < 26 {
        until_us += cycle_us;
        run_simulator(&mut actor, until_us);
        client.check(&actor, &mut receiver, "more shots");
    }
    act(&mut actor, "session.end").expect("end");
    client.check(&actor, &mut receiver, "end");
    assert!(client.revision > 26 * 2, "{}", client.revision);
}

#[test]
fn fr_net_010_reload_and_rollback_move_the_revision_forward() {
    let (mut actor, mut receiver) = simulator_actor("issf_10m_air_pistol");
    let cycle_us = oosst_core::simulator_cycle(1).shot_us - oosst_core::simulator_cycle(0).shot_us;
    run_simulator(&mut actor, 3 * cycle_us);
    while receiver.try_recv().is_ok() {}
    let committed = actor.snapshot.clone();
    let before = actor.snapshot.shots_revision;
    assert!(before > 0);

    // A History job changed the stored shots: one `shot.updated` for each
    // changed shot.
    let mut stored = actor.snapshot.clone();
    Arc::make_mut(&mut stored.shots[0]).x_mm += 1.0;
    actor.reload_stored(stored);
    let mut updated = Vec::new();
    while let Ok(event) = receiver.try_recv() {
        if event.kind.starts_with("shot.") {
            updated.push((event.kind, event.data["shots_revision"].as_u64()));
        }
    }
    assert_eq!(updated, [("shot.updated", Some(before + 1))]);
    assert_eq!(actor.snapshot.shots_revision, before + 1);

    // A rollback to the committed snapshot never goes back in revision, so
    // a client with a newer list loads the list again.
    actor.rollback(committed, actor.engine.clone());
    assert_eq!(actor.snapshot.shots_revision, before + 2);
}

/// The `state` messages that the actor sent since the last call.
fn states(receiver: &mut broadcast::Receiver<ServerEvent>) -> Vec<Value> {
    let mut states = Vec::new();
    while let Ok(event) = receiver.try_recv() {
        if event.kind == "state" {
            states.push(event.value());
        }
    }
    states
}

/// Runs automatic simulator shots until the session has `count` shots.
fn shots_until(actor: &mut Actor, count: usize) {
    let cycle_us = oosst_core::simulator_cycle(1).shot_us - oosst_core::simulator_cycle(0).shot_us;
    let mut until_us = actor.clock_us;
    while actor.snapshot.shots.len() < count {
        until_us += cycle_us;
        run_simulator(actor, until_us);
    }
}

#[test]
fn fr_net_010_state_carries_the_last_20_shots() {
    let (mut actor, mut receiver) = simulator_actor("issf_10m_air_pistol");
    shots_until(&mut actor, 25);
    let total = actor.snapshot.shots.len();
    states(&mut receiver);
    actor.publish_state();
    let state = states(&mut receiver).pop().expect("state");
    let shots = state["shots"].as_array().expect("shots");
    assert_eq!(shots.len(), view::STATE_SHOTS);
    assert_eq!(state["shots_offset"], total - view::STATE_SHOTS);
    let expected =
        serde_json::to_value(&actor.snapshot.shots[total - view::STATE_SHOTS..]).expect("shots");
    assert_eq!(
        Value::Array(shots.clone()),
        expected,
        "the last shots in order"
    );
    assert_eq!(state["shots_revision"], actor.snapshot.shots_revision);
    // The actor keeps the full list.
    assert_eq!(actor.snapshot.shots.len(), total);
    assert_eq!(actor.snapshot.shots_offset, 0);
}

#[test]
fn fr_net_010_short_session_state_has_all_shots() {
    let (mut actor, mut receiver) = simulator_actor("issf_10m_air_pistol");
    shots_until(&mut actor, 12);
    states(&mut receiver);
    actor.publish_state();
    let state = states(&mut receiver).pop().expect("state");
    assert_eq!(
        state["shots"].as_array().expect("shots").len(),
        actor.snapshot.shots.len()
    );
    assert_eq!(state["shots_offset"], 0);
}

#[tokio::test]
async fn fr_net_010_rest_session_keeps_all_shots() {
    let (events, mut receiver) = broadcast::channel(1 << 16);
    let mut actor = Actor::new(events);
    actor
        .new_session(super::tests::spec(
            "rest",
            "issf_10m_air_pistol",
            "simulator",
        ))
        .expect("session");
    actor.set_manual_clock(0);
    shots_until(&mut actor, 25);
    states(&mut receiver);
    actor.publish_state();
    let state = states(&mut receiver).pop().expect("state");
    // `GET /api/v1/session` answers with the snapshot of `Command::Snapshot`.
    let rest = actor.rest_snapshot();
    assert_eq!(rest.shots.len(), actor.snapshot.shots.len());
    assert!(rest.shots.len() >= 25);
    assert_eq!(rest.shots_offset, 0);
    assert_eq!(
        rest.shots_revision,
        state["shots_revision"].as_u64().expect("revision")
    );
}

#[test]
fn fr_net_010_welcome_fallback_is_bounded_too() {
    let mut snapshot = Snapshot {
        shots: (1..=25)
            .map(|number| Arc::new(super::tests::shot_view(number, 0.0, 0.0)))
            .collect(),
        ..Snapshot::default()
    };
    let value = snapshot.wire_value();
    assert_eq!(value["shots"].as_array().expect("shots").len(), 20);
    assert_eq!(value["shots"][0]["number"], 6);
    assert_eq!(value["shots_offset"], 5);
    assert_eq!(snapshot.shots.len(), 25, "the snapshot keeps all shots");
    assert_eq!(snapshot.shots_offset, 0);
}

/// The entries and the offset of `list` in a `state` message.
fn bounded(state: &Value, list: &str) -> (Vec<Value>, u64) {
    let entries = state[list].as_array().expect("list").clone();
    let offset = state[format!("{list}_offset")].as_u64().expect("offset");
    (entries, offset)
}

/// A simulator session with more than `STATE_EVENTS` episodes and sound
/// events.
fn long_session() -> (Actor, broadcast::Receiver<ServerEvent>) {
    let (mut actor, receiver) = simulator_actor("issf_10m_air_pistol");
    shots_until(&mut actor, 30);
    actor.sync_snapshot();
    assert!(actor.snapshot.episodes.len() > view::STATE_EVENTS);
    assert!(actor.snapshot.sound_events.len() > view::STATE_EVENTS);
    (actor, receiver)
}

#[test]
fn fr_net_011_long_session_sends_bounded_lists() {
    let (mut actor, mut receiver) = long_session();
    states(&mut receiver);
    actor.publish_state();
    let state = states(&mut receiver).pop().expect("state");
    let full = [
        ("episodes", serde_json::to_value(&actor.snapshot.episodes)),
        (
            "sound_events",
            serde_json::to_value(&actor.snapshot.sound_events),
        ),
    ];
    for (list, all) in full {
        let all = all.expect("json");
        let all = all.as_array().expect("array");
        let (entries, offset) = bounded(&state, list);
        assert_eq!(entries.len(), view::STATE_EVENTS, "{list}");
        assert_eq!(offset as usize, all.len() - view::STATE_EVENTS, "{list}");
        assert_eq!(entries, all[offset as usize..], "the last {list} in order");
    }
    // The actor keeps the full lists.
    assert!(actor.snapshot.episodes.len() > view::STATE_EVENTS);
    assert_eq!(actor.snapshot.episodes_offset, 0);
    assert_eq!(actor.snapshot.sound_events_offset, 0);
}

#[test]
fn fr_net_011_short_session_sends_full_lists() {
    let (mut actor, mut receiver) = simulator_actor("issf_10m_air_pistol");
    shots_until(&mut actor, 8);
    states(&mut receiver);
    actor.publish_state();
    let state = states(&mut receiver).pop().expect("state");
    let (episodes, episodes_offset) = bounded(&state, "episodes");
    let (sound_events, sound_offset) = bounded(&state, "sound_events");
    assert!(!episodes.is_empty() && !sound_events.is_empty());
    assert_eq!(episodes.len(), actor.snapshot.episodes.len());
    assert_eq!(sound_events.len(), actor.snapshot.sound_events.len());
    assert_eq!((episodes_offset, sound_offset), (0, 0));
}

#[test]
fn fr_net_011_rest_keeps_the_full_lists() {
    let (mut actor, mut receiver) = long_session();
    actor.publish_state();
    states(&mut receiver);
    // `GET /api/v1/session` answers with the snapshot of `Command::Snapshot`.
    let rest = serde_json::to_value(actor.rest_snapshot()).expect("json");
    assert_eq!(
        rest["episodes"].as_array().map(Vec::len),
        Some(actor.snapshot.episodes.len())
    );
    assert_eq!(
        rest["sound_events"].as_array().map(Vec::len),
        Some(actor.snapshot.sound_events.len())
    );
    assert_eq!(rest["episodes_offset"], 0);
    assert_eq!(rest["sound_events_offset"], 0);
}

/// `base` with `count` shots and episodes and at most 200 sound events
/// (`SOUND_EVENT_LIMIT`), copied from its own entries.
fn grown(base: &Snapshot, count: usize) -> Snapshot {
    let mut snapshot = base.clone();
    snapshot.shots = (0..count)
        .map(|index| base.shots[index % base.shots.len()].clone())
        .collect();
    snapshot.episodes = (0..count)
        .map(|index| {
            let mut episode = base.episodes[index % base.episodes.len()].clone();
            episode.id = index as u64;
            episode
        })
        .collect();
    snapshot.sound_events = (0..count.min(super::SOUND_EVENT_LIMIT))
        .map(|index| {
            let mut event = base.sound_events[index % base.sound_events.len()].clone();
            event.id = index as u64;
            event
        })
        .collect();
    snapshot
}

#[test]
fn fr_net_011_state_lists_do_not_grow_with_the_session() {
    let (actor, _receiver) = long_session();
    // The JSON length of the three bounded lists in the `state` text.
    let lists = |count: usize| {
        let state: Value =
            serde_json::from_str(&grown(&actor.snapshot, count).wire_json()).expect("json");
        ["shots", "episodes", "sound_events"]
            .iter()
            .map(|list| state[*list].to_string().len())
            .sum::<usize>()
    };
    let (at_300, at_900) = (lists(300), lists(900));
    assert!(
        at_900 * 10 <= at_300 * 11,
        "lists at 900 shots {at_900} bytes, at 300 shots {at_300} bytes"
    );
}
