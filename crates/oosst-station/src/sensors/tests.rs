//! FR-SEN-001, FR-SEN-002, FR-SEN-006: the queue, the manager and the
//! listing with a scripted transport.

use super::{
    manager::{CLOSE_LIMIT, DRIVER_FAULT},
    queue::{BatchClock, SensorBatch, QUEUE_BATCHES},
    *,
};
use crate::{access::Role, sources::SourceListing};
use oosst_core::{
    sensor::clock::{ClockQuality, ClockSegment, ClockStats},
    settings::SensorSettings,
    stream::{HrRrRecord, ImuRecord, Timed, TriggerForceRecord},
};
use serde_json::{json, Value};
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};

type Script = dyn Fn(&str, u64, &mut SensorSink) -> Result<(), String> + Send + Sync;

/// A transport with scripted devices. The script gets the device id and the
/// number of the open.
struct Fake {
    ids: Vec<&'static str>,
    kind: StreamKind,
    opens: Arc<AtomicU64>,
    open_now: Arc<AtomicUsize>,
    script: Arc<Script>,
}

struct Device {
    id: String,
    open: u64,
    kind: StreamKind,
    open_now: Arc<AtomicUsize>,
    script: Arc<Script>,
}

fn spec(kind: StreamKind) -> StreamSpec {
    let uniform = kind.layout() == oosst_core::stream::Layout::Uniform;
    StreamSpec {
        kind,
        rate_hz: uniform.then_some(1_000.0),
        meta: match json!({"acc_lsb_per_g": 2048.0, "gyro_lsb_per_dps": 16.0}) {
            Value::Object(meta) if kind == StreamKind::Imu => meta,
            _ => Default::default(),
        },
    }
}

impl SensorAdapter for Fake {
    fn transport(&self) -> &'static str {
        "fake"
    }
    fn discover(&self) -> Result<Vec<FoundSensor>, String> {
        let found = self.ids.iter().map(|id| FoundSensor {
            device: DeviceInfo {
                id: (*id).to_owned(),
                name: format!("Sensor {id}"),
                transport: "fake",
                available: true,
                capabilities: Vec::new(),
            },
            streams: Vec::new(),
        });
        Ok(found.collect())
    }
    fn open(&self, id: &str) -> Result<Box<dyn OpenSensor>, String> {
        if !self.ids.contains(&id) {
            return Err(format!("No device {id}"));
        }
        self.open_now.fetch_add(1, Ordering::SeqCst);
        Ok(Box::new(Device {
            id: id.to_owned(),
            open: self.opens.fetch_add(1, Ordering::SeqCst) + 1,
            kind: self.kind,
            open_now: Arc::clone(&self.open_now),
            script: Arc::clone(&self.script),
        }))
    }
}

impl OpenSensor for Device {
    fn info(&self) -> SensorInfo {
        SensorInfo {
            name: format!("Sensor {}", self.id),
            firmware: Some("1.0".to_owned()),
            streams: vec![spec(self.kind)],
        }
    }
    fn run(&mut self, sink: &mut SensorSink) -> Result<(), String> {
        (self.script)(&self.id, self.open, sink)
    }
}

impl Drop for Device {
    fn drop(&mut self) {
        self.open_now.fetch_sub(1, Ordering::SeqCst);
    }
}

pub(crate) struct Rig {
    pub sensors: Arc<Sensors>,
    opens: Arc<AtomicU64>,
    open_now: Arc<AtomicUsize>,
}

pub(crate) fn rig(
    ids: &[&'static str],
    kind: StreamKind,
    script: impl Fn(&str, u64, &mut SensorSink) -> Result<(), String> + Send + Sync + 'static,
) -> Rig {
    let (opens, open_now) = (Arc::default(), Arc::default());
    let adapter = Fake {
        ids: ids.to_vec(),
        kind,
        opens: Arc::clone(&opens),
        open_now: Arc::clone(&open_now),
        script: Arc::new(script),
    };
    Rig {
        sensors: Arc::new(Sensors::new(vec![Arc::new(adapter)])),
        opens,
        open_now,
    }
}

pub(crate) fn selection(id: &str) -> Selection {
    Selection {
        transport: "fake".to_owned(),
        name: format!("Sensor {id}"),
    }
}

/// Runs until the stop request, without data.
pub(crate) fn idle(sink: &SensorSink) -> Result<(), String> {
    while !sink.wait(Duration::from_millis(50)) {}
    Ok(())
}

/// Waits for `done`. A busy computer can make a step late.
pub(crate) fn wait_until(what: &str, done: impl Fn() -> bool) {
    let end = Instant::now() + Duration::from_secs(20);
    while !done() {
        assert!(Instant::now() < end, "{what} did not come in 20 s");
        std::thread::sleep(Duration::from_millis(5));
    }
}

pub(crate) fn force(times: impl IntoIterator<Item = i64>, force_n: f32) -> Samples {
    let row = |t_us| Timed {
        t_us,
        record: TriggerForceRecord { force_n },
    };
    Samples::TriggerForce(times.into_iter().map(row).collect())
}

pub(crate) fn stream(kind: StreamKind) -> Arc<SensorStream> {
    let info = SensorInfo::default();
    Arc::new(SensorStream::new(
        Arc::from("a"),
        1,
        "fake",
        &info,
        spec(kind),
    ))
}

fn batches(stream: &SensorStream) -> Vec<SensorBatch> {
    std::iter::from_fn(|| stream.pop()).collect()
}

pub(crate) fn clock() -> BatchClock {
    let segment = ClockSegment {
        t_dev_us: 0,
        t_us: 0,
        drift_ppm: 0.0,
        quality: ClockQuality::Fine,
    };
    BatchClock {
        segment,
        stats: ClockStats::default(),
    }
}

/// FR-SEN-001: a full queue drops the oldest batch and counts it.
#[test]
fn fr_sen_001_a_full_queue_keeps_the_newest_256_batches() {
    let stream = stream(StreamKind::TriggerForce);
    let mut intake = Intake::new(Arc::clone(&stream));
    for batch in 0..300 {
        intake.push(force([batch * 20_000], 2.0), clock(), batch * 20_000);
    }
    assert_eq!(stream.waiting(), QUEUE_BATCHES);
    let counters = stream.counters(true);
    assert_eq!(counters["dropped_batches"], 44);
    assert_eq!(counters["dropped_samples"], 44);
    assert_eq!(counters["received"], 300);
    let rows = batches(&stream);
    // The numbers show the loss.
    assert_eq!((rows[0].first, rows[255].first), (44, 299));
}

/// FR-SEN-001: a stalled actor. A sensor uses no place of the command
/// inbox, which takes the aim samples and the shots.
#[tokio::test]
async fn fr_sen_001_a_sensor_uses_no_place_of_the_command_inbox() {
    let rig = rig(&["a"], StreamKind::TriggerForce, |_, _, sink| {
        for _ in 0..300 {
            let now_us = sink.time_us(Instant::now());
            sink.without_device_time();
            sink.push(0, force([now_us], 2.0), Instant::now());
        }
        idle(sink)
    });
    let (commands, _inbox) = tokio::sync::mpsc::channel(128);
    let sensors = Arc::clone(&rig.sensors);
    commands
        .send(crate::Command::Sensors(sensors))
        .await
        .expect("inbox");
    let before = commands.capacity();
    rig.sensors.select("a", selection("a"));
    rig.sensors.enable(true);
    let full = || rig.sensors.streams().first().map(|s| s.waiting()) == Some(QUEUE_BATCHES);
    wait_until("a full queue", full);
    assert_eq!(commands.capacity(), before);
}

/// FR-SEN-001, FR-SEN-003, A10: the sink refuses and counts a time that goes
/// back, a time in the future, a wrong kind and a value that is no number.
#[test]
fn fr_sen_001_wrong_samples_are_refused_and_counted() {
    let stream = stream(StreamKind::TriggerForce);
    let mut intake = Intake::new(Arc::clone(&stream));
    intake.push(force([100, 200, 150, 300], 1.0), clock(), 1_000);
    intake.push(force([400], f32::NAN), clock(), 1_000);
    intake.push(force([60_000_000], 1.0), clock(), 1_000);
    let rr = Timed {
        t_us: 500,
        record: HrRrRecord { rr_ms: 800.0 },
    };
    intake.push(Samples::HrRr(vec![rr]), clock(), 1_000);
    intake.lost(7);
    intake.push(force([600], 1.0), clock(), 1_000);
    let counters = stream.counters(true);
    assert_eq!(counters["refused"], 4);
    assert_eq!(
        (&counters["received"], &counters["lost"]),
        (&json!(4), &json!(7))
    );
    let rows = batches(&stream);
    assert_eq!(rows.len(), 2);
    assert_eq!(*rows[0].samples, force([100, 200, 300], 1.0));
    // One refused sample in the first batch, then three refused and 7 lost.
    assert_eq!((rows[0].first, rows[1].first), (1, 4 + 3 + 7));
}

/// FR-SEN-001: a device that sends much more than its rate cannot fill the
/// library or the memory.
#[test]
fn fr_sen_001_a_flood_is_limited_to_the_declared_rate() {
    let stream = stream(StreamKind::TriggerForce);
    let mut intake = Intake::new(Arc::clone(&stream));
    // 100 000 samples at once, 5 s later the same again.
    intake.push(force(0..100_000, 1.0), clock(), 100_000);
    let taken = |stream: &SensorStream| -> usize {
        let rows = batches(stream);
        assert!(rows.iter().all(|row| row.samples.len() <= 512));
        rows.iter().map(|row| row.samples.len()).sum()
    };
    assert_eq!(taken(&stream), 6_250);
    intake.push(force(5_100_000..5_200_000, 1.0), clock(), 5_200_000);
    assert_eq!(taken(&stream), 6_250);
    assert_eq!(stream.counters(true)["refused"], 200_000 - 12_500);
}

/// FR-SEN-001: a panic of a driver is a loss with a reason, and the station
/// opens the device again.
#[test]
fn fr_sen_001_a_panic_of_a_sensor_thread_is_a_loss() {
    let rig = rig(&["a", "b"], StreamKind::Imu, |id, open, sink| {
        if id == "a" && open < 3 {
            panic!("test panic in a sensor driver");
        }
        idle(sink)
    });
    rig.sensors.select("a", selection("a"));
    rig.sensors.enable(true);
    let link = |id: &str| {
        let selected = rig.sensors.selected();
        selected.iter().find(|d| d.id == id).expect("device").link()
    };
    wait_until("the fault", || {
        link("a").error.as_deref() == Some(DRIVER_FAULT)
    });
    assert!(!link("a").connected);
    // The other devices and the manager go on.
    rig.sensors.select("b", selection("b"));
    wait_until("both devices", || {
        link("a").connected && link("b").connected
    });
    assert!(link("a").losses >= 1);
    assert_eq!(link("a").error, None);
}

/// FR-SEN-001, A10: after a loss the numbers and the counters go on, so the
/// storage sees one stream.
#[test]
fn fr_sen_001_a_reconnect_goes_on_with_the_stream() {
    let rig = rig(&["a"], StreamKind::TriggerForce, |_, open, sink| {
        sink.arrival(5_001_000, Instant::now());
        sink.push(0, force([5_000_000, 5_001_000], 1.0), Instant::now());
        if open == 1 {
            sink.health(Some(80.0), None);
            return Err("The cable is out".to_owned());
        }
        idle(sink)
    });
    rig.sensors.select("a", selection("a"));
    rig.sensors.enable(true);
    let link = || rig.sensors.selected()[0].link();
    wait_until("the loss", || link().error.is_some());
    assert_eq!(link().error.as_deref(), Some("The cable is out"));
    assert_eq!(link().battery_pct, None);
    wait_until("the second open", || link().connected);
    wait_until("the second batch", || {
        rig.sensors.streams()[0].waiting() == 2
    });
    let rows = batches(&rig.sensors.streams()[0]);
    assert_eq!((rows[0].first, rows[1].first), (0, 2));
    assert_eq!(link().losses, 1);
}

/// FR-SEN-002: without `sensors.enabled` nothing opens and nothing is in the
/// list. With it, only the selected device opens.
#[test]
fn fr_sen_002_only_the_selected_device_opens() {
    let rig = rig(&["a", "b"], StreamKind::Imu, |_, _, sink| idle(sink));
    let listing = || -> Vec<SourceListing> {
        let list = sources(&rig.sensors, Some(Role::Owner));
        list.iter().map(|s| SourceListing::of(s.as_ref())).collect()
    };
    rig.sensors.restore(
        [("a".to_owned(), selection("a"))].into(),
        &SensorSettings::default(),
    );
    std::thread::sleep(Duration::from_millis(50));
    assert_eq!(rig.opens.load(Ordering::SeqCst), 0);
    assert!(listing().is_empty());
    assert!(rig.sensors.streams().is_empty());
    assert_eq!(readiness(&rig.sensors), None);
    assert_eq!(diagnostics(&rig.sensors), Value::Null);

    rig.sensors.enable(true);
    wait_until("the open", || rig.sensors.selected()[0].link().connected);
    let list = listing();
    assert_eq!(list.len(), 2);
    assert!(list[0].status.connected && !list[1].status.connected);
    assert_eq!(list[0].devices[0].capabilities, ["imu.v1"]);
    assert_eq!(list[0].streams[0].rate_hz, Some(1_000.0));
    let sensor = |k: usize| list[k].sensor.as_ref().expect("sensor");
    assert_eq!(sensor(0)["selected"], true);
    assert_eq!(sensor(0)["streams"][0]["kind"], "imu.v1");
    assert_eq!(sensor(1)["selected"], false);
    assert_eq!(rig.opens.load(Ordering::SeqCst), 1);

    rig.sensors.enable(false);
    wait_until("the close", || rig.open_now.load(Ordering::SeqCst) == 0);
    assert!(rig.sensors.streams().is_empty());
}

/// FR-SEN-002: "Forget" closes the device within 1 s.
#[test]
fn fr_sen_002_forget_closes_the_device() {
    let rig = rig(&["a"], StreamKind::Imu, |_, _, sink| idle(sink));
    rig.sensors.select("a", selection("a"));
    rig.sensors.enable(true);
    wait_until("the open", || !rig.sensors.streams().is_empty());
    let start = Instant::now();
    rig.sensors.forget("a");
    assert!(start.elapsed() < CLOSE_LIMIT, "{:?}", start.elapsed());
    assert_eq!(rig.open_now.load(Ordering::SeqCst), 0);
    assert!(!rig.sensors.is_selected("a"));
    assert!(rig.sensors.streams().is_empty());
}

/// FR-SEN-001: a driver that does not read its stop request blocks the
/// request for 1 s only, and its samples reach nobody.
#[test]
fn fr_sen_001_a_driver_that_hangs_does_not_stop_the_station() {
    let (release, hang) = std::sync::mpsc::channel::<()>();
    let hang = Mutex::new(hang);
    let rig = rig(&["a"], StreamKind::Imu, move |_, _, _| {
        let _ = hang.lock().map(|hang| hang.recv());
        Ok(())
    });
    rig.sensors.select("a", selection("a"));
    rig.sensors.enable(true);
    wait_until("the open", || !rig.sensors.streams().is_empty());
    rig.sensors.forget("a");
    assert_eq!(rig.open_now.load(Ordering::SeqCst), 1);
    assert!(rig.sensors.streams().is_empty());
    drop(release);
    wait_until("the end of the thread", || {
        rig.open_now.load(Ordering::SeqCst) == 0
    });
}

/// FR-SEN-006: a selected sensor that is away is a warning with its name.
/// The diagnostics have the counters, and no id and no name.
#[test]
fn fr_sen_006_readiness_warns_and_diagnostics_are_anonymous() {
    let rig = rig(&["AA:BB:CC"], StreamKind::HrRr, |_, open, sink| {
        if open == 1 {
            let t_us = sink.time_us(Instant::now());
            let record = HrRrRecord { rr_ms: 833.0 };
            sink.without_device_time();
            sink.push(
                0,
                Samples::HrRr(vec![Timed { t_us, record }]),
                Instant::now(),
            );
            return Err("The sensor is off".to_owned());
        }
        idle(sink)
    });
    rig.sensors.select("AA:BB:CC", selection("AA:BB:CC"));
    rig.sensors.select("gone", selection("gone"));
    rig.sensors.enable(true);
    wait_until("the loss", || rig.sensors.selected()[0].link().losses == 1);
    let ready = readiness(&rig.sensors).expect("item");
    assert_eq!(ready["status"], "warn");
    assert_eq!(ready["devices"][0]["name"], "Sensor AA:BB:CC");
    let text = diagnostics(&rig.sensors).to_string();
    assert!(!text.contains("AA:BB") && !text.contains("833"), "{text}");
    let stream = &diagnostics(&rig.sensors)["devices"][0]["streams"][0];
    assert_eq!(stream["kind"], "hr.rr.v1");
    // The number of RR records is the heart rate (FR-SEN-040).
    assert_eq!(stream["received"], Value::Null);
    let counters = |role| {
        let list = sources(&rig.sensors, Some(role));
        SourceListing::of(list[0].as_ref()).sensor.expect("sensor")["streams"][0].clone()
    };
    assert_eq!(counters(Role::Owner)["received"], 1);
    assert_eq!(counters(Role::Coach)["received"], Value::Null);
}

/// FR-SEN-001: the station does not take a stream that it cannot store.
#[test]
fn fr_sen_001_a_wrong_stream_declaration_is_refused() {
    let check = |kind, rate_hz| {
        StreamSpec {
            rate_hz,
            ..spec(kind)
        }
        .check()
    };
    let no_scale = StreamSpec {
        meta: Default::default(),
        ..spec(StreamKind::Imu)
    };
    let error = no_scale.check().expect_err("no scale");
    assert_eq!(error, "imu.v1 has no scale `acc_lsb_per_g`");
    assert!(check(StreamKind::Imu, Some(1_000.0)).is_ok());
    assert!(check(StreamKind::HrBpm, None).is_ok());
    for (kind, rate) in [
        (StreamKind::Imu, None),
        (StreamKind::Imu, Some(f64::NAN)),
        (StreamKind::Imu, Some(0.0)),
        (StreamKind::Imu, Some(4_001.0)),
        (StreamKind::Aim, None),
    ] {
        assert!(check(kind, rate).is_err(), "{kind:?} {rate:?}");
    }
    let record = ImuRecord {
        acc: [0; 3],
        gyro: [0; 3],
    };
    assert_eq!(Samples::Imu(vec![Timed { t_us: 0, record }]).len(), 1);
}

/// FR-SEN-002: the library keeps the selection for the next start.
#[tokio::test]
async fn fr_sen_002_the_library_keeps_the_selected_sensors() {
    let folder = std::env::temp_dir().join(format!("oosst-sensors-{}", uuid::Uuid::now_v7()));
    let path = folder.join("oosst.db");
    let (store, writer) = crate::history::HistoryStore::open(path.clone()).expect("library");
    for id in ["a", "b"] {
        let row = Some(selection(id));
        writer.select_sensor(id.to_owned(), row).await.expect("row");
    }
    writer
        .select_sensor("a".to_owned(), None)
        .await
        .expect("row");
    writer.close().await.expect("close");
    drop((store, writer));
    let (store, writer) = crate::history::HistoryStore::open(path).expect("library");
    let rows = store.selected_sensors().expect("rows");
    assert_eq!(rows, [("b".to_owned(), selection("b"))].into());
    writer.close().await.expect("close");
    drop((store, writer));
    let _ = std::fs::remove_dir_all(&folder);
}

/// FR-SEN-003: the times of the device go to the sensor clock, also over a
/// restart of the device.
#[test]
fn fr_sen_003_the_sink_maps_the_device_time() {
    let stream = stream(StreamKind::TriggerForce);
    let mut intake = Intake::new(Arc::clone(&stream));
    let mut device = SensorClock::new();
    for frame in 0..50_u64 {
        // The device clock is 7 s ahead and starts again at frame 25.
        let last = if frame < 25 { 7_000_000 } else { 0 } + frame * 20_000 + 19_000;
        let arrival_us = frame as i64 * 20_000 + 21_000;
        device.arrival(last, arrival_us);
        let times = (0..20).map(|k| last as i64 - 19_000 + k * 1_000);
        intake.push_frame(force(times, 1.0), &device, arrival_us, arrival_us);
    }
    let rows = batches(&stream);
    assert_eq!(rows.len(), 50);
    let mut last_us = i64::MIN;
    for (frame, row) in rows.iter().enumerate() {
        let (first, last) = row.samples.span().expect("samples");
        assert!(first >= last_us && last >= first, "{frame}: {first} {last}");
        // The unknown latency of the link is 2 ms.
        assert!((last - (frame as i64 * 20_000 + 21_000)).abs() <= 2_000);
        last_us = last;
    }
    assert_eq!(rows[49].clock.stats.restarts, 1);
    assert_eq!(stream.counters(true)["refused"], 0);

    // Without the arrival, the clock knows no time.
    let mut intake = Intake::new(Arc::clone(&stream));
    intake.push_frame(force([1], 1.0), &SensorClock::new(), 10, 10);
    assert_eq!(stream.counters(true)["refused"], 1);
}
