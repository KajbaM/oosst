//! The sensor manager: one thread for each selected device (FR-SEN-001,
//! FR-SEN-002).

use super::{
    queue::Intake, FoundSensor, SensorAdapter, SensorInfo, SensorSink, SensorStream, Stop,
};
use arc_swap::ArcSwap;
use oosst_core::{
    sensor::clock::{ClockStats, SensorClock},
    settings::SensorSettings,
};
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    sync::{
        atomic::{AtomicBool, AtomicI64, AtomicU64, Ordering},
        Arc, Mutex, MutexGuard, PoisonError, Weak,
    },
    time::{Duration, Instant},
};

/// The wait before the next try to open a device.
const RETRY: Duration = Duration::from_secs(1);
/// The longest wait for the end of a device thread after a stop request.
pub const CLOSE_LIMIT: Duration = Duration::from_secs(1);
/// The largest number of selected devices.
pub const MAX_SELECTED: usize = 16;
/// The reason after a panic of a driver.
pub const DRIVER_FAULT: &str = "Internal error in the sensor driver. Read the station log";

/// A selected device, as the library stores it (`app_setting`, docs/16
/// §4.5).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Selection {
    pub transport: String,
    pub name: String,
}

/// The state of the connection of a selected device.
#[derive(Clone, Default)]
pub struct Link {
    pub connected: bool,
    /// The reason of the last loss, while the device is not connected.
    pub error: Option<String>,
    pub battery_pct: Option<f64>,
    pub signal_pct: Option<f64>,
    pub firmware: Option<String>,
    /// How often the device was lost since the start of the station.
    pub losses: u64,
    pub streams: Vec<Arc<SensorStream>>,
    /// The clock model of the open device after its first samples.
    pub clock: Option<ClockStats>,
}

/// The shared state of one selected device.
pub struct DeviceState {
    pub id: String,
    pub selection: Selection,
    /// The number of the device in the log: an id or a name can have a
    /// hardware address (FR-SEN-006).
    pub number: u64,
    link: Mutex<Link>,
}

impl DeviceState {
    fn with<T>(&self, change: impl FnOnce(&mut Link) -> T) -> T {
        change(&mut self.link.lock().unwrap_or_else(PoisonError::into_inner))
    }

    pub fn link(&self) -> Link {
        self.with(|link| link.clone())
    }

    pub(super) fn set_health(&self, battery_pct: Option<f64>, signal_pct: Option<f64>) {
        self.with(|link| (link.battery_pct, link.signal_pct) = (battery_pct, signal_pct));
    }

    pub(super) fn set_clock(&self, clock: ClockStats) {
        self.with(|link| link.clock = Some(clock));
    }

    fn lost(&self, reason: String) {
        self.with(|link| {
            if link.connected {
                link.losses += 1;
            }
            // A retry each second gives a new line only for a new reason.
            if link.connected || link.error.as_deref() != Some(&reason) {
                tracing::warn!(sensor = self.number, reason, "Sensor not connected");
            }
            link.connected = false;
            link.clock = None;
            (link.battery_pct, link.signal_pct) = (None, None);
            link.error = Some(reason);
            link.streams.iter().for_each(|stream| stream.closed());
        });
    }
}

/// The running thread of a device.
struct Run {
    stop: Arc<Stop>,
    ended: Arc<AtomicBool>,
}

struct Device {
    state: Arc<DeviceState>,
    run: Option<Run>,
}

/// The sensors of the station.
pub struct Sensors {
    adapters: Vec<Arc<dyn SensorAdapter>>,
    enabled: AtomicBool,
    devices: Mutex<BTreeMap<String, Device>>,
    /// The streams of the devices, for the session actor. The list is
    /// empty while the sensors are off.
    streams: ArcSwap<Vec<Arc<SensorStream>>>,
    /// Instant 0 of the sensor clock.
    pub origin: Instant,
    next_number: AtomicU64,
    /// `sensors.arrival_latency_ms` in µs.
    latency_us: Arc<AtomicI64>,
    /// Serialises the changes of the selection (library, then memory).
    pub(super) change: tokio::sync::Mutex<()>,
}

impl Default for Sensors {
    fn default() -> Self {
        Self::new(Vec::new())
    }
}

impl Sensors {
    pub fn new(adapters: Vec<Arc<dyn SensorAdapter>>) -> Self {
        Self {
            adapters,
            enabled: AtomicBool::new(false),
            devices: Mutex::new(BTreeMap::new()),
            streams: ArcSwap::from_pointee(Vec::new()),
            origin: Instant::now(),
            next_number: AtomicU64::new(1),
            latency_us: Arc::default(),
            change: tokio::sync::Mutex::new(()),
        }
    }

    fn devices(&self) -> MutexGuard<'_, BTreeMap<String, Device>> {
        self.devices.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn enabled(&self) -> bool {
        self.enabled.load(Ordering::Acquire)
    }

    pub(super) fn adapters(&self) -> impl Iterator<Item = &Arc<dyn SensorAdapter>> {
        self.adapters.iter()
    }

    /// The open streams. One atomic read while the sensors are off.
    pub fn streams(&self) -> arc_swap::Guard<Arc<Vec<Arc<SensorStream>>>> {
        self.streams.load()
    }

    /// The selected devices, in the order of their ids.
    pub fn selected(&self) -> Vec<Arc<DeviceState>> {
        let devices = self.devices();
        devices.values().map(|d| Arc::clone(&d.state)).collect()
    }

    /// The devices that the transports find, with the transport name.
    /// Blocks: call it off the async threads.
    pub fn discover(&self) -> Vec<(&'static str, Result<Vec<FoundSensor>, String>)> {
        self.adapters
            .iter()
            .map(|adapter| {
                let found =
                    std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| adapter.discover()))
                        .unwrap_or_else(|_| Err(DRIVER_FAULT.to_owned()));
                (adapter.transport(), found)
            })
            .collect()
    }

    /// Applies the settings (FR-SEN-002, FR-SEN-003). Does not wait for a
    /// device.
    pub fn apply(self: &Arc<Self>, settings: &SensorSettings) {
        let latency_us = i64::from(settings.arrival_latency_ms) * 1_000;
        self.latency_us.store(latency_us, Ordering::Relaxed);
        if self.enabled() != settings.enabled {
            self.enable(settings.enabled);
        }
    }

    /// Opens or closes the selected devices.
    pub fn enable(self: &Arc<Self>, enabled: bool) {
        let mut devices = self.devices();
        self.enabled.store(enabled, Ordering::Release);
        for device in devices.values_mut() {
            if enabled {
                self.start(device);
            } else {
                stop(device);
            }
        }
        drop(devices);
        self.publish_streams();
    }

    /// Selects the device `id` and opens it when the sensors are on.
    pub fn select(self: &Arc<Self>, id: &str, selection: Selection) {
        let mut devices = self.devices();
        let device = devices.entry(id.to_owned()).or_insert_with(|| Device {
            state: Arc::new(DeviceState {
                id: id.to_owned(),
                selection,
                number: self.next_number.fetch_add(1, Ordering::Relaxed),
                link: Mutex::default(),
            }),
            run: None,
        });
        if self.enabled() {
            self.start(device);
        }
    }

    pub fn is_selected(&self, id: &str) -> bool {
        self.devices().contains_key(id)
    }

    /// Forgets the device `id`, and waits until it is closed, at most
    /// [`CLOSE_LIMIT`]. Blocks: call it off the async threads.
    pub fn forget(&self, id: &str) {
        let Some(mut device) = self.devices().remove(id) else {
            return;
        };
        let run = device.run.take();
        self.publish_streams();
        let Some(run) = run else { return };
        run.stop.request();
        let end = Instant::now() + CLOSE_LIMIT;
        while !run.ended.load(Ordering::Acquire) {
            if Instant::now() >= end {
                // The thread cannot reach the station: its streams are gone.
                tracing::error!(sensor = device.state.number, "Sensor driver does not close");
                return;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    fn start(self: &Arc<Self>, device: &mut Device) {
        if device.run.is_some() {
            return;
        }
        let state = Arc::clone(&device.state);
        let adapter = self
            .adapters
            .iter()
            .find(|adapter| adapter.transport() == state.selection.transport);
        let Some(adapter) = adapter.map(Arc::clone) else {
            state.lost(format!(
                "This station has no transport `{}`",
                state.selection.transport
            ));
            return;
        };
        let run = Run {
            stop: Arc::default(),
            ended: Arc::default(),
        };
        let (stop, ended, manager) = (
            Arc::clone(&run.stop),
            Arc::clone(&run.ended),
            Arc::downgrade(self),
        );
        let origin = self.origin;
        let thread = Arc::clone(&state);
        let spawned = std::thread::Builder::new()
            .name(format!("sensor-{}", state.number))
            .spawn(move || {
                supervise(&manager, adapter.as_ref(), &thread, &stop, origin);
                ended.store(true, Ordering::Release);
            });
        match spawned {
            Ok(_) => device.run = Some(run),
            Err(error) => state.lost(format!("Could not start the sensor thread: {error}")),
        }
    }

    fn publish_streams(&self) {
        let devices = self.devices();
        let streams = devices
            .values()
            .filter(|device| device.run.is_some())
            .flat_map(|device| device.state.with(|link| link.streams.clone()))
            .collect();
        self.streams.store(Arc::new(streams));
    }
}

fn stop(device: &mut Device) {
    if let Some(run) = device.run.take() {
        run.stop.request();
    }
    device.state.with(|link| {
        *link = Link {
            losses: link.losses,
            ..Link::default()
        };
    });
}

/// Keeps one device open until the stop request (FR-SEN-001). A loss and a
/// panic of the driver have the same effect: a reason, and a new try.
fn supervise(
    manager: &Weak<Sensors>,
    adapter: &dyn SensorAdapter,
    state: &Arc<DeviceState>,
    stop: &Arc<Stop>,
    origin: Instant,
) {
    while !stop.wait(Duration::ZERO) {
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            connect(manager, adapter, state, stop, origin)
        }))
        .unwrap_or_else(|_| {
            tracing::error!(sensor = state.number, "Sensor driver panicked");
            Err(DRIVER_FAULT.to_owned())
        });
        // After a stop request, the manager has set the state.
        if stop.wait(Duration::ZERO) {
            return;
        }
        state.lost(result.err().unwrap_or_else(|| "The sensor stopped".into()));
        stop.wait(RETRY);
    }
}

fn connect(
    manager: &Weak<Sensors>,
    adapter: &dyn SensorAdapter,
    state: &Arc<DeviceState>,
    stop: &Arc<Stop>,
    origin: Instant,
) -> Result<(), String> {
    let mut device = adapter.open(&state.id)?;
    let info = device.info();
    info.streams.iter().try_for_each(super::StreamSpec::check)?;
    let mut kinds: Vec<_> = info.streams.iter().map(|stream| stream.kind).collect();
    kinds.sort();
    if kinds.windows(2).any(|pair| pair[0] == pair[1]) {
        return Err("The sensor declares one stream kind two times".to_owned());
    }
    let streams = streams_of(adapter.transport(), state, &info);
    let Some(manager) = manager.upgrade() else {
        return Ok(());
    };
    let set_latency_us = Arc::clone(&manager.latency_us);
    // Under the lock of the devices: a stop request after this check also
    // removes these streams.
    {
        let _devices = manager.devices();
        if stop.wait(Duration::ZERO) {
            return Ok(());
        }
        state.with(|link| {
            link.connected = true;
            link.error = None;
            link.firmware.clone_from(&info.firmware);
            link.streams.clone_from(&streams);
        });
    }
    manager.publish_streams();
    drop(manager);
    tracing::info!(
        sensor = state.number,
        transport = adapter.transport(),
        kinds = ?info.streams.iter().map(|s| s.kind.id()).collect::<Vec<_>>(),
        "Sensor connected"
    );
    let mut sink = SensorSink {
        stop: Arc::clone(stop),
        origin,
        clock: SensorClock::new(),
        latency_us: None,
        set_latency_us,
        streams: streams.into_iter().map(Intake::new).collect(),
        device: Arc::clone(state),
    };
    device.run(&mut sink)
}

/// The streams of the open device. A stream of the former connection with
/// the same content goes on, with its counters and its sample numbers.
fn streams_of(
    transport: &'static str,
    state: &DeviceState,
    info: &SensorInfo,
) -> Vec<Arc<SensorStream>> {
    let former = state.with(|link| link.streams.clone());
    info.streams
        .iter()
        .map(|spec| {
            let same = former
                .iter()
                .find(|stream| stream.spec == *spec && stream.firmware == info.firmware);
            same.map_or_else(
                || {
                    let device = Arc::from(state.id.as_str());
                    Arc::new(SensorStream::new(
                        device,
                        state.number,
                        transport,
                        info,
                        spec.clone(),
                    ))
                },
                Arc::clone,
            )
        })
        .collect()
}

impl Drop for Sensors {
    fn drop(&mut self) {
        for device in self.devices().values() {
            if let Some(run) = &device.run {
                run.stop.request();
            }
        }
    }
}
