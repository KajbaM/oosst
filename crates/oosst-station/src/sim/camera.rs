//! The simulated camera (FR-CAP-011, docs/14 §8.4, docs/19 §4.3).
//!
//! It renders the scenario frame for each frame period in real time and
//! delivers it in the scenario pixel format through the camera capture
//! boundary ([`FrameSource`]). It also produces the scenario faults:
//! - driver frame drops (`camera.drop_probability`): the sequence number
//!   jumps;
//! - timestamp jitter (`camera.jitter_us`);
//! - disconnects (`camera_disconnect` events): `next_frame` fails and the
//!   device cannot be opened until the fault window ends. The control
//!   values go back to their defaults (the device lost power);
//! - lower modes: the scenario rate divided by 1, 2 or 4;
//! - auto-exposure priority (a control): half the mode rate (FR-CAP-012);
//! - USB bandwidth (`camera.usb_speed_mbps`): a mode above the budget does
//!   not start, as the V4L2 driver refuses it with `ENOSPC` (FR-CAP-002).
//!
//! With `camera.frame_loop` (`soak-frame-loop`), the sensor keeps the
//! frames of the loop and delivers them again, so a load test measures the
//! station and not the render workers of the simulator.
//!
//! In the record mode of `record-raw --simulate` (FR-DATA-009) the sensor
//! does not skip a late frame: it delivers each frame of the scenario in
//! order, and the capture loop waits for the vision thread.
//!
//! The sensor keeps the frame clock on its own thread, as camera hardware
//! does. Render workers make the frames of the next indices ahead of their
//! time (`render_ahead`, `replay-determinism` design D8), because one
//! thread cannot render and encode a 640×480 frame at 250 fps. The capture
//! thread only receives the frames, so the MJPEG encoder does not use the
//! time budget of the capture thread (A4).

use super::SimDevices;
use crate::camera::frame_time::{DriverStamp, ExposurePoint};
use crate::camera::{CameraModeSetting, FrameSource, RawFrame, SourceFormat};
use oosst_core::simulator::render::frame_draws;
use oosst_core::simulator::scenario::{in_fault, FaultDevice, PixelFormat};
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc,
};

/// Frames behind schedule before the camera skips to the current frame.
const LATE_FRAMES: i64 = 3;

/// Frames that the sensor thread can deliver before the capture thread
/// takes them, like the buffers of a driver.
const QUEUED_FRAMES: usize = 2;

/// Scenario time of the mid-exposure of frame `index`, µs.
fn frame_time_us(fps: f64, index: u64) -> i64 {
    libm::round(index as f64 * 1e6 / fps) as i64
}

/// The first frame index at or after scenario time `t_us`.
fn frame_index_at(fps: f64, t_us: i64) -> u64 {
    libm::ceil(t_us.max(0) as f64 * fps / 1e6) as u64
}

/// Opens the simulated camera in `mode`. Fails during a disconnect fault,
/// for a mode that the camera does not have, and for a mode above the USB
/// budget.
pub fn open(
    simulator: &Arc<SimDevices>,
    mode: &CameraModeSetting,
) -> Result<Box<dyn FrameSource>, String> {
    if !simulator.camera_connected() {
        return Err("Simulated camera is disconnected (scenario fault)".to_owned());
    }
    let divider = simulator
        .divider(mode)
        .ok_or_else(|| "The simulated camera does not have this mode".to_owned())?;
    let scenario = &simulator.scenario;
    let speed = scenario.camera.usb_speed_mbps;
    if speed > 0
        && oosst_core::devices::bandwidth::check(
            &mode.fourcc,
            mode.width,
            mode.height,
            crate::camera::bandwidth::mode_fps(mode),
            speed,
        )
        .level
            == oosst_core::devices::bandwidth::BandwidthLevel::Insufficient
    {
        return Err(crate::camera::bandwidth::insufficient_message(
            mode,
            &simulator.modes_json(),
            Some(speed),
        ));
    }
    let next_index = (frame_index_at(scenario.fps, simulator.now_us()) / divider + 1) * divider;
    let format = SourceFormat {
        width: mode.width,
        height: mode.height,
        stride: scenario.format.stride(mode.width),
        fourcc: mode.fourcc.clone(),
        period_us: libm::round(scenario.frame_period_us() * divider as f64) as i64,
    };
    let stop = Arc::new(AtomicBool::new(false));
    let mut sensor = SimSensor {
        simulator: Arc::clone(simulator),
        width: format.width,
        height: format.height,
        divider,
        next_index,
        sequence: 0,
        last_arrival: None,
        stop: Arc::clone(&stop),
        ahead: None,
        frame_loop: FrameLoop::default(),
    };
    sensor.fill_frame_loop()?;
    // The frame clock starts after the render of the frame loop.
    sensor.next_index = (frame_index_at(scenario.fps, simulator.now_us()) / divider + 1) * divider;
    let (sender, frames) = std::sync::mpsc::sync_channel(QUEUED_FRAMES);
    let read = Arc::new(AtomicBool::new(false));
    let first_read = Arc::clone(&read);
    let thread = std::thread::Builder::new()
        .name("sim-camera".to_owned())
        .spawn(move || {
            // This thread takes the place of the camera hardware, which other
            // programs cannot delay.
            crate::thread_priority::raise(crate::thread_priority::Class::Critical);
            // The frame clock starts at the first read of the pipeline. Under
            // a full CPU load a new thread can start 100 ms late; the camera
            // then does not skip the frames of this time
            // (`thread-start-priority` design D4).
            while !first_read.load(Ordering::Acquire) && !sensor.stop.load(Ordering::Relaxed) {
                std::thread::park_timeout(std::time::Duration::from_millis(1));
            }
            sensor.start_clock();
            while !sensor.stop.load(Ordering::Relaxed) {
                let frame = sensor.next_frame();
                let failed = frame.is_err();
                // A closed channel means that the camera closed.
                if sender.send(frame).is_err() || failed {
                    break;
                }
            }
            sensor.keep_frame_loop();
        })
        .map_err(|error| format!("Could not start the simulated camera: {error}"))?;
    crate::thread_priority::raise_started(&thread, crate::thread_priority::Class::Critical);
    Ok(Box::new(SimCamera {
        simulator: Arc::clone(simulator),
        format,
        frames: Some(frames),
        stop,
        read,
        thread: Some(thread),
    }))
}

/// One JPEG of the current scene for the setup preview and Find target
/// when no pipeline runs.
pub fn preview_jpeg(simulator: &Arc<SimDevices>) -> Result<Vec<u8>, String> {
    if !simulator.camera_connected() {
        return Err("Simulated camera is disconnected (scenario fault)".to_owned());
    }
    let t_us = simulator.now_us();
    let index = frame_index_at(simulator.scenario.fps, t_us);
    let luma = simulator
        .renderer
        .render(&simulator.trajectory(), t_us, index);
    let [width, height] = simulator.scenario.resolution;
    encode_jpeg(&luma, width, height, simulator.scenario.mjpeg_quality)
}

thread_local! {
    /// The render buffers of each render-ahead worker thread, kept from
    /// one frame to the next: a frame does not allocate a new frame plane
    /// (NFR-REL-002).
    static RENDER_SCRATCH: std::cell::RefCell<(oosst_core::simulator::render::RenderScratch, Vec<u8>)> =
        std::cell::RefCell::default();
}

fn encode_jpeg(luma: &[u8], width: u32, height: u32, quality: u8) -> Result<Vec<u8>, String> {
    oosst_codec::encode_luma(luma, width, height, quality)
        .map_err(|error| format!("Simulated frame: {error}"))
}

/// The capture side of the simulated camera: it receives the frames of the
/// sensor thread.
struct SimCamera {
    simulator: Arc<SimDevices>,
    format: SourceFormat,
    frames: Option<std::sync::mpsc::Receiver<Result<RawFrame, String>>>,
    stop: Arc<AtomicBool>,
    /// Set at the first read: it starts the frame clock of the thread.
    read: Arc<AtomicBool>,
    thread: Option<std::thread::JoinHandle<()>>,
}

impl Drop for SimCamera {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        // Closing the channel ends a send that waits for a free buffer.
        drop(self.frames.take());
        if let Some(thread) = self.thread.take() {
            if thread.join().is_err() {
                tracing::warn!("The simulated camera thread stopped with a panic");
            }
        }
        // No camera runs: the record mode microphone runs in real time.
        self.simulator.clear_camera_clock();
    }
}

/// The sensor of the simulated camera. It runs on its own thread.
struct SimSensor {
    simulator: Arc<SimDevices>,
    width: u32,
    height: u32,
    /// Scenario frames per mode frame (1, 2 or 4).
    divider: u64,
    /// The next scenario frame index to deliver.
    next_index: u64,
    /// The driver sequence number of the next frame. Drops make it jump.
    sequence: u32,
    last_arrival: Option<std::time::Instant>,
    /// Set when the camera closes.
    stop: Arc<AtomicBool>,
    /// The render workers of a scenario camera (design D8); `None` for a
    /// dataset camera and before the first scenario frame.
    ahead: Option<super::render_ahead::RenderAhead>,
    /// The kept frames of `camera.frame_loop`.
    frame_loop: FrameLoop,
}

/// The kept frames of `camera.frame_loop` (`soak-frame-loop`), by frame
/// index, for one trajectory version.
#[derive(Default)]
pub(super) struct FrameLoop {
    version: Option<u64>,
    /// The width and height of the frames.
    size: (u32, u32),
    frames: std::collections::BTreeMap<u64, Vec<u8>>,
}

impl SimSensor {
    /// The next recorded frame of a dataset (FR-DATA-009), at its time
    /// after the playback base. Before the arm and after the last frame,
    /// no frame arrives. The first frame is the first frame of the dataset:
    /// it does not depend on the time that the station needed to start.
    fn next_dataset_frame(
        &mut self,
        simulator: &SimDevices,
        playback: &super::dataset::Playback,
    ) -> Result<RawFrame, String> {
        loop {
            let (Some(base), Some(record)) =
                (playback.base(simulator.now_us()), playback.next_frame())
            else {
                if self.stop.load(Ordering::Relaxed) {
                    return Err("Simulated camera closed".to_owned());
                }
                std::thread::sleep(std::time::Duration::from_millis(20));
                continue;
            };
            let t_us = base + record.t_us - playback.t0_us;
            // The frames do not run ahead of a late audio thread.
            while !playback.frame_may_start(t_us) {
                if self.stop.load(Ordering::Relaxed) {
                    return Err("Simulated camera closed".to_owned());
                }
                std::thread::sleep(std::time::Duration::from_millis(1));
            }
            let due = simulator.instant_at(t_us);
            let now = std::time::Instant::now();
            if due > now {
                std::thread::sleep(due - now);
            }
            playback.frame_delivered();
            simulator
                .stats
                .frames_delivered
                .fetch_add(1, Ordering::Relaxed);
            return Ok(RawFrame {
                bytes: record.bytes.clone(),
                sequence: record.seq as u32,
                stamp: Some(DriverStamp {
                    t_us,
                    point: ExposurePoint::Middle,
                }),
                exposure_us: (record.exposure_us > 0).then_some(record.exposure_us),
                // The frame arrives at its dataset time, also when a slow
                // pipeline made the sensor wait: the frame time then does
                // not fall back to a late arrival (FR-DATA-009).
                arrived_at: due,
                damaged: false,
            });
        }
    }
}

impl FrameSource for SimCamera {
    fn format(&self) -> &SourceFormat {
        &self.format
    }

    fn next_frame(&mut self) -> Result<RawFrame, String> {
        self.read.store(true, Ordering::Release);
        if let Some(thread) = &self.thread {
            thread.thread().unpark();
        }
        let frame = self
            .frames
            .as_ref()
            .and_then(|frames| frames.recv().ok())
            .unwrap_or_else(|| Err("Simulated camera stopped".to_owned()))?;
        if let Some(playback) = &self.simulator.playback {
            playback.frame_received();
        }
        Ok(frame)
    }

    /// The driver clock of the simulated camera is the scenario time.
    fn driver_origin_us(&self, origin: std::time::Instant) -> Option<i64> {
        Some(self.simulator.scenario_us(origin))
    }

    /// The dataset camera of `replay` and the camera in record mode drop no
    /// frame (FR-DATA-009). The scenario camera of a live session behaves
    /// like a real camera.
    fn lossless(&self) -> bool {
        self.simulator.lossless()
    }
}

impl SimSensor {
    /// Starts the frame clock now: the next frame is the first frame of
    /// the divider after the current scenario time.
    fn start_clock(&mut self) {
        let fps = self.simulator.scenario.fps;
        self.next_index =
            (frame_index_at(fps, self.simulator.now_us()) / self.divider + 1) * self.divider;
    }

    /// Renders and encodes the next frame at its time (FR-CAP-011).
    fn next_frame(&mut self) -> Result<RawFrame, String> {
        let simulator = Arc::clone(&self.simulator);
        if let Some(playback) = simulator.playback.clone() {
            return self.next_dataset_frame(&simulator, &playback);
        }
        let scenario = &simulator.scenario;
        let stats = &simulator.stats;
        loop {
            // Auto-exposure priority halves the delivered rate.
            let step = if simulator.controls.half_rate() {
                self.divider * 2
            } else {
                self.divider
            };
            let index = self.next_index;
            let t_us = frame_time_us(scenario.fps, index);
            let due = simulator.instant_at(t_us);
            let now = std::time::Instant::now();
            if due > now {
                std::thread::sleep(due - now);
            } else if !simulator.record_mode()
                && simulator.scenario_us(now) - t_us
                    > LATE_FRAMES * step as i64 * libm::round(scenario.frame_period_us()) as i64
            {
                // The thread fell behind: skip to the current frame. The
                // sequence jump shows as driver drops (A10).
                let late = u64::try_from(simulator.scenario_us(now) - t_us).unwrap_or(0);
                stats.max_late_us.fetch_max(late, Ordering::Relaxed);
                let current = frame_index_at(scenario.fps, simulator.scenario_us(now));
                let skipped = current.saturating_sub(index) / step;
                stats.frames_late.fetch_add(skipped, Ordering::Relaxed);
                self.sequence = self.sequence.wrapping_add(skipped as u32);
                self.next_index = index + (skipped.max(1)) * step;
                continue;
            }
            self.next_index = index + step;
            if in_fault(&simulator.events(), t_us, FaultDevice::Camera) {
                stats.camera_disconnects.fetch_add(1, Ordering::Relaxed);
                // The device lost power: it forgets its control values.
                simulator.controls.reset();
                return Err("Simulated camera disconnected (scenario fault)".to_owned());
            }
            let sequence = self.sequence;
            self.sequence = self.sequence.wrapping_add(1);
            let (drop_draw, jitter_draw) = frame_draws(scenario.seed, index);
            if drop_draw < scenario.camera.drop_probability {
                stats.frames_dropped.fetch_add(1, Ordering::Relaxed);
                simulator.note_camera_frame(t_us);
                continue;
            }
            let jitter_us = if scenario.camera.jitter_us > 0.0 {
                libm::round(scenario.camera.jitter_us * jitter_draw) as i64
            } else {
                0
            };
            let bytes = self.rendered(&simulator, index, step)?;
            // The frame arrives at its scenario time, also when it is late
            // in record mode: the frame time then does not fall back to a
            // late arrival (FR-DATA-009).
            let mut arrived_at = simulator.instant_at(t_us + jitter_us);
            if let Some(last) = self.last_arrival {
                arrived_at = arrived_at.max(last + std::time::Duration::from_micros(1));
            }
            self.last_arrival = Some(arrived_at);
            stats.frames_delivered.fetch_add(1, Ordering::Relaxed);
            // The camera clock of the record mode microphone (design D7).
            simulator.note_camera_frame(t_us);
            return Ok(RawFrame {
                bytes,
                sequence,
                // The scenario renders the frame at mid-exposure.
                stamp: Some(DriverStamp {
                    t_us: t_us + jitter_us,
                    point: ExposurePoint::Middle,
                }),
                exposure_us: None,
                arrived_at,
                damaged: false,
            });
        }
    }
}

impl SimSensor {
    /// The bytes of scenario frame `index`, rendered ahead by the workers
    /// (FR-CAP-011, design D8). With `camera.frame_loop`, the bytes of the
    /// loop frame of `index`, rendered once (`soak-frame-loop`).
    fn rendered(
        &mut self,
        simulator: &Arc<SimDevices>,
        index: u64,
        step: u64,
    ) -> Result<Vec<u8>, String> {
        let frames = u64::from(simulator.scenario.camera.frame_loop);
        if frames == 0 {
            return self.render(simulator, index, step);
        }
        self.check_loop_version(simulator);
        let source = simulator
            .trajectory()
            .loop_frame_index(simulator.scenario.fps, frames, index);
        self.loop_frame(simulator, source, step)
    }

    /// Clears the frame loop after a change of the script origin.
    fn check_loop_version(&mut self, simulator: &SimDevices) {
        let version = simulator.script_changes();
        let size = (self.width, self.height);
        if self.frame_loop.version != Some(version) || self.frame_loop.size != size {
            self.frame_loop = FrameLoop {
                version: Some(version),
                size,
                frames: std::collections::BTreeMap::new(),
            };
        }
    }

    /// The bytes of loop frame `source`, rendered once.
    fn loop_frame(
        &mut self,
        simulator: &Arc<SimDevices>,
        source: u64,
        step: u64,
    ) -> Result<Vec<u8>, String> {
        if let Some(bytes) = self.frame_loop.frames.get(&source) {
            return Ok(bytes.clone());
        }
        let bytes = self.render(simulator, source, step)?;
        self.frame_loop.frames.insert(source, bytes.clone());
        Ok(bytes)
    }

    /// Renders each frame of the frame loop before the first frame, or
    /// takes them from the last closed camera (`thread-priority` design
    /// D5). A real camera does not render, and the render workers run at
    /// the normal priority: other programs can delay them, and the sensor
    /// then skips frames. Without a frame loop, it does nothing.
    fn fill_frame_loop(&mut self) -> Result<(), String> {
        let simulator = Arc::clone(&self.simulator);
        let frames = u64::from(simulator.scenario.camera.frame_loop);
        if frames == 0 {
            return Ok(());
        }
        let kept = simulator
            .frame_loop
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .take();
        if let Some(kept) = kept {
            self.frame_loop = kept;
        }
        self.check_loop_version(&simulator);
        let sources = simulator
            .trajectory()
            .loop_frame_sources(simulator.scenario.fps, frames);
        for source in sources {
            self.loop_frame(&simulator, source, 1)?;
        }
        // The loop does not use the workers again.
        self.ahead = None;
        Ok(())
    }

    /// Gives the frames of the frame loop back to the devices, for the
    /// next open.
    fn keep_frame_loop(&mut self) {
        if self.frame_loop.frames.is_empty() {
            return;
        }
        *self
            .simulator
            .frame_loop
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) =
            Some(std::mem::take(&mut self.frame_loop));
    }

    /// The bytes of scenario frame `index` from the render workers.
    fn render(
        &mut self,
        simulator: &Arc<SimDevices>,
        index: u64,
        step: u64,
    ) -> Result<Vec<u8>, String> {
        if self.ahead.is_none() {
            let workers = super::render_ahead::worker_count();
            self.ahead = Some(super::render_ahead::RenderAhead::new(
                workers,
                super::render_ahead::depth_for(workers),
            )?);
        }
        let Some(ahead) = self.ahead.as_ref() else {
            unreachable!("the workers were created above");
        };
        // Read the version before the trajectory: a frame of a newer
        // trajectory under the older version is cleared by the next take,
        // and a frame of an older trajectory never gets the newer version.
        let version = simulator.script_changes();
        let (width, height) = (self.width, self.height);
        ahead.take(index, step, version, || {
            let simulator = Arc::clone(simulator);
            let trajectory = simulator.trajectory();
            Arc::new(move |index| {
                let scenario = &simulator.scenario;
                let render_started = std::time::Instant::now();
                let t_us = frame_time_us(scenario.fps, index);
                let bytes = RENDER_SCRATCH.with_borrow_mut(|(scratch, luma)| {
                    simulator
                        .renderer
                        .render_into(&trajectory, t_us, index, scratch, luma);
                    match scenario.format {
                        PixelFormat::Mjpeg => {
                            encode_jpeg(luma, width, height, scenario.mjpeg_quality)
                        }
                        format => Ok(format.pack(luma, width, height)),
                    }
                })?;
                let frame_us =
                    u64::try_from(render_started.elapsed().as_micros()).unwrap_or(u64::MAX);
                simulator
                    .stats
                    .max_frame_us
                    .fetch_max(frame_us, Ordering::Relaxed);
                simulator
                    .stats
                    .frames_rendered
                    .fetch_add(1, Ordering::Relaxed);
                Ok(bytes)
            })
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ACCURACY: &str = include_str!("../../../../testdata/scenarios/accuracy_ap10.json");

    /// A sensor at scenario frame `next_index` of the scenario camera.
    fn sensor(simulator: &Arc<SimDevices>, next_index: u64) -> SimSensor {
        let [width, height] = simulator.scenario.resolution;
        SimSensor {
            simulator: Arc::clone(simulator),
            width,
            height,
            divider: 1,
            next_index,
            sequence: 0,
            last_arrival: None,
            stop: Arc::new(AtomicBool::new(false)),
            ahead: None,
            frame_loop: FrameLoop::default(),
        }
    }

    /// FR-DATA-009 "First frame of a replay": the dataset camera starts with
    /// the first frame, also when the station needed some seconds to start.
    /// Before, it skipped the frames of this time, so a replay on a slow
    /// computer lost its first shot. A camera that opens again goes on
    /// after its last frame.
    #[test]
    fn fr_data_009_the_dataset_camera_starts_with_the_first_frame() {
        let folder = crate::sim::tests::dataset_folder();
        let simulator = SimDevices::from_dataset(&folder).expect("devices");
        let _ = std::fs::remove_dir_all(&folder);
        let playback = simulator.playback.clone().expect("playback");
        playback.arm();
        playback.note_decided_until(i64::MAX);
        let mut numbers = Vec::new();
        for frames in [2, 3] {
            // The clock of a station that runs for 4 s at 100 fps.
            let mut sensor = sensor(&simulator, 400);
            for _ in 0..frames {
                numbers.push(sensor.next_frame().expect("frame").sequence);
            }
        }
        assert_eq!(numbers, [0, 1, 2, 3, 4]);
        assert!(playback.next_frame().is_none(), "the end of the dataset");
    }

    /// FR-DATA-009, A10: a frame that the camera pipeline did not receive is
    /// missing, also when the camera opens again. The counters of the
    /// pipeline start again then.
    #[test]
    fn fr_data_009_the_missing_frames_include_a_camera_that_opens_again() {
        let folder = crate::sim::tests::dataset_folder();
        let simulator = SimDevices::from_dataset(&folder).expect("devices");
        let _ = std::fs::remove_dir_all(&folder);
        let playback = simulator.playback.clone().expect("playback");
        playback.arm();
        playback.note_decided_until(i64::MAX);
        assert_eq!(playback.missing_frames(), 5);
        let read = |frames: u64| {
            let mut source = open(&simulator, &simulator.mode()).expect("open");
            (0..frames).for_each(|_| drop(source.next_frame().expect("frame")));
        };
        read(2);
        // The queue of the closed camera can hold more frames.
        let left = playback.frames[..]
            .iter()
            .filter(|frame| {
                playback
                    .next_frame()
                    .is_some_and(|next| next.seq <= frame.seq)
            })
            .count() as u64;
        assert_eq!(playback.missing_frames(), 3);
        read(left);
        assert_eq!(playback.missing_frames(), 3 - left);
    }

    /// Devices of the accuracy scenario (no drops, no jitter) and the frame
    /// index that is 10 frames late.
    fn ten_frames_late(record: bool) -> (Arc<SimDevices>, u64) {
        let path = std::path::PathBuf::from(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../testdata/scenarios/accuracy_ap10.json"
        ));
        let simulator = if record {
            SimDevices::load_recording(&path)
        } else {
            let scenario =
                oosst_core::simulator::scenario::Scenario::from_json(ACCURACY).expect("scenario");
            SimDevices::new(scenario, path)
        }
        .expect("devices");
        std::thread::sleep(std::time::Duration::from_millis(200));
        let current = frame_index_at(simulator.scenario.fps, simulator.now_us());
        (simulator, current - 10)
    }

    /// FR-DATA-009 (design D2 of `lossless-record-simulator`): in record
    /// mode a sensor that is 10 frames late delivers each index in order,
    /// at its scenario time, and counts no late frame.
    #[test]
    fn fr_data_009_record_mode_sensor_delivers_each_late_frame() {
        let (simulator, late) = ten_frames_late(true);
        let mut sensor = sensor(&simulator, late);
        for k in 0..=10_u64 {
            let frame = sensor.next_frame().expect("frame");
            let t_us = frame_time_us(simulator.scenario.fps, late + k);
            assert_eq!(u64::from(frame.sequence), k);
            assert_eq!(frame.stamp.map(|stamp| stamp.t_us), Some(t_us));
            assert_eq!(frame.arrived_at, simulator.instant_at(t_us));
        }
        assert_eq!(simulator.stats.frames_late.load(Ordering::Relaxed), 0);
        assert_eq!(simulator.stats.frames_delivered.load(Ordering::Relaxed), 11);
        // The camera clock is at the newest delivered frame (design D7).
        assert_eq!(
            simulator.camera_clock_us(),
            Some(frame_time_us(simulator.scenario.fps, late + 10))
        );
    }

    /// FR-DATA-009 (design D7): a closed camera clears the camera clock.
    #[test]
    fn fr_data_009_closed_camera_clears_the_camera_clock() {
        let (simulator, _) = ten_frames_late(true);
        let mut source = open(&simulator, &simulator.mode()).expect("open");
        let frame = source.next_frame().expect("frame");
        // The sensor can be up to its queue ahead of the capture thread.
        assert!(simulator.camera_clock_us() >= frame.stamp.map(|stamp| stamp.t_us));
        drop(source);
        assert_eq!(simulator.camera_clock_us(), None);
    }

    /// FR-CAP-011, A4: without record mode the late sensor still skips to
    /// the current frame and counts the skipped frames.
    #[test]
    fn fr_cap_011_live_sensor_skips_late_frames_and_counts_them() {
        let (simulator, late) = ten_frames_late(false);
        let mut sensor = sensor(&simulator, late);
        let frame = sensor.next_frame().expect("frame");
        let skipped = simulator.stats.frames_late.load(Ordering::Relaxed);
        assert!(skipped >= 10, "{skipped} late frames");
        assert_eq!(u64::from(frame.sequence), skipped);
        assert!(
            frame.stamp.map_or(0, |stamp| stamp.t_us)
                >= frame_time_us(simulator.scenario.fps, late + 10)
        );
    }

    /// Devices of the accuracy scenario with `camera.frame_loop` `frames`.
    fn looped(frames: u32) -> Arc<SimDevices> {
        let mut value: serde_json::Value = serde_json::from_str(ACCURACY).expect("json");
        value["camera"]["frame_loop"] = serde_json::json!(frames);
        let scenario = oosst_core::simulator::scenario::Scenario::from_json(&value.to_string())
            .expect("scenario");
        SimDevices::new(scenario, std::path::PathBuf::from("looped.json")).expect("devices")
    }

    /// `soak-frame-loop`: with `camera.frame_loop` the sensor delivers the
    /// frame of the loop index, renders each loop frame once, and after the
    /// first pass renders no more frames, also in the next shot.
    #[test]
    fn fr_sim_001_frame_loop_renders_each_frame_once_and_plays_it_again() {
        const FRAMES: u64 = 8;
        let simulator = looped(FRAMES as u32);
        let plain = {
            let scenario =
                oosst_core::simulator::scenario::Scenario::from_json(ACCURACY).expect("scenario");
            SimDevices::new(scenario, std::path::PathBuf::from("plain.json")).expect("devices")
        };
        let mut reference = super::tests::sensor(&plain, 0);
        let mut sensor = sensor(&simulator, 0);
        let trajectory = simulator.trajectory();
        let fps = simulator.scenario.fps;
        let hold = |cycle: usize| {
            libm::ceil(trajectory.cycles()[cycle].hold_start_us as f64 * fps / 1e6) as u64
        };
        let mut expect = |index: u64, bytes: &[u8]| {
            let source = trajectory.loop_frame_index(fps, FRAMES, index);
            let expected = reference.rendered(&plain, source, 1).expect("frame");
            assert!(
                bytes == expected,
                "frame {index} is not loop frame {source}"
            );
        };
        // The first pass: the hold of the first shot and one frame without
        // the target.
        for index in (0..2).chain(hold(0)..hold(0) + FRAMES) {
            let bytes = sensor.rendered(&simulator, index, 1).expect("frame");
            expect(index, &bytes);
        }
        // Let the workers finish the frames that they render ahead.
        drop(sensor.ahead.take());
        let rendered = simulator.stats.frames_rendered.load(Ordering::Relaxed);
        assert!(rendered > FRAMES, "{rendered} frames rendered");
        // The hold of the next shot and the frames between the shots.
        for index in (hold(1)..hold(1) + 3 * FRAMES).chain(hold(1) - 20..hold(1) - 10) {
            let bytes = sensor.rendered(&simulator, index, 1).expect("frame");
            expect(index, &bytes);
        }
        assert!(sensor.ahead.is_none(), "the loop started the workers again");
        assert_eq!(
            simulator.stats.frames_rendered.load(Ordering::Relaxed),
            rendered
        );
        assert_eq!(simulator.status_json()["camera"]["frame_loop"], FRAMES);
    }

    /// `thread-priority` design D5: the sensor renders the frame loop
    /// before its first frame, so the frames of the loop do not wait for
    /// the render workers. A sensor that opens again takes the kept frames
    /// and renders none.
    #[test]
    fn fr_sim_001_frame_loop_is_rendered_before_the_first_frame_and_kept() {
        const FRAMES: u64 = 8;
        let simulator = looped(FRAMES as u32);
        let trajectory = simulator.trajectory();
        let fps = simulator.scenario.fps;
        let rendered = || simulator.stats.frames_rendered.load(Ordering::Relaxed);
        let mut first = sensor(&simulator, 0);
        first.fill_frame_loop().expect("fill");
        assert!(first.ahead.is_none(), "the workers still run");
        let filled = rendered();
        assert!(filled > FRAMES, "{filled} frames rendered");
        let hold = libm::ceil(trajectory.cycles()[1].hold_start_us as f64 * fps / 1e6) as u64;
        for index in (0..3).chain(hold..hold + 3 * FRAMES) {
            first.rendered(&simulator, index, 1).expect("frame");
        }
        assert_eq!(rendered(), filled, "a frame of the loop was rendered again");
        first.keep_frame_loop();
        let mut second = sensor(&simulator, hold);
        second.fill_frame_loop().expect("fill");
        assert_eq!(rendered(), filled, "the second open rendered frames");
        assert!(second.ahead.is_none());
        second.rendered(&simulator, hold, 1).expect("frame");
        assert_eq!(rendered(), filled);
    }

    #[test]
    fn fr_cap_011_frame_times_follow_the_scenario_rate() {
        assert_eq!(frame_time_us(100.0, 3), 30_000);
        assert_eq!(frame_index_at(100.0, 30_000), 3);
        assert_eq!(frame_index_at(100.0, 30_001), 4);
        assert_eq!(frame_time_us(60.0, 60), 1_000_000);
    }
}
