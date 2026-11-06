//! The simulated camera (FR-CAP-011, docs/14 §8.4, docs/19 §4.3).
//!
//! It renders the scenario frame for each frame period in real time and
//! delivers it in the scenario pixel format through the camera capture
//! boundary ([`FrameSource`]). It also produces the scenario faults:
//! - driver frame drops (`camera.drop_probability`): the sequence number
//!   jumps;
//! - timestamp jitter (`camera.jitter_us`);
//! - disconnects (`camera_disconnect` events): `next_frame` fails and the
//!   device cannot be opened until the fault window ends.

use super::SimDevices;
use crate::camera::{FrameSource, RawFrame, SourceFormat};
use oosst_core::simulator::render::frame_draws;
use oosst_core::simulator::scenario::{in_fault, FaultDevice, PixelFormat};
use std::sync::{atomic::Ordering, Arc};

/// Frames behind schedule before the camera skips to the current frame.
const LATE_FRAMES: i64 = 3;

/// Scenario time of the mid-exposure of frame `index`, µs.
fn frame_time_us(fps: f64, index: u64) -> i64 {
    libm::round(index as f64 * 1e6 / fps) as i64
}

/// The first frame index at or after scenario time `t_us`.
fn frame_index_at(fps: f64, t_us: i64) -> u64 {
    libm::ceil(t_us.max(0) as f64 * fps / 1e6) as u64
}

/// Opens the simulated camera. Fails during a disconnect fault.
pub fn open(simulator: &Arc<SimDevices>) -> Result<Box<dyn FrameSource>, String> {
    if !simulator.camera_connected() {
        return Err("Simulated camera is disconnected (scenario fault)".to_owned());
    }
    let scenario = &simulator.scenario;
    let mode = simulator.mode();
    let next_index = frame_index_at(scenario.fps, simulator.now_us()) + 1;
    Ok(Box::new(SimCamera {
        simulator: Arc::clone(simulator),
        format: SourceFormat {
            width: mode.width,
            height: mode.height,
            stride: scenario.format.stride(mode.width),
            fourcc: mode.fourcc,
            period_us: libm::round(scenario.frame_period_us()) as i64,
        },
        next_index,
        last_arrival: None,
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
        .render(&simulator.trajectory, t_us, index);
    let [width, height] = simulator.scenario.resolution;
    encode_jpeg(&luma, width, height, simulator.scenario.mjpeg_quality)
}

fn encode_jpeg(luma: &[u8], width: u32, height: u32, quality: u8) -> Result<Vec<u8>, String> {
    let width = u16::try_from(width).map_err(|_| "Simulated frame is too wide for JPEG")?;
    let height = u16::try_from(height).map_err(|_| "Simulated frame is too high for JPEG")?;
    let mut output = Vec::new();
    jpeg_encoder::Encoder::new(&mut output, quality)
        .encode(luma, width, height, jpeg_encoder::ColorType::Luma)
        .map_err(|error| format!("Could not encode the simulated frame: {error}"))?;
    Ok(output)
}

struct SimCamera {
    simulator: Arc<SimDevices>,
    format: SourceFormat,
    next_index: u64,
    last_arrival: Option<std::time::Instant>,
}

impl FrameSource for SimCamera {
    fn format(&self) -> &SourceFormat {
        &self.format
    }

    fn next_frame(&mut self) -> Result<RawFrame, String> {
        let simulator = Arc::clone(&self.simulator);
        let scenario = &simulator.scenario;
        let stats = &simulator.stats;
        loop {
            let index = self.next_index;
            let t_us = frame_time_us(scenario.fps, index);
            let due = simulator.instant_at(t_us);
            let now = std::time::Instant::now();
            if due > now {
                std::thread::sleep(due - now);
            } else if simulator.scenario_us(now) - t_us > LATE_FRAMES * self.format.period_us {
                // The thread fell behind: skip to the current frame. The
                // sequence jump shows as driver drops (A10).
                let current = frame_index_at(scenario.fps, simulator.scenario_us(now));
                stats
                    .frames_late
                    .fetch_add(current.saturating_sub(index), Ordering::Relaxed);
                self.next_index = current.max(index + 1);
                continue;
            }
            self.next_index = index + 1;
            if in_fault(&simulator.events(), t_us, FaultDevice::Camera) {
                stats.camera_disconnects.fetch_add(1, Ordering::Relaxed);
                return Err("Simulated camera disconnected (scenario fault)".to_owned());
            }
            let (drop_draw, jitter_draw) = frame_draws(scenario.seed, index);
            if drop_draw < scenario.camera.drop_probability {
                stats.frames_dropped.fetch_add(1, Ordering::Relaxed);
                continue;
            }
            let jitter_us = if scenario.camera.jitter_us > 0.0 {
                libm::round(scenario.camera.jitter_us * jitter_draw) as i64
            } else {
                0
            };
            let luma = simulator
                .renderer
                .render(&simulator.trajectory, t_us, index);
            let bytes = match scenario.format {
                PixelFormat::Mjpeg => encode_jpeg(
                    &luma,
                    self.format.width,
                    self.format.height,
                    scenario.mjpeg_quality,
                )?,
                format => format.pack(&luma, self.format.width, self.format.height),
            };
            let mut arrived_at = simulator.instant_at(t_us + jitter_us);
            if let Some(last) = self.last_arrival {
                arrived_at = arrived_at.max(last + std::time::Duration::from_micros(1));
            }
            self.last_arrival = Some(arrived_at);
            stats.frames_delivered.fetch_add(1, Ordering::Relaxed);
            return Ok(RawFrame {
                bytes,
                sequence: index as u32,
                driver_timestamp_us: t_us + jitter_us,
                arrived_at,
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fr_cap_011_frame_times_follow_the_scenario_rate() {
        assert_eq!(frame_time_us(100.0, 3), 30_000);
        assert_eq!(frame_index_at(100.0, 30_000), 3);
        assert_eq!(frame_index_at(100.0, 30_001), 4);
        assert_eq!(frame_time_us(60.0, 60), 1_000_000);
    }
}
