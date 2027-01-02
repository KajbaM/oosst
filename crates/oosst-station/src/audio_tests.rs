//! Tests of the station audio service and its DSP worker.

use super::capture::{
    end_capture, requested_buffer_us, AudioSample, PeriodSink, Worker, WorkerQueues, CAPTURE_RATE,
    PERIODS, PERIOD_FRAMES, WORKER_FAULT,
};
use super::lifecycle::Opener;
use super::processor::SampleProcessor;
use super::run::device_stopped;
use super::snippets::SNIPPET_RING;
use super::teach::TEACH_SAMPLES;
use super::*;
use oosst_core::audio::peak_dbfs;

fn run_with(settings: Settings) -> Arc<AudioRun> {
    Arc::new(AudioRun::new(
        AudioConfig::default(),
        Instant::now(),
        Arc::new(arc_swap::ArcSwap::from_pointee(settings)),
    ))
}

#[test]
fn fr_shot_013_worker_tracks_peak_hold_session_max_and_live_threshold() {
    let run = run_with(Settings::default());
    let mut processor = SampleProcessor::new(&run, 48_000).expect("processor");
    let hold = || peak_dbfs(f32::from_bits(run.peak_hold.load(Ordering::Relaxed)));
    let max = || peak_dbfs(f32::from_bits(run.max_peak.load(Ordering::Relaxed)));
    // `value` at the first index of `range`, then a quiet 0.001 level.
    // Returns the number of candidates.
    let feed = |processor: &mut SampleProcessor, value: f32, range: std::ops::Range<u64>| {
        let first = range.start;
        range
            .filter_map(|index| {
                let x = if index == first { value } else { 0.001 };
                processor.process(&run, x, index)
            })
            .count()
    };
    // −30 dBFS default: a 0.02 (−34 dBFS) click does not trigger.
    assert_eq!(feed(&mut processor, 0.02, 0..10_000), 0);
    assert_eq!(feed(&mut processor, 0.5, 10_000..14_000), 1);
    assert!((hold() + 6.02).abs() < 0.01);
    // Quiet samples for one second: hold and max keep the transient.
    feed(&mut processor, 0.001, 14_000..58_000);
    assert!((hold() + 6.02).abs() < 0.01);
    // After the 1.5 s window only the quiet level remains held.
    feed(&mut processor, 0.001, 58_000..90_000);
    assert!((hold() + 60.0).abs() < 0.01);
    assert!((max() + 6.02).abs() < 0.01);
    processor.publish(&run);
    assert!(f64::from_bits(run.noise_floor.load(Ordering::Relaxed)).is_finite());
    // Live threshold via settings: −40 dBFS makes the same click a
    // candidate without restarting the worker.
    run.settings.store(Arc::new(
        Settings::default()
            .apply_patch(&json!({"audio": {"abs_threshold_db": -40.0}}))
            .expect("patch"),
    ));
    processor.refresh(&run);
    assert_eq!(feed(&mut processor, 0.02, 90_000..94_000), 1);
    // Reset clears both meters; the next sample starts them again.
    run.max_peak.store(0, Ordering::Relaxed);
    run.peak_resets.fetch_add(1, Ordering::Release);
    processor.refresh(&run);
    processor.process(&run, 0.01, 94_000);
    assert!((hold() + 40.0).abs() < 0.01);
    assert!((max() + 40.0).abs() < 0.01);
}

#[test]
fn fr_cap_010_worker_maps_onsets_with_the_clock_model() {
    let run = run_with(Settings::default());
    let mut processor = SampleProcessor::new(&run, 48_000).expect("processor");
    // Before any period: nominal rate.
    assert_eq!(processor.onset_us(48_000), 1_000_000);
    // Periods stamped 2 ms late with ±0.3 ms jitter.
    for period in 0..400_u64 {
        let jitter = if period % 2 == 0 { 300 } else { -300 };
        processor.clock.observe(
            period * 256,
            2_000 + (period * 256 * 1_000_000 / 48_000) as i64 + jitter,
        );
    }
    assert!((processor.onset_us(48_000) - 1_002_000).abs() <= 50);
    processor.publish(&run);
    assert!(run.clock.load().residual_rms_us.expect("rms") < 400.0);
}

#[test]
fn fr_shot_004_recent_trigger_decisions_keep_reasons_newest_first() {
    let service = AudioService::new();
    service.inject_candidate(-10.0, Instant::now());
    for index in 0..25 {
        service.record_event(json!({"accepted": false, "reason": format!("r{index}")}));
    }
    let status = service.status();
    let recent = status["recent_events"].as_array().expect("recent");
    assert_eq!(recent.len(), RECENT_EVENTS);
    assert_eq!(recent[0]["reason"], "r24");
    assert_eq!(status["last_event"]["reason"], "r24");
    assert_eq!(status["timestamp_kind"], "clock_model");
}

#[test]
fn fr_shot_013_live_threshold_and_peak_reset_require_running_capture() {
    let service = AudioService::new();
    assert!(service.set_threshold(-20.0).is_err());
    assert!(service.reset_peak().is_err());
    service.inject_candidate(-10.0, Instant::now());
    service.set_threshold(-20.0).expect("live threshold");
    assert_eq!(service.status()["config"]["threshold_dbfs"], -20.0);
    assert!(service
        .set_threshold(-95.0)
        .expect_err("out of range")
        .contains("minimum"));
    assert_eq!(service.status()["config"]["threshold_dbfs"], -20.0);
    service.reset_peak().expect("reset");
    assert_eq!(service.status()["peak_resets"], 1);
    assert_eq!(service.status()["max_dbfs"], -120.0);
    assert_eq!(service.status()["peak_hold_window_ms"], 1500);
    service.stop();
    assert!(service.set_threshold(-20.0).is_err());
}

#[test]
fn fr_shot_004_stopping_capture_invalidates_pending_candidates_across_restart() {
    let service = AudioService::new();
    service.inject_candidate(-10.0, Instant::now());
    let old = service.pop_candidate().expect("candidate");
    assert!(old.is_active());
    service.stop();
    assert!(!old.is_active());
    service.inject_candidate(-10.0, Instant::now());
    assert!(service.pop_candidate().expect("new candidate").is_active());
    assert!(!old.is_active());
    service.stop();
}

#[test]
fn fr_shot_009_snippets_follow_the_policy_in_a_bounded_ring() {
    let service = AudioService::new();
    // accepted+rejected (default): both kept, decided before or after.
    service.push_snippet(1, vec![1, 2, 3]);
    service.record_event(json!({"id": 1, "accepted": false}));
    service.record_event(json!({"id": 2, "accepted": true}));
    service.push_snippet(2, vec![4]);
    assert!(service.has_snippet(1) && service.has_snippet(2));
    let wav = service.snippet_wav(1).expect("wav");
    assert_eq!(&wav[..4], b"RIFF");
    assert_eq!(wav.len(), 44 + 6);
    assert_eq!(
        u32::from_le_bytes([wav[24], wav[25], wav[26], wav[27]]),
        48_000
    );
    assert_eq!(i16::from_le_bytes([wav[44], wav[45]]), 1);
    // accepted only: rejected snippets are dropped on either order.
    service.apply_settings(Arc::new(
        Settings::default()
            .apply_patch(&json!({"audio": {"save_snippets": "accepted"}}))
            .expect("patch"),
    ));
    service.push_snippet(3, vec![0]);
    service.record_event(json!({"id": 3, "accepted": false}));
    service.record_event(json!({"id": 4, "accepted": false}));
    service.push_snippet(4, vec![0]);
    assert!(!service.has_snippet(3) && !service.has_snippet(4));
    assert!(service.snippet_wav(4).is_none());
    // The ring is bounded; evictions are counted.
    for id in 10..(10 + SNIPPET_RING as u64 + 3) {
        service.push_snippet(id, vec![0]);
        service.collect_snippets();
    }
    let status = service.status();
    assert_eq!(status["snippets"]["stored"], SNIPPET_RING);
    assert_eq!(status["snippets"]["evicted"], 5);
    assert!(!service.has_snippet(1));
}

#[test]
fn fr_shot_005_teach_run_trains_the_fingerprint_of_its_fire_kind() {
    let service = AudioService::new();
    assert!(service.finish_teach().is_err(), "no teach run");
    assert!(service.start_teach(FireKind::Live).is_err(), "no capture");
    service.start_test_capture();
    service.start_teach(FireKind::Live).expect("teach run");
    assert!(service.start_teach(FireKind::Dry).is_err(), "one run only");
    for k in 0..12 {
        let features = Features {
            peak_db: -10.0,
            rise_ms: 0.2,
            decay_ms: 12.0 + f64::from(k % 3),
            crest: 8.0,
            centroid_hz: 4000.0 + 100.0 * f64::from(k % 4),
            bands_db: [Some(-25.0), Some(-12.0), Some(-6.0), Some(-5.0), Some(-5.0)],
            ..Features::default()
        };
        assert!(service.offer_teach_sample(i64::from(k) * 1_000_000, features, 500_000));
    }
    // The run keeps the last 10 samples.
    assert_eq!(service.status()["teach"]["samples"], TEACH_SAMPLES);
    let (kind, print) = service.finish_teach().expect("trained");
    assert_eq!(kind, FireKind::Live);
    assert_eq!(print.shots, TEACH_SAMPLES);
    assert!(service.fingerprint(FireKind::Live).is_some());
    assert!(service.fingerprint(FireKind::Dry).is_none());
    assert_eq!(service.status()["fingerprints"]["live"]["shots"], 10);
    assert_eq!(service.status()["teach"], Value::Null);
    assert!(!service.offer_teach_sample(20_000_000, Features::default(), 0));
    assert!(service.delete_fingerprint(FireKind::Live));
    assert!(!service.delete_fingerprint(FireKind::Live));
}

/// docs/16 `fingerprints_json`: the keys that are not a fire kind
/// (`retired`) are kept for the next save and not used (FR-SHOT-005).
#[test]
fn fr_shot_005_stored_fingerprints_keep_the_retired_templates() {
    let service = AudioService::new();
    let print = oosst_core::audio::Fingerprint {
        shots: 5,
        uses_peak: false,
        terms: Vec::new(),
    };
    let stored = json!({"dry": print, "retired": {"cartridge": print}});
    service.load_fingerprints(&stored).expect("loaded");
    assert!(service.fingerprint(FireKind::Dry).is_some());
    assert!(service.fingerprint(FireKind::Live).is_none());
    assert_eq!(service.fingerprints_json(), stored);
    assert!(service.load_fingerprints(&json!({"live": 3})).is_err());
    assert!(service.fingerprint(FireKind::Live).is_none());
    assert!(service.fingerprint(FireKind::Dry).is_none(), "replaced");
}

#[test]
fn fr_shot_007_start_config_writes_through_to_settings() {
    let config = AudioConfig {
        threshold_dbfs: -24.0,
        refractory_ms: 700,
        av_offset_ms: 12.5,
        ..AudioConfig::default()
    };
    let patch = config.settings_patch().expect("patch");
    let settings = Settings::default().apply_patch(&patch).expect("valid");
    assert_eq!(settings.audio.abs_threshold_db, -24.0);
    assert_eq!(settings.audio.refractory_ms, 700);
    assert_eq!(settings.av_offset_us, 12_500);
    let back = AudioConfig::from_settings("x", &settings);
    assert_eq!(back.av_offset_ms, 12.5);
    assert!(AudioConfig {
        av_offset_ms: 250.0,
        ..AudioConfig::default()
    }
    .settings_patch()
    .is_err());
    assert!(AudioConfig {
        threshold_dbfs: -90.0,
        ..AudioConfig::default()
    }
    .settings_patch()
    .is_err());
}

/// FR-DATA-003, A4, A10: the worker (not the audio callback) makes the
/// 500 Hz `audio.env.v1` records. A full queue drops the oldest record and
/// counts it.
#[test]
fn fr_data_003_worker_queues_envelope_records_and_counts_drops() {
    let run = run_with(Settings::default());
    let queues = WorkerQueues {
        candidates: Arc::new(ArrayQueue::new(4)),
        snippets: Arc::new(ArrayQueue::new(1)),
        envelope: Arc::new(ArrayQueue::new(100)),
        recorder: Arc::new(arc_swap::ArcSwapOption::empty()),
    };
    let mut worker = Worker {
        processor: SampleProcessor::new(&run, 48_000).expect("processor"),
        envelope: oosst_core::audio::dsp::EnvelopeDecimator::new(48_000),
        pending_snippets: Vec::new(),
        ids: Arc::new(AtomicU64::new(1)),
        waiting: Vec::new(),
    };
    for index in 0..48_000 {
        let sample = AudioSample {
            value: 0.001,
            index,
        };
        worker.handle(&run, &queues, &sample).expect("sample");
    }
    // 499 closed bins: the queue keeps the newest 100.
    assert_eq!(queues.envelope.len(), 100);
    assert_eq!(run.envelope_drops.load(Ordering::Relaxed), 399);
    // Bin 399 starts at sample 38 304, 798 ms at the nominal rate.
    assert_eq!(queues.envelope.pop().expect("record").at_us, 798_000);
}

/// FR-CAP-010: the input lost 160 ms of sound. A shot just before the hole
/// and a shot just after it get their true times. The worker keeps a
/// complete candidate until the clock model is sure of its time.
#[test]
fn fr_cap_010_a_shot_near_lost_sound_has_its_true_time() {
    const LOST_US: i64 = 160_000;
    const HOLE: u64 = 400 * 256;
    let time = |index: u64| (index * 1_000_000 / 48_000) as i64;
    // The sample of the shot, and the lost sound before it.
    for (shot, lost_us) in [(HOLE - 960, 0), (HOLE + 1_104, LOST_US)] {
        let run = run_with(Settings::default());
        run.running.store(true, Ordering::Release);
        let queues = WorkerQueues {
            candidates: Arc::new(ArrayQueue::new(4)),
            snippets: Arc::new(ArrayQueue::new(1)),
            envelope: Arc::new(ArrayQueue::new(100)),
            recorder: Arc::new(arc_swap::ArcSwapOption::empty()),
        };
        let mut worker = Worker {
            processor: SampleProcessor::new(&run, 48_000).expect("processor"),
            envelope: oosst_core::audio::dsp::EnvelopeDecimator::new(48_000),
            pending_snippets: Vec::new(),
            ids: Arc::new(AtomicU64::new(1)),
            waiting: Vec::new(),
        };
        let mut waited = false;
        for period in 0..500 {
            let first = period * 256;
            let late = if first >= HOLE { LOST_US } else { 0 };
            worker.processor.clock.observe(first, time(first) + late);
            worker.release(&run, &queues).expect("release");
            for index in first..first + 256 {
                let value = if index == shot { 0.5 } else { 0.001 };
                let sample = AudioSample { value, index };
                worker.handle(&run, &queues, &sample).expect("sample");
            }
            waited |= !worker.waiting.is_empty();
        }
        assert!(waited, "the candidate did not wait for the clock");
        let found = queues.candidates.pop().expect("candidate");
        let error = found.onset_us - time(shot) - lost_us;
        assert!(error.abs() <= 1_000, "shot at {shot}: {error} µs");
        assert!(queues.candidates.is_empty());
    }
}

/// FR-SHOT-013, A4: the input loop that takes the envelope records keeps
/// the live tail of the Microphone page. A stop clears it.
#[test]
fn fr_shot_013_taken_envelope_records_reach_the_live_tail() {
    let service = AudioService::new();
    for k in 0..3 {
        let record = EnvelopeRecord {
            at_us: 10_000 + k * 2_000,
            record: oosst_core::stream::AudioEnvRecord { level: 65_535 },
        };
        assert!(service.envelope.push(record).is_ok());
    }
    assert_eq!(service.take_envelope().len(), 3);
    let tail = service.envelope_json(Some(10_000));
    assert_eq!(tail["records"], json!([[12_000, 0.0], [14_000, 0.0]]));
    service.stop();
    assert_eq!(service.envelope_json(None)["records"], json!([]));
}

/// NFR-LAT-003: the requested capture buffer (device periods) is at most
/// 20 ms; the adapter adds no buffer, as each period goes to the worker
/// queue at once.
#[test]
fn nfr_lat_003_requested_audio_buffer_is_at_most_20_ms() {
    assert_eq!((CAPTURE_RATE, PERIOD_FRAMES, PERIODS), (48_000, 256, 3));
    assert_eq!(requested_buffer_us(), 16_000);
    assert!(requested_buffer_us() <= 20_000);
}

/// FR-EXT-002: the presence check finds the selected microphone without
/// capture, and a disconnect shows as not present.
#[test]
fn fr_ext_002_microphone_presence_without_capture() {
    let scenario = oosst_core::simulator::scenario::Scenario::from_json(include_str!(
        "../../../testdata/scenarios/basic_ap10.json"
    ))
    .expect("scenario");
    let simulator =
        crate::sim::SimDevices::new(scenario, "basic_ap10.json".into()).expect("devices");
    let audio = AudioService::with_simulator(Arc::clone(&simulator));
    assert_eq!(audio.link.snapshot().present, None);
    audio.check_presence();
    let link = audio.link.snapshot();
    assert_eq!(link.present, Some(true));
    assert_eq!(link.device_id.as_deref(), Some(crate::sim::MICROPHONE_ID));
    simulator
        .inject(
            oosst_core::simulator::scenario::Event::MicrophoneDisconnect {
                t_s: 0.0,
                duration_s: 30.0,
            },
        )
        .expect("disconnect");
    audio.check_presence();
    assert_eq!(audio.link.snapshot().present, Some(false));
}

/// FR-DATA-009 "The end waits for the last decision": a sound that the shot
/// decider took is open until the decider sets its number again. Before,
/// a replay on a busy host could end while the last shot waited for the disk.
#[test]
fn fr_data_009_a_replay_does_not_end_while_a_taken_sound_has_no_decision() {
    let audio = AudioService::new();
    audio.inject_candidate(-10.0, Instant::now());
    assert!(!audio.caught_up(), "the sound is in the queue");
    assert!(audio.pop_candidate().is_some());
    assert!(!audio.caught_up(), "the decider has the sound");
    assert!(audio.pop_candidate().is_none());
    audio.set_pending_decisions(0);
    assert!(audio.pop_candidate().is_none());
    assert!(audio.caught_up());
}

/// FR-DATA-009, A4, A10: the dataset microphone of `replay` waits for
/// space, so a slow DSP worker loses no sample. The audio callback path
/// (`push` alone) still drops the oldest samples and counts them.
#[test]
fn fr_data_009_dataset_microphone_waits_for_a_slow_worker() {
    const PERIOD: usize = 64;
    const PERIODS: usize = 40;
    let run = run_with(Settings::default());
    let sink = PeriodSink {
        run: Arc::clone(&run),
        samples: Arc::new(ArrayQueue::new(4 * PERIOD)),
        periods: Arc::new(ArrayQueue::new(8)),
    };
    let received = std::thread::scope(|scope| {
        let consumer = scope.spawn(|| {
            let mut got = Vec::new();
            while got.len() < PERIOD * PERIODS {
                while sink.periods.pop().is_some() {}
                match sink.samples.pop() {
                    Some(sample) => got.push(sample.index),
                    None => std::thread::yield_now(),
                }
                if got.len() % PERIOD == 0 {
                    std::thread::sleep(Duration::from_millis(1));
                }
            }
            got
        });
        let values = [0.1_f32; PERIOD];
        for _ in 0..PERIODS {
            sink.wait_for_space(PERIOD);
            sink.push(&values, Instant::now());
        }
        consumer.join().expect("consumer")
    });
    assert_eq!(received, (0..(PERIOD * PERIODS) as u64).collect::<Vec<_>>());
    assert_eq!(run.dropped.load(Ordering::Relaxed), 0);
    assert_eq!(run.period_drops.load(Ordering::Relaxed), 0);
    // The audio callback path never waits: full rings drop and count.
    let values = [0.1_f32; PERIOD];
    for _ in 0..6 {
        sink.push(&values, Instant::now());
    }
    assert_eq!(run.dropped.load(Ordering::Relaxed), (2 * PERIOD) as u64);
    // A stopped capture does not wait.
    run.running.store(false, Ordering::Release);
    sink.wait_for_space(PERIOD);
}

/// FR-CAP-008 "Loss while the worker ends": the worker that sees the end of
/// the run also sees its reason. Without the reason it reports no loss.
#[test]
fn fr_cap_008_the_reason_of_a_loss_is_there_before_the_run_ends() {
    let run = run_with(Settings::default());
    // The stop callback cannot write the reason while another thread reads it.
    let reader = run.error.read().expect("error");
    let callback = {
        let run = Arc::clone(&run);
        std::thread::Builder::new()
            .name("stop-callback".to_owned())
            .spawn(move || device_stopped(&run, "Microphone lost"))
            .expect("thread")
    };
    std::thread::sleep(Duration::from_millis(50));
    assert!(
        run.running.load(Ordering::Acquire),
        "ended without a reason"
    );
    drop(reader);
    callback.join().expect("callback");
    assert!(!run.running.load(Ordering::Acquire));
    assert_eq!(
        run.error.read().expect("error").as_deref(),
        Some("Microphone lost")
    );
}

/// FR-CAP-008: the device link shows the loss before the input closes.
/// In the Windows 10 and Windows 11 VMs (2026-12-09) the close of a
/// removed USB microphone blocked for about 2 s, and the loss came 2.0 s to
/// 2.3 s after the last audio. A requested stop gives no loss.
#[test]
fn fr_cap_008_microphone_loss_shows_before_the_input_closes() {
    use crate::device_link::{DeviceLink, LinkStatus};
    let link = DeviceLink::default();
    let run = run_with(Settings::default());
    run.opened.store(true, Ordering::Release);
    run.last_data_us.store(0, Ordering::Release);
    link.connected(&run.config.device_id);
    let mut seen_at_close = None;
    let result = end_capture(
        &run,
        &link,
        Err("Microphone lost: no audio for 500 ms".to_owned()),
        || seen_at_close = Some(link.snapshot()),
    );
    assert_eq!(
        result,
        Err("Microphone lost: no audio for 500 ms".to_owned())
    );
    let seen = seen_at_close.expect("the input closed");
    assert_eq!(seen.status, LinkStatus::Lost);
    assert_eq!(seen.losses, 1);
    assert_eq!(
        seen.last_error.as_deref(),
        Some("Microphone lost: no audio for 500 ms")
    );
    assert!(!run.running.load(Ordering::Acquire));

    // The stop callback of a removed input: no error from the loop.
    let link = DeviceLink::default();
    let run = run_with(Settings::default());
    run.opened.store(true, Ordering::Release);
    link.connected(&run.config.device_id);
    device_stopped(&run, "Microphone lost: the audio input stopped");
    let mut seen_at_close = None;
    assert_eq!(
        end_capture(&run, &link, Ok(()), || seen_at_close =
            Some(link.snapshot())),
        Ok(())
    );
    assert_eq!(
        seen_at_close.map(|state| (state.status, state.losses)),
        Some((LinkStatus::Lost, 1))
    );

    // A requested stop: no error, so the link does not show a loss.
    let link = DeviceLink::default();
    let run = run_with(Settings::default());
    run.opened.store(true, Ordering::Release);
    link.connected(&run.config.device_id);
    run.running.store(false, Ordering::Release);
    let mut closed = false;
    assert_eq!(end_capture(&run, &link, Ok(()), || closed = true), Ok(()));
    assert!(closed);
    assert_eq!(link.snapshot().status, LinkStatus::Connected);
}

/// FR-CAP-009: a camera session opens the selected microphone, but not
/// after the user stopped the capture.
#[test]
fn fr_cap_009_a_camera_session_wants_the_selected_microphone() {
    use crate::device_link::LinkStatus;
    let service = AudioService::new();
    let mut settings = Settings::default();
    settings.audio.device_id = Some("mic:Contact".to_owned());
    service.apply_settings(Arc::new(settings));
    let wanted = |service: &AudioService| {
        let wanted = service.wanted.lock().expect("lock").clone();
        wanted.map(|config| config.device_id)
    };
    assert!(!service.needs_restart());
    service.want_for_session();
    assert_eq!(wanted(&service).as_deref(), Some("mic:Contact"));
    assert!(service.needs_restart());

    // The open failed and the session ended: no more retries.
    service.link.lost("mic:Contact", "gone", None);
    service.release_session();
    assert_eq!(wanted(&service), None);
    assert_eq!(service.link.status(), LinkStatus::Idle);

    // A capture that the user started and that is lost is still wanted.
    *service.wanted.lock().expect("lock") = Some(AudioConfig::default());
    service.link.lost("auto", "gone", None);
    service.release_session();
    assert_eq!(wanted(&service).as_deref(), Some("auto"));
    assert_eq!(service.link.status(), LinkStatus::Lost);

    // The user stopped the capture: a session does not open it again.
    service.stop_by_user();
    service.want_for_session();
    assert_eq!(wanted(&service), None);
    assert_eq!(service.status()["stopped_by_user"], true);
}

/// FR-CAP-009: a stop wins over an open that was decided before it.
#[test]
fn fr_cap_009_no_open_after_the_user_stopped_the_capture() {
    let service = simulated();
    let config = || AudioConfig::from_settings(crate::sim::MICROPHONE_ID, &Settings::default());
    // The supervisor read the wanted input, and then the user stopped it.
    service.want_for_session();
    service.stop_by_user();
    service.start_run(config(), Opener::Retry).expect("no open");
    assert!(!service.is_running());
    // The same for a start of the user in another browser.
    service.start_run(config(), Opener::User).expect("no open");
    assert!(!service.is_running());
    // A later start of the user opens it.
    service
        .start(config(), Arc::new(Settings::default()))
        .expect("start");
    assert!(service.is_running());
    service.stop();
}

/// FR-CAP-009: the supervisor decided to open an input again, and then the
/// user started another configuration. The start of the user stays.
#[test]
fn fr_cap_009_the_supervisor_does_not_replace_a_later_start() {
    let service = simulated();
    let old = AudioConfig::from_settings(crate::sim::MICROPHONE_ID, &Settings::default());
    let mut settings = Settings::default();
    settings.audio.abs_threshold_db -= 3.0;
    let new = AudioConfig::from_settings(crate::sim::MICROPHONE_ID, &settings);
    assert_ne!(old, new);
    service
        .start(new.clone(), Arc::new(settings))
        .expect("start");
    for opener in [Opener::Retry, Opener::Replace] {
        service.start_run(old.clone(), opener).expect("no open");
        let run = service.active_run().expect("runs");
        assert_eq!(run.config, new);
    }
    // The same configuration that already runs does not open again.
    let run = service.active_run().expect("runs");
    service.start_run(new, Opener::Retry).expect("no open");
    assert!(Arc::ptr_eq(&run, &service.active_run().expect("runs")));
    service.stop();
}

/// FR-CAP-009: after an error of a start command, the end of the session
/// ends the retries.
#[test]
fn fr_cap_009_a_failed_start_does_not_keep_the_microphone_of_a_session() {
    let service = simulated();
    service.want_for_session();
    let gone = AudioConfig::from_settings("mic:Gone", &Settings::default());
    service
        .start(gone, Arc::new(Settings::default()))
        .expect_err("no such input");
    assert!(service.wanted.lock().expect("lock").is_some());
    service.release_session();
    assert!(service.wanted.lock().expect("lock").is_none());
    assert!(!service.needs_restart());
}

/// FR-CAP-009 "Another selection": a change of the equipment profile or of
/// the setting opens the newly selected input, also in place of a lost one.
#[test]
fn fr_cap_009_a_change_of_the_selection_replaces_the_input() {
    use crate::device_link::LinkStatus;
    let service = simulated();
    let wanted = || {
        let wanted = service.wanted.lock().expect("lock").clone();
        wanted.map(|config| config.device_id)
    };
    // Nothing is wanted: a selection opens no input.
    service.follow_selection("mic:Gone");
    assert_eq!(wanted(), None);
    let simulated = AudioConfig::from_settings(crate::sim::MICROPHONE_ID, &Settings::default());
    service
        .start(simulated, Arc::new(Settings::default()))
        .expect("start");
    let run = service.active_run().expect("runs");
    service.follow_selection(crate::sim::MICROPHONE_ID);
    assert!(Arc::ptr_eq(&run, &service.active_run().expect("runs")));

    service.follow_selection("mic:Gone");
    assert!(!service.is_running(), "the former input stops");
    assert_eq!(wanted().as_deref(), Some("mic:Gone"));
    assert_eq!(service.link.status(), LinkStatus::Lost);
    service.follow_selection(crate::sim::MICROPHONE_ID);
    assert!(service.is_running());
    // The user stopped the capture: a selection does not open it.
    service.stop_by_user();
    service.follow_selection("mic:Gone");
    assert_eq!(wanted(), None);
    service.stop();
}

/// After a stop, the status shows the stored microphone, not the input of
/// the capture that ended: a client can select another one before the start.
#[test]
fn fr_cap_009_the_status_shows_the_stored_microphone_after_a_stop() {
    let service = simulated();
    let select = |id: &str| {
        let mut settings = Settings::default();
        settings.audio.device_id = Some(id.to_owned());
        service.apply_settings(Arc::new(settings));
    };
    let shown = || service.status()["config"]["device_id"].clone();
    select("mic:Former");
    let start = |id: &str| {
        let config = AudioConfig::from_settings(id, &service.settings());
        let _ = service.start(config, service.settings());
    };
    start(crate::sim::MICROPHONE_ID);
    // The simulated input opens; the station lost the input "mic:Former".
    service.follow_selection("mic:Former");
    assert_eq!(shown(), "mic:Former");
    service.stop_by_user();
    select("mic:Next");
    assert_eq!(shown(), "mic:Next");

    // The simulated microphone is never stored: it stays selected.
    start(crate::sim::MICROPHONE_ID);
    service.stop();
    assert_eq!(shown(), crate::sim::MICROPHONE_ID);
}

/// FR-CAP-008 "Fault of the audio worker": a panic of the DSP worker is a
/// lost microphone, and the supervisor opens the input again. Before, the
/// status showed a running microphone that found no sound.
#[test]
fn fr_cap_008_a_fault_of_the_audio_worker_is_a_lost_microphone_that_starts_again() {
    use crate::device_link::LinkStatus;
    let service = simulated();
    let config = AudioConfig::from_settings(crate::sim::MICROPHONE_ID, &Settings::default());
    service
        .start(config, Arc::new(Settings::default()))
        .expect("start");
    let run = service.active_run().expect("runs");
    let wait = |what: &str, done: &dyn Fn() -> bool| {
        let started = Instant::now();
        while !done() {
            assert!(started.elapsed() < Duration::from_secs(10), "{what}");
            std::thread::sleep(Duration::from_millis(5));
        }
    };
    wait("audio arrives", &|| {
        service.link.status() == LinkStatus::Connected
    });
    run.fault.store(true, Ordering::Relaxed);
    wait("the loss shows", &|| {
        service.link.status() == LinkStatus::Lost
    });
    let status = service.status();
    assert_eq!(status["running"], false, "{status}");
    assert_eq!(status["error"], WORKER_FAULT, "{status}");
    wait("the supervisor opens the input", &|| {
        service.supervise();
        service.link.status() == LinkStatus::Connected
    });
    assert!(service.is_running());
    assert_eq!(service.link.snapshot().recoveries, 1);
    service.stop();
}

fn simulated() -> AudioService {
    let scenario = include_str!("../../../testdata/scenarios/basic_ap10.json");
    let scenario = serde_json::from_str(scenario).expect("scenario");
    let devices = crate::sim::SimDevices::new(scenario, "basic_ap10.json".into());
    AudioService::with_simulator(devices.expect("devices"))
}
