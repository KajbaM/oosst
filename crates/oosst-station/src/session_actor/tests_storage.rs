//! Storage-side actor tests: rejected audio decisions become session sound
//! events, snippets follow `audio.save_snippets` and the 300 cap
//! (FR-SHOT-009), and engine runs become `phase` rows (docs/16 §4.3).

use super::tests::spec;
use super::*;
use crate::presets;
use crate::session_api::default_target;
use oosst_core::settings::SaveSnippets;
use oosst_core::stream::Timed;

pub(super) fn meta(candidate_id: u64) -> AudioMeta {
    AudioMeta {
        candidate_id,
        onset_at: Instant::now(),
        av_offset_us: 0,
        features: json!({"peak_db": -30.0}),
        similarity: None,
        label: None,
        fire_mode: None,
        gate_input: None,
        gate_reason: None,
        aim: None,
    }
}

fn camera_actor() -> Actor {
    let (events, _) = broadcast::channel(4096);
    let mut actor = Actor::new(events);
    actor
        .new_session(spec("storage", &default_target(), "camera"))
        .expect("session");
    actor
}

#[test]
fn fr_shot_009_rejected_decisions_are_logged_and_snippets_are_capped_at_300() {
    let mut actor = camera_actor();
    for id in 0..301 {
        actor.record_audio_rejection(Instant::now(), meta(id), "level".into(), "too quiet".into());
        actor.audio_snippet(id, 48_000, Arc::new(vec![0; 8]));
    }
    let last = actor.snapshot.sound_events.last().expect("logged");
    assert_eq!(
        (last.accepted, last.reason.as_deref()),
        (false, Some("level"))
    );
    assert_eq!(last.candidate_id, Some(300));
    assert!(last.t_onset_us.is_some());
    assert_eq!(actor.snapshot.rejections["level"], 301);
    assert_eq!(actor.pending_snippets.len(), 300);
    assert_eq!(actor.snapshot.snippets_stored, 300);
    assert_eq!(actor.snapshot.snippets_capped, 1);
    // A snippet that arrives before its decision waits for it.
    actor.audio_snippet(500, 48_000, Arc::new(vec![1; 8]));
    assert_eq!(actor.unmatched_snippets.len(), 1);
    let mut settings = Settings::default();
    settings.audio.save_snippets = SaveSnippets::Accepted;
    actor.settings = Arc::new(settings);
    actor.record_audio_rejection(Instant::now(), meta(500), "level".into(), "quiet".into());
    assert!(actor.unmatched_snippets.is_empty());
    // `accepted` stores no rejected snippets.
    assert_eq!(actor.pending_snippets.len(), 300);
}

/// FR-SHOT-009 "Snippets that are not stored", A10: a snippet without a
/// decision in time is counted, and the clients get the new count.
#[test]
fn fr_shot_009_a_snippet_without_a_decision_is_counted_and_published() {
    let mut actor = camera_actor();
    for id in 0..16 {
        actor.audio_snippet(id, 48_000, Arc::new(vec![0; 8]));
    }
    assert_eq!(actor.snapshot.snippets_dropped, 0);
    actor.publish_pending = false;
    actor.audio_snippet(16, 48_000, Arc::new(vec![0; 8]));
    assert_eq!(actor.snapshot.snippets_dropped, 1);
    assert!(actor.publish_pending);
}

/// FR-SHOT-009 "Sound that belongs to no session", FR-DATA-005: a sound
/// after the end, or in a simulator session, changes no session. The
/// station does not write the ended session again.
#[test]
fn fr_shot_009_a_sound_that_belongs_to_no_session_changes_no_session() {
    let mut ended = camera_actor();
    ended.action("session.end", &Value::Null).expect("ended");
    let (events, _) = broadcast::channel(4096);
    let mut simulated = Actor::new(events);
    simulated
        .new_session(spec("sim", &default_target(), "simulator"))
        .expect("session");
    for mut actor in [ended, simulated] {
        actor.dirty = false;
        actor.publish_pending = false;
        for id in 0..40 {
            actor.audio_snippet(id, 48_000, Arc::new(vec![0; 8]));
        }
        assert_eq!(actor.snapshot.snippets_dropped, 0);
        assert!(!actor.dirty, "{}", actor.snapshot.status);
        assert!(!actor.publish_pending, "{}", actor.snapshot.status);
    }
}

/// FR-SHOT-009: the decision of a sound just before the end comes after the
/// end. The session still gets its snippet.
#[test]
fn fr_shot_009_a_snippet_of_the_last_sound_is_stored_after_the_end() {
    let mut actor = camera_actor();
    actor.action("session.end", &Value::Null).expect("ended");
    actor.audio_snippet(1, 48_000, Arc::new(vec![0; 8]));
    assert!(actor.pending_snippets.is_empty());
    actor.record_audio_rejection(Instant::now(), meta(1), "level".into(), "quiet".into());
    assert_eq!(actor.pending_snippets.len(), 1);
    assert_eq!(actor.snapshot.snippets_stored, 1);
}

/// A10, docs/12 §8: the station gates and the engine refuse shots with the
/// same reason. Each decision counts.
#[test]
fn fr_shot_009_gate_and_engine_rejections_count_together() {
    let mut actor = camera_actor();
    actor
        .action("session.preview", &json!({"on": true}))
        .expect("preview");
    for id in 0..5 {
        let (at, text) = (Instant::now(), "Preview mode");
        actor.record_audio_rejection(at, meta(id), "preview".into(), text.into());
    }
    actor.record_camera_shot(1.0, 0.0).expect_err("preview");
    actor.sync_snapshot();
    assert_eq!(actor.snapshot.rejections["preview"], 6);
    assert_eq!(actor.snapshot.sound_events.len(), 6);
}

#[test]
fn fr_shot_009_audio_rejections_need_a_camera_session() {
    let (events, _) = broadcast::channel(64);
    let mut actor = Actor::new(events);
    actor.record_audio_rejection(Instant::now(), meta(1), "no_session".into(), "idle".into());
    assert!(actor.snapshot.sound_events.is_empty());
    actor
        .new_session(spec("sim", &default_target(), "simulator"))
        .expect("session");
    actor.record_audio_rejection(Instant::now(), meta(2), "level".into(), "quiet".into());
    assert!(actor.snapshot.sound_events.is_empty());
}

#[test]
fn fr_data_001_engine_runs_and_pauses_become_phase_and_pause_rows() {
    let mut actor = camera_actor();
    actor.action("session.pause", &Value::Null).expect("paused");
    let extra = actor.storage_extra();
    assert_eq!(extra.runs.len(), 1);
    assert_eq!(extra.runs[0].kind, "free");
    assert_eq!(
        extra.runs[0].target_id.as_deref(),
        Some(default_target().as_str())
    );
    assert_eq!(extra.pauses.len(), 1);
    assert_eq!(extra.pauses[0].1, None);
}

/// FR-CAL-007, docs/17 §4.3: the wizard state goes to the `state` channel,
/// the wizard enters a calibration phase, and a session end stops it.
#[test]
fn fr_cal_007_wizard_state_goes_to_the_state_channel_and_ends_with_the_session() {
    let (events, mut receiver) = broadcast::channel(4096);
    let mut actor = Actor::new(events);
    actor
        .new_session(spec("wizard", &default_target(), "camera"))
        .expect("session");
    actor.set_manual_clock(1_000_000);
    let start = wizard::WizardStart {
        step: None,
        target_id: default_target(),
        params: oosst_core::geometry::CalibrationParams::default(),
        width: 640,
        height: 480,
        black_diameter_mm: 59.5,
        mpi_shots: 5,
        large_limit_mm: 24.0,
        storage: crate::calibration_sync::WizardStorage {
            stored: false,
            message: Some("not stored".to_owned()),
        },
        scale_missing: false,
    };
    let reply = actor
        .wizard_request(WizardRequest::Start(Box::new(start.clone())))
        .expect("start");
    assert!(reply.state.active);
    assert_eq!(
        actor.snapshot.phases.last().and_then(|phase| phase.kind),
        Some(oosst_core::session::PhaseKind::Calibration)
    );
    assert!(actor
        .wizard_request(WizardRequest::Start(Box::new(start)))
        .is_err());
    let skipped = actor.wizard_request(WizardRequest::Skip).expect("skip");
    assert_eq!(skipped.changed, None);
    let wizard_messages = |receiver: &mut broadcast::Receiver<ServerEvent>| {
        let mut states = Vec::new();
        while let Ok(event) = receiver.try_recv() {
            if event.kind == "calibration.wizard" {
                assert_eq!(event.ch, "state");
                states.push(event.data["active"].clone());
            }
        }
        states
    };
    assert_eq!(wizard_messages(&mut receiver), [json!(true), json!(true)]);
    actor.action("session.end", &Value::Null).expect("end");
    assert!(!actor.wizard_state().active);
    assert_eq!(wizard_messages(&mut receiver), [json!(false)]);
}

/// A start of the wizard with one step.
fn wizard_start(step: oosst_core::wizard::WizardStep) -> wizard::WizardStart {
    wizard::WizardStart {
        step: Some(step),
        target_id: default_target(),
        params: oosst_core::geometry::CalibrationParams::default(),
        width: 640,
        height: 480,
        black_diameter_mm: 59.5,
        mpi_shots: 5,
        large_limit_mm: 24.0,
        storage: crate::calibration_sync::WizardStorage {
            stored: false,
            message: Some("not stored".to_owned()),
        },
        scale_missing: false,
    }
}

/// FR-CAL-006: during the tap-test step a sound is a tap, not a shot
/// candidate. The step finds the video onset in the session samples.
#[test]
fn fr_cal_006_wizard_takes_sounds_as_taps_in_the_tap_test() {
    let mut actor = camera_actor();
    actor.set_manual_clock(1_000_000);
    assert!(!actor.wizard_tap_at(900_000), "no wizard runs");
    let start = wizard_start(oosst_core::wizard::WizardStep::TapTest);
    actor
        .wizard_request(WizardRequest::Start(Box::new(start)))
        .expect("start");
    // Frames at 250 fps. The image moves in +u at 0.1 px/ms from 1.012 s:
    // the onset is the start of the motion, not the pass of 0.3 px at
    // 1.015 s.
    let frame = |actor: &mut Actor, t_us: i64| {
        let moved = (t_us - 1_012_000).max(0) as f32 / 10_000.0;
        actor.feed_wizard(t_us, 320.0 + moved, 240.0, 50.0);
    };
    for t_us in (700_000..1_100_000).step_by(4_000) {
        frame(&mut actor, t_us);
    }
    assert!(actor.wizard_tap_at(1_000_000), "the sound is a tap");
    for t_us in (1_100_000..1_300_000).step_by(4_000) {
        frame(&mut actor, t_us);
    }
    let state = actor.wizard_state();
    let taps = state.wizard.and_then(|view| view.tap_test).expect("taps");
    assert_eq!(taps.taps.len(), 1);
    let delta_us = taps.taps[0].delta_us.expect("video onset");
    assert!((delta_us - 12_000).abs() <= 100, "{delta_us}");
    actor.wizard_request(WizardRequest::Skip).expect("skip");
    assert!(!actor.wizard_tap_at(3_000_000), "the wizard is finished");
}

/// FR-CAL-017: after a trigger accepts the only step, the noise of the
/// action is no calibration shot. The next sound is one again.
#[test]
fn fr_cal_017_the_noise_after_the_last_step_is_no_shot() {
    let mut actor = camera_actor();
    actor.set_manual_clock(1_000_000);
    let start = wizard_start(oosst_core::wizard::WizardStep::ScaleLock);
    actor
        .wizard_request(WizardRequest::Start(Box::new(start)))
        .expect("start");
    for t_us in (1_000_000..4_000_000).step_by(10_000) {
        actor.feed_wizard(t_us, 320.0, 240.0, 50.0);
    }
    let sound = actor.wizard_sound_at(4_000_000, Some(true));
    assert!(matches!(sound, SoundUse::Accept(_)), "the trigger accepts");
    actor.wizard_request(WizardRequest::Accept).expect("accept");
    for gates in [None, Some(true)] {
        let noise = actor.wizard_sound_at(4_300_000, gates);
        assert!(matches!(noise, SoundUse::Used), "the noise is not used");
    }
    let shot = actor.wizard_sound_at(6_000_000, Some(true));
    assert!(matches!(shot, SoundUse::Shot), "the next sound is a shot");
}

/// The stored chunks of the session stream of `kind`, uncompressed, with
/// the stream row.
fn stored_chunks(store: &history::HistoryStore, id: &str, kind: &str) -> (Value, Vec<Vec<u8>>) {
    let rows = store
        .session_rows(id, history::query::Rows::Streams)
        .expect("rows")
        .expect("session");
    let stream = rows
        .as_array()
        .expect("streams")
        .iter()
        .find(|row| row["kind"] == kind)
        .cloned()
        .unwrap_or_else(|| panic!("no {kind} stream in {rows}"));
    let stream_id = stream["id"].as_str().expect("stream id");
    let bytes = store
        .stream_chunks(id, stream_id, (None, None), true)
        .expect("chunks")
        .expect("stream");
    let mut chunks = Vec::new();
    let mut rest = bytes.as_slice();
    while let Some((length, tail)) = rest.split_first_chunk::<4>() {
        let (chunk, tail) = tail.split_at(u32::from_le_bytes(*length) as usize);
        chunks.push(chunk.to_vec());
        rest = tail;
    }
    (stream, chunks)
}

/// FR-DATA-003, docs/16 §5.3: a session that records with audio on stores
/// `audio.env.v1` at 500 Hz and `sys.perf.v1` in chunks of at most 1 s.
/// The read-back gives the same records, bit for bit.
#[tokio::test]
async fn fr_data_003_audio_env_and_perf_streams_round_trip() {
    use oosst_core::audio::{dsp::EnvelopeDecimator, synth, OnsetConfig, OnsetDetector};
    use oosst_core::stream::{decode_uniform_chunk, AudioEnvRecord, SysPerfRecord, TimedCodec};
    let path = std::env::temp_dir().join(format!("oosst-streams-{}.db", uuid::Uuid::now_v7()));
    let (store, writer) = history::HistoryStore::open(path.clone()).expect("database");
    let (commands, receiver) = mpsc::channel(64);
    let (events, _) = broadcast::channel(4096);
    let actor = tokio::spawn(run_actor_with_history(receiver, events, Some(writer)));
    let (reply, result) = oneshot::channel();
    let spec = spec("Streams", &default_target(), "simulator");
    commands
        .send(Command::NewSession { spec, reply })
        .await
        .expect("new session");
    result.await.expect("reply").expect("created");
    let (reply, origin) = oneshot::channel();
    commands
        .send(Command::ClockOrigin(reply))
        .await
        .expect("origin");
    let origin = origin.await.expect("reply").expect("running clock");
    // Simulated audio: pink noise and one shot at 1.2 s, through the core
    // high-pass, envelope and 500 Hz bins, as the audio worker does.
    let rate = 48_000;
    let mut audio = synth::pink_noise(rate, 2.5, -50.0, 7);
    for (sample, shot) in audio[57_600..].iter_mut().zip(synth::shot(rate, -6.0, 3)) {
        *sample += shot;
    }
    let config = OnsetConfig::from_settings(&Settings::default().audio);
    let mut detector = OnsetDetector::new(config, rate).expect("detector");
    let mut decimator = EnvelopeDecimator::new(rate);
    let mut sent = Vec::new();
    for (index, value) in audio.iter().enumerate() {
        detector.process(*value, index as u64, &mut |_| {});
        if let Some((first, record)) = decimator.push(index as u64, detector.envelope()) {
            let t_us = 100_000 + (first * 1_000_000 / u64::from(rate)) as i64;
            sent.push(Timed { t_us, record });
        }
    }
    assert_eq!(sent.len(), 1_249);
    // A queue drop of five records leaves a gap.
    sent.drain(700..705);
    let at = |t_us: i64| origin + Duration::from_micros(t_us as u64);
    for batch in sent.chunks(10) {
        let records = batch.iter().map(|timed| (at(timed.t_us), timed.record));
        commands
            .send(Command::AudioEnvelope(records.collect()))
            .await
            .expect("envelope");
    }
    let perf = |cap_fps: f32, cpu: f32| SysPerfRecord {
        cap_fps,
        proc_fps: 99.5,
        drop: 0,
        cpu,
        lat_ms_p50: 12.25,
        lat_ms_p95: f32::NAN,
        temp: None,
    };
    let perf_sent = [
        (1_000_000, perf(f32::NAN, 3.5), Some(10), 0),
        (2_000_000, perf(100.0, 4.0), Some(12), 2),
        (3_000_000, perf(99.75, 4.5), Some(15), 5),
    ];
    for (t_us, record, drops_total, _) in perf_sent {
        commands
            .send(Command::Perf {
                at: at(t_us),
                record,
                drops_total,
            })
            .await
            .expect("perf");
    }
    super::tests::send_action(&commands, "session.end")
        .await
        .expect("ended");
    let (reply, snapshot) = oneshot::channel();
    commands.send(Command::Snapshot(reply)).await.expect("snap");
    let id = snapshot.await.expect("reply").session_id.expect("id");
    drop(commands);
    actor.await.expect("actor stops");

    let (stream, chunks) = stored_chunks(&store, &id, "audio.env.v1");
    assert_eq!(
        (stream["layout"].as_str(), stream["rate_hz"].as_f64()),
        (Some("uniform"), Some(500.0))
    );
    let mut read = Vec::new();
    for chunk in &chunks {
        let records = decode_uniform_chunk::<AudioEnvRecord>(chunk, 500.0).expect("decode");
        assert!(records.len() <= 500, "a chunk holds at most 1 s");
        read.extend(records);
    }
    assert_eq!(read, sent);
    let max = read.iter().map(|timed| timed.record.level).max();
    assert!(max > Some(16_000), "the shot is stored: {max:?}");
    // The gap starts a new chunk.
    assert!(chunks.len() >= 4, "{} chunks", chunks.len());

    let (stream, chunks) = stored_chunks(&store, &id, "sys.perf.v1");
    assert_eq!(stream["layout"], "cbor");
    let mut read = Vec::new();
    for chunk in &chunks {
        let records = SysPerfRecord::decode_chunk(chunk).expect("decode");
        let span = records.last().expect("record").t_us - records[0].t_us;
        assert!(span < 1_000_000, "a chunk spans at most 1 s");
        read.extend(records);
    }
    let bits = |r: &SysPerfRecord| {
        let floats = [r.cap_fps, r.proc_fps, r.cpu, r.lat_ms_p50, r.lat_ms_p95];
        (floats.map(f32::to_bits), r.drop, r.temp.map(f32::to_bits))
    };
    let expected: Vec<_> = perf_sent
        .iter()
        .map(|(t_us, record, _, drop)| {
            (
                *t_us,
                bits(&SysPerfRecord {
                    drop: *drop,
                    ..*record
                }),
            )
        })
        .collect();
    let read: Vec<_> = read
        .iter()
        .map(|timed| (timed.t_us, bits(&timed.record)))
        .collect();
    assert_eq!(read, expected);
    drop(store);
    let _ = std::fs::remove_file(path);
}

/// FR-SHOT-008, docs/09 §7 step 5: the shot row stores the bracketing frame
/// seqs, the interpolation weight, `pos_approx` and `timing_approx`.
#[tokio::test]
async fn fr_shot_008_interpolation_record_is_persisted() {
    let mut actor = camera_actor();
    let started = Instant::now() - Duration::from_secs(2);
    actor.clock_origin = Some(started);
    actor.accept_audio_after = Some(started);
    let interp = view::ShotInterp {
        seq_a: 70_001,
        seq_b: 70_002,
        weight: 0.375,
    };
    let trigger = camera::TriggerAim {
        aim: oosst_core::AimPosition {
            x_mm: 1.0,
            y_mm: 2.0,
        },
        zero: super::tests::ZERO,
        pos_approx: false,
        interp: Some(interp),
    };
    actor
        .record_audio_shot(started + Duration::from_millis(500), Ok(trigger))
        .expect("shot");
    assert_eq!(actor.snapshot.shots[0].interp, Some(interp));
    let path = std::env::temp_dir().join(format!("oosst-interp-{}.db", uuid::Uuid::now_v7()));
    let (store, writer) = history::HistoryStore::open(path.clone()).expect("database");
    actor.sync_snapshot();
    let id = actor.snapshot.session_id.clone().expect("id");
    writer
        .save(actor.snapshot.clone(), Vec::new())
        .await
        .expect("saved");
    let rows = store
        .session_rows(
            &id,
            history::query::Rows::Shots {
                include_deleted: false,
            },
        )
        .expect("rows")
        .expect("session");
    // `GET /api/v1/sessions/{id}/shots` gives `interp_json` as `interp`.
    assert_eq!(
        rows[0]["interp"],
        json!({"pos_approx": false, "timing_approx": true, "seq_a": 70_001, "seq_b": 70_002,
            "weight": 0.375})
    );
    drop(store);
    let _ = std::fs::remove_file(path);
}

/// Fails the test with the name of the step when `future` does not finish
/// in 30 s. The quit test hung once in CI on 2026-12-03 (run 47220062929)
/// and gave no hint where it waited.
async fn within<T>(step: &str, future: impl std::future::Future<Output = T>) -> T {
    tokio::time::timeout(Duration::from_secs(30), future)
        .await
        .unwrap_or_else(|_| panic!("{step} did not finish in 30 s"))
}

#[tokio::test]
async fn nfr_inst_002_quit_commits_and_closes_the_library() {
    let folder = std::env::temp_dir().join(format!("oosst-quit-{}", uuid::Uuid::now_v7()));
    std::fs::create_dir_all(&folder).expect("folder");
    let path = folder.join("oosst.db");
    let (store, writer) = history::HistoryStore::open(path.clone()).expect("database");
    let (commands, receiver) = mpsc::channel(64);
    let (events, _) = broadcast::channel(4096);
    let actor = tokio::spawn(run_actor_with_history(receiver, events, Some(writer)));
    let (reply, result) = oneshot::channel();
    let spec = spec("Quit", &default_target(), "simulator");
    within(
        "new session",
        commands.send(Command::NewSession { spec, reply }),
    )
    .await
    .expect("new session");
    within("new session reply", result)
        .await
        .expect("reply")
        .expect("created");
    let (reply, snapshot) = oneshot::channel();
    within("snapshot", commands.send(Command::Snapshot(reply)))
        .await
        .expect("snap");
    let id = within("snapshot reply", snapshot)
        .await
        .expect("reply")
        .session_id
        .expect("id");

    // Ctrl-C and the tray Quit send Shutdown: the actor commits, closes the
    // library, replies and stops.
    let (reply, closed) = oneshot::channel();
    within("shutdown", commands.send(Command::Shutdown(reply)))
        .await
        .expect("shutdown");
    within("shutdown reply", closed)
        .await
        .expect("reply")
        .expect("closed");
    within("actor stop", actor).await.expect("actor stops");
    assert!(commands.is_closed(), "the actor takes no more commands");
    assert!(
        within(
            "delete after close",
            store.writer().delete("other".to_owned())
        )
        .await
        .is_err(),
        "the writer is closed"
    );
    // The WAL is checkpointed into the database file.
    let mut wal = path.clone().into_os_string();
    wal.push("-wal");
    let wal_bytes = std::fs::metadata(&wal).map_or(0, |meta| meta.len());
    assert_eq!(wal_bytes, 0);
    drop(store);

    // The open session is stored; the next start labels it recovered.
    let (_store, _writer) = history::HistoryStore::open(path.clone()).expect("reopen");
    let status: String = rusqlite::Connection::open(&path)
        .expect("read")
        .query_row("SELECT status FROM session WHERE id=?1", [&id], |row| {
            row.get(0)
        })
        .expect("session row");
    assert_eq!(status, "recovered");
    let _ = std::fs::remove_dir_all(&folder);
}

/// FR-MOD-005: `session.mode_preset_json` is the preset that the engine
/// runs. A PATCH or a delete of the custom preset before the first save
/// does not change the stored copy.
#[tokio::test]
async fn fr_mod_005_stored_session_keeps_the_preset_that_the_engine_runs() {
    let folder = std::env::temp_dir().join(format!("oosst-preset-copy-{}", uuid::Uuid::now_v7()));
    let path = folder.join("oosst.db");
    let (store, writer) = history::HistoryStore::open(path.clone()).expect("database");
    let stored_copy = |session: &str| -> Option<String> {
        rusqlite::Connection::open(&path)
            .expect("database")
            .query_row(
                "SELECT mode_preset_json FROM session WHERE id=?1",
                [session],
                |row| row.get(0),
            )
            .expect("session row")
    };
    for delete in [false, true] {
        let id = presets::custom_id();
        let mut document = presets::document("issf_10m_ap_qualification").expect("built-in");
        document["name"] = json!("Original");
        let (preset, original) = presets::checked(document.clone(), &id).expect("valid");
        writer
            .preset_create(history::mode_presets::NewPreset {
                id: id.clone(),
                name: preset.name.clone(),
                source: "custom",
                json: original.clone(),
            })
            .await
            .expect("stored");
        let (events, _) = broadcast::channel(64);
        let mut actor = Actor::new(events);
        let mut session =
            super::tests::with_preset(spec("custom", &default_target(), "simulator"), &id);
        session.preset = Some(Box::new(preset));
        actor.new_session(session).expect("session");
        // The library changes before the first save.
        if delete {
            assert!(writer.preset_delete(id.clone()).await.expect("deleted"));
        } else {
            document["name"] = json!("Changed");
            let (changed, text) = presets::checked(document, &id).expect("valid");
            writer
                .preset_update(id.clone(), changed.name, text)
                .await
                .expect("changed");
        }
        let mut saved = Saved::default();
        commit_history(&mut actor, Some(&writer), &mut saved)
            .await
            .expect("saved");
        let session_id = actor.snapshot.session_id.clone().expect("session id");
        assert_eq!(stored_copy(&session_id), Some(original), "delete {delete}");
    }
    drop((writer, store));
    let _ = std::fs::remove_dir_all(&folder);
}
