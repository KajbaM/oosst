use super::*;
use crate::sensors::{Selection, SensorBatch, Sensors as Manager};
use oosst_core::settings::SensorSettings;
use std::path::PathBuf;

const SCENARIO: &str = include_str!("../../../../testdata/scenarios/sensors_ap10.json");
const IMU: &str = "oosst-sim-imu";

fn devices(change: impl FnOnce(&mut serde_json::Value)) -> Arc<SimDevices> {
    let mut json: serde_json::Value = serde_json::from_str(SCENARIO).expect("json");
    change(&mut json);
    let scenario = super::super::Scenario::from_json(&json.to_string()).expect("scenario");
    SimDevices::new(scenario, PathBuf::from("test")).expect("devices")
}

fn model(devices: &SimDevices) -> SensorModel {
    SensorModel::new(&devices.scenario, &devices.trajectory()).expect("model")
}

/// The messages of the first 20 s of each device.
fn messages(devices: &SimDevices) -> Vec<Vec<Message>> {
    let model = model(devices);
    let of = |device: &Device| {
        (0..20 * SECOND_US / device.message_us)
            .filter_map(|number| device.message(&model, number))
            .collect()
    };
    DEVICES.iter().map(of).collect()
}

/// FR-SEN-008: two runs with one seed give equal samples of each kind.
#[test]
fn fr_sen_008_the_same_seed_gives_equal_samples() {
    let first = messages(&devices(|_| {}));
    assert_eq!(first, messages(&devices(|_| {})));
    assert_ne!(first, messages(&devices(|json| json["seed"] = json!(43))));
    let samples = |device: usize, stream: usize| -> usize {
        let of = |message: &Message| message.streams[stream].len();
        first[device].iter().map(of).sum()
    };
    assert_eq!(samples(0, 0), 20, "one heart rate each second");
    assert!((15..=35).contains(&samples(0, 1)), "{}", samples(0, 1));
    assert_eq!(samples(1, 0), 500);
    assert_eq!(samples(1, 1), 20);
    assert_eq!(samples(2, 0), 20_000);
    assert_eq!(samples(3, 0), 20_000);
}

/// FR-SEN-008: the messages have each sample one time, also with a rate
/// that does not divide the interval.
#[test]
fn fr_sen_008_the_messages_have_no_gap() {
    let devices = devices(|json| json["sensors"]["imu"]["rate_hz"] = json!(333.0));
    let times: Vec<i64> = messages(&devices)[2]
        .iter()
        .flat_map(|message| match &message.streams[0] {
            Samples::Imu(rows) => rows.iter().map(|row| row.t_us).collect::<Vec<_>>(),
            other => panic!("{other:?}"),
        })
        .collect();
    let expected: Vec<i64> = (0..6_660).map(|k| sample_time_us(333.0, k)).collect();
    assert_eq!(times, expected);
}

/// FR-SEN-008, FR-EXT-002: the scenario selects the sensors, and an old
/// scenario has none.
#[test]
fn fr_sen_008_an_old_scenario_has_no_sensor() {
    let found = |devices: &Arc<SimDevices>| -> Vec<(String, Vec<StreamKind>)> {
        let adapters = adapters(Some(devices));
        let list = adapters.iter().flat_map(|a| a.discover().expect("list"));
        list.map(|f| (f.device.id, f.streams.iter().map(|s| s.kind).collect()))
            .collect()
    };
    let all = found(&devices(|_| {}));
    assert_eq!(all.len(), 4);
    assert_eq!(all[2], (IMU.to_owned(), vec![StreamKind::Imu]));
    let one = devices(|json| json["sensors"] = json!({"hr": {"rr": false}}));
    assert_eq!(
        found(&one),
        [("oosst-sim-hr".to_owned(), vec![StreamKind::HrBpm])]
    );
    let old = devices(|json| {
        json.as_object_mut().expect("object").remove("sensors");
    });
    assert!(adapters(Some(&old)).is_empty());
    assert!(adapters(None).is_empty());
}

/// The simulated IMU behind the sensor manager.
struct Live {
    devices: Arc<SimDevices>,
    manager: Arc<Manager>,
    batches: Vec<SensorBatch>,
}

impl Live {
    fn new() -> Self {
        let devices = devices(|json| {
            json["sensors"]["latency_ms"] = json!(0.3);
            json["sensors"]["latency_jitter_ms"] = json!(1.7);
        });
        let manager = Arc::new(Manager::new(adapters(Some(&devices))));
        let selection = Selection {
            transport: "simulator".to_owned(),
            name: "IMU".to_owned(),
        };
        manager.select(IMU, selection);
        manager.apply(&SensorSettings {
            enabled: true,
            ..SensorSettings::default()
        });
        Self {
            devices,
            manager,
            batches: Vec::new(),
        }
    }

    /// Takes the batches until `done`. A busy computer can make a step
    /// late, so the limit is long.
    fn until(&mut self, what: &str, done: impl Fn(&Self) -> bool) {
        let end = Instant::now() + Duration::from_secs(30);
        while !done(self) {
            assert!(Instant::now() < end, "{what} did not come in 30 s");
            for stream in self.manager.streams().iter() {
                self.batches.extend(std::iter::from_fn(|| stream.pop()));
            }
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    fn counter(&self, name: &str) -> u64 {
        let streams = self.manager.streams();
        let counters = streams.first().map(|stream| stream.counters(true));
        counters.map_or(0, |all| all[name].as_u64().expect("counter"))
    }

    fn inject(&self, event: serde_json::Value) -> Event {
        let event = serde_json::from_value(event).expect("event");
        self.devices.inject(event).expect("inject")
    }

    fn link(&self) -> crate::sensors::Link {
        self.manager.selected()[0].link()
    }

    /// The error of the time of the newest sample. The noise of a sample
    /// tells its number, and the number gives its true time.
    fn time_error_us(&self) -> i64 {
        let batch = self.batches.last().expect("batch");
        let Samples::Imu(rows) = &*batch.samples else {
            panic!("{batch:?}");
        };
        let last = rows.last().expect("sample");
        let t_us = last.t_us + self.devices.scenario_us(self.manager.origin);
        let model = model(&self.devices);
        let near = u64::try_from(t_us / 1_000).expect("time");
        let (true_us, _) = (near.saturating_sub(100)..near + 100)
            .filter_map(|index| model.imu_sample(index))
            .find(|(_, record)| *record == last.record)
            .expect("the sample of the model");
        t_us - true_us
    }
}

/// FR-SEN-003, FR-SEN-008: the samples come with their rate, and the
/// station gets their time from the clock of the device.
#[test]
fn fr_sen_003_the_simulated_imu_has_a_fine_clock() {
    let mut live = Live::new();
    live.until("4 s of samples", |live| live.counter("received") > 4_000);
    let clock = live.link().clock.expect("clock");
    assert_eq!(format!("{:?}", clock.method), "RoundTrip");
    assert_eq!((clock.restarts, clock.refused_answers), (0, 0));
    assert_eq!((live.counter("lost"), live.counter("refused")), (0, 0));
    // The delays of FR-SEN-003 (0.3 to 2 ms) permit an error of 1.5 ms.
    let error_us = live.time_error_us();
    assert!(error_us.abs() <= 1_500, "{error_us} µs");
}

/// FR-SEN-001, FR-SEN-008: a disconnect is a loss with a reason, and the
/// station opens the sensor again.
#[test]
fn fr_sen_008_a_disconnect_fault_ends_and_the_samples_come_again() {
    let mut live = Live::new();
    live.until("samples", |live| live.counter("received") > 100);
    let event = live.inject(json!({"type": "sensor_disconnect", "t_s": 0.1,
        "duration_s": 0.5, "sensor": "imu"}));
    live.until("the loss", |live| live.link().losses == 1);
    live.until("the reconnect", |live| live.link().connected);
    let back_us = live.devices.now_us() - event.window_us().expect("window").1;
    assert!(back_us > 0, "{back_us}");
    let before = live.counter("received");
    live.until("new samples", |live| live.counter("received") > before);
    assert_eq!(live.link().losses, 1);
    assert_eq!(live.link().error, None);
}

/// FR-SEN-008: lost samples are counted, and the connection stays. A clock
/// jump gives a new segment and no refused sample.
#[test]
fn fr_sen_008_lost_samples_and_a_clock_jump_are_visible() {
    let mut live = Live::new();
    live.until("samples", |live| live.counter("received") > 1_500);
    live.inject(json!({"type": "sensor_drop", "t_s": 0.1, "duration_s": 0.5, "sensor": "imu"}));
    // An event for another sensor has no effect.
    live.inject(json!({"type": "sensor_drop", "t_s": 0.1, "duration_s": 60, "sensor": "hr"}));
    live.until("the loss", |live| live.counter("lost") >= 480);
    let before = live.counter("received");
    live.until("new samples", |live| live.counter("received") > before);
    assert!((480..=520).contains(&live.counter("lost")));
    live.inject(json!({"type": "sensor_clock_jump", "t_s": 0.1, "jump_ms": -2_000}));
    live.until("the restart", |live| {
        live.link().clock.is_some_and(|clock| clock.restarts == 1)
    });
    let before = live.counter("received");
    live.until("new samples", |live| {
        live.counter("received") > before + 500
    });
    assert_eq!((live.link().losses, live.counter("refused")), (0, 0));
}
