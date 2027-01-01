//! Station `perf` channel (docs/17 §3.5, §3.8; FR-NET-005, FR-UI-001).
//!
//! One task sends one `perf` message per second. It reads the counters that
//! `GET /api/v1/diagnostics` also reads: the camera pipeline counters, the
//! aim latency window of the session actor (one bounded request, as the
//! diagnostics endpoint does) and the process CPU time. It never blocks the
//! capture, vision or audio threads or the session actor (A4, A5).
//!
//! The station counters are cumulative. This module keeps the counters of
//! the last 60 s and sends window values, with the windows of docs/13 §2:
//! rates over 5 s, drops over 60 s and tracking quality over 10 s.

use crate::{device_link::DeviceCondition, AppState, ServerEvent};
use serde::Serialize;
use serde_json::{json, Value};
use std::{
    collections::VecDeque,
    time::{Duration, Instant},
};

/// The channel name (docs/17 §3.5).
pub const CHANNEL: &str = "perf";
/// The channel rate (docs/17 §3.5: 1 Hz).
pub const PERIOD: Duration = Duration::from_secs(1);
const RATE_WINDOW: Duration = Duration::from_secs(5);
const DROP_WINDOW: Duration = Duration::from_secs(60);
const TRACKING_WINDOW: Duration = Duration::from_secs(10);
/// The aim latency percentiles cover the last 5 s of samples.
const LATENCY_WINDOW: Duration = Duration::from_secs(5);
/// Upper limit of the latency window (5 s at 250 fps, and more).
const LATENCY_MAX_SAMPLES: usize = 2048;

/// Latency percentiles in ms.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct Latency {
    pub p50: f64,
    pub p95: f64,
    /// The number of samples in the window.
    pub samples: usize,
}

/// The latency from the frame time to the `aim` emission of the session
/// actor (`lat_capture_ms`, NFR-LAT-001). The session actor owns it.
#[derive(Debug, Default)]
pub struct LatencyWindow {
    samples: VecDeque<(Instant, Duration)>,
}

impl LatencyWindow {
    /// Records the latency of one sample that the actor sends at `at`.
    pub fn record(&mut self, at: Instant, latency: Duration) {
        self.samples.push_back((at, latency));
        while self.samples.len() > LATENCY_MAX_SAMPLES
            || self
                .samples
                .front()
                .is_some_and(|(time, _)| at.saturating_duration_since(*time) > LATENCY_WINDOW)
        {
            self.samples.pop_front();
        }
    }

    /// The nearest-rank p50 and p95 of the last 5 s, or `None` without
    /// samples.
    pub fn percentiles(&self, now: Instant) -> Option<Latency> {
        let mut values: Vec<Duration> = self
            .samples
            .iter()
            .filter(|(time, _)| now.saturating_duration_since(*time) <= LATENCY_WINDOW)
            .map(|(_, latency)| *latency)
            .collect();
        if values.is_empty() {
            return None;
        }
        values.sort_unstable();
        let rank = |p: f64| {
            let index = ((p * values.len() as f64).ceil() as usize).clamp(1, values.len()) - 1;
            values[index].as_secs_f64() * 1000.0
        };
        Some(Latency {
            p50: rank(0.5),
            p95: rank(0.95),
            samples: values.len(),
        })
    }
}

/// The aim latency split into its stages, each over the last 5 s, in ms
/// (NFR-LAT-001, NFR-REL-002, `shot-work-flat` design D1). For each
/// sample the three stages add up to the aim latency.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct LatencyStages {
    /// Frame time to the end of the tracker call that released the sample.
    /// A classified sample includes the look-ahead frame (FR-DET-009).
    pub frame_to_vision: Latency,
    /// End of vision to the start of the sample in the session actor: the
    /// wake of the input loop and the wait in the command queue.
    pub vision_to_actor: Latency,
    /// Start of the sample in the session actor to its `aim` emission.
    pub in_actor: Latency,
}

/// The three stages of the aim latency of one sample: frame time to vision
/// end, vision end to actor arrival, actor arrival to emission. Each instant
/// is limited to the range of the instants before and after it, so the
/// stages are never negative and add up to `emitted - frame_at` (0 when
/// `emitted` is before `frame_at`).
pub fn latency_stages(
    frame_at: Instant,
    vision_end: Instant,
    arrival: Instant,
    emitted: Instant,
) -> [Duration; 3] {
    let emitted = emitted.max(frame_at);
    let vision_end = vision_end.max(frame_at).min(emitted);
    let arrival = arrival.max(vision_end).min(emitted);
    [
        vision_end - frame_at,
        arrival - vision_end,
        emitted - arrival,
    ]
}

/// The aim latency windows of the session actor: the total and, for the
/// samples with a vision end and an arrival instant, its three stages.
#[derive(Debug, Default)]
pub struct AimLatency {
    total: LatencyWindow,
    stages: [LatencyWindow; 3],
}

impl AimLatency {
    /// Records one sample that the actor sends at `emitted`.
    pub fn record(
        &mut self,
        emitted: Instant,
        frame_at: Instant,
        vision_end: Option<Instant>,
        arrival: Option<Instant>,
    ) {
        self.total
            .record(emitted, emitted.saturating_duration_since(frame_at));
        if let (Some(vision_end), Some(arrival)) = (vision_end, arrival) {
            let stages = latency_stages(frame_at, vision_end, arrival, emitted);
            for (window, stage) in self.stages.iter_mut().zip(stages) {
                window.record(emitted, stage);
            }
        }
    }

    /// The percentiles of the aim latency, as [`LatencyWindow::percentiles`].
    pub fn percentiles(&self, now: Instant) -> Option<Latency> {
        self.total.percentiles(now)
    }

    /// The percentiles of each stage; `None` without staged samples.
    pub fn stages(&self, now: Instant) -> Option<LatencyStages> {
        let [vision, forward, actor] = &self.stages;
        Some(LatencyStages {
            frame_to_vision: vision.percentiles(now)?,
            vision_to_actor: forward.percentiles(now)?,
            in_actor: actor.percentiles(now)?,
        })
    }
}

/// The median and the 95th percentile of a histogram with bins of
/// `bin_us`, ms. A percentile is the upper edge of its bin, so the value is
/// never below the true one. `None` without counts.
pub fn histogram_latency(counts: &[u64], bin_us: u64) -> Option<Latency> {
    let total: u64 = counts.iter().sum();
    if total == 0 {
        return None;
    }
    let rank = |fraction: f64| {
        let wanted = (fraction * total as f64).ceil().max(1.0) as u64;
        let mut seen = 0;
        for (index, count) in counts.iter().enumerate() {
            seen += count;
            if seen >= wanted {
                return (index as u64 + 1) as f64 * bin_us as f64 / 1000.0;
            }
        }
        counts.len() as f64 * bin_us as f64 / 1000.0
    };
    Some(Latency {
        p50: rank(0.5),
        p95: rank(0.95),
        samples: usize::try_from(total).unwrap_or(usize::MAX),
    })
}

/// The cumulative camera counters of one tick.
#[derive(Clone, Copy, Debug)]
struct Counters {
    at: Instant,
    captured: u64,
    processed: u64,
    /// Frames lost in the driver or the pipeline, and damaged frames. The
    /// tracker sees each of them as a gap of the frame numbers, so its
    /// `dropped_frames` would count them again.
    drops: u64,
    /// Valid tracker samples, and these samples plus the lost ones while the
    /// gun is on the target (FR-TRK-005).
    valid: u64,
    tracked: u64,
    /// The cumulative arrival latency histogram (FR-CAP-003).
    arrival: [u64; crate::camera::ARRIVAL_BINS],
}

impl Counters {
    /// Reads the counters of `CameraSettingsStore::performance_for`.
    fn read(at: Instant, performance: &Value) -> Option<Self> {
        let count = |value: &Value, key: &str| value.get(key).and_then(Value::as_u64).unwrap_or(0);
        let tracker = &performance["tracker"];
        Some(Self {
            at,
            captured: performance.get("captured")?.as_u64()?,
            processed: performance.get("processed")?.as_u64()?,
            drops: [
                "pipeline_drops",
                "decode_errors",
                "driver_gaps",
                "backpressure_drops",
                "preview_errors",
            ]
            .iter()
            .map(|key| count(performance, key))
            .sum(),
            valid: count(tracker, "valid"),
            tracked: count(tracker, "valid") + count(tracker, "lost_in_aim"),
            arrival: {
                let mut bins = [0; crate::camera::ARRIVAL_BINS];
                for (bin, value) in bins.iter_mut().zip(
                    performance["arrival_latency_bins"]
                        .as_array()
                        .into_iter()
                        .flatten(),
                ) {
                    *bin = value.as_u64().unwrap_or(0);
                }
                bins
            },
        })
    }

    /// A restarted pipeline sets its counters to zero.
    fn follows(&self, earlier: &Self) -> bool {
        earlier.captured <= self.captured
            && earlier.processed <= self.processed
            && earlier.drops <= self.drops
            && earlier.valid <= self.valid
            && earlier.tracked <= self.tracked
    }
}

/// The state of the `perf` task between ticks.
#[derive(Debug, Default)]
pub struct PerfWindow {
    counters: VecDeque<Counters>,
    cpu: Option<(Instant, Duration)>,
}

impl PerfWindow {
    /// The oldest counters in `window` before `newest`.
    fn baseline(&self, newest: &Counters, window: Duration) -> Option<&Counters> {
        self.counters.iter().find(|earlier| {
            earlier.at < newest.at && newest.at.saturating_duration_since(earlier.at) <= window
        })
    }

    /// The `perf` message data of one tick. `performance` is the camera
    /// performance document, `cpu_time` the CPU time of the process.
    pub fn message(
        &mut self,
        now: Instant,
        performance: Option<&Value>,
        cpu_time: Option<Duration>,
        latency: Option<Latency>,
    ) -> Value {
        let newest = performance.and_then(|performance| Counters::read(now, performance));
        match newest {
            Some(newest) => {
                if self
                    .counters
                    .back()
                    .is_some_and(|last| !newest.follows(last))
                {
                    self.counters.clear();
                }
                self.counters.push_back(newest);
                while self.counters.front().is_some_and(|oldest| {
                    now.saturating_duration_since(oldest.at) > DROP_WINDOW + PERIOD
                }) {
                    self.counters.pop_front();
                }
            }
            None => self.counters.clear(),
        }
        let cpu_pct = cpu_time.and_then(|cpu_time| {
            let previous = self.cpu.replace((now, cpu_time));
            let (at, before) = previous?;
            let wall = now.saturating_duration_since(at).as_secs_f64();
            (wall > 0.0).then(|| cpu_time.saturating_sub(before).as_secs_f64() / wall * 100.0)
        });
        let rate = |pick: fn(&Counters) -> u64| {
            let newest = newest?;
            let base = self.baseline(&newest, RATE_WINDOW)?;
            let seconds = newest.at.saturating_duration_since(base.at).as_secs_f64();
            (seconds > 0.0).then(|| (pick(&newest) - pick(base)) as f64 / seconds)
        };
        let drops = newest.map(|newest| match self.baseline(&newest, DROP_WINDOW) {
            Some(base) => newest.drops - base.drops,
            None => newest.drops,
        });
        let tracking = newest.and_then(|newest| {
            let base = self.baseline(&newest, TRACKING_WINDOW)?;
            oosst_core::live::tracking_quality(
                newest.valid - base.valid,
                newest.tracked - base.tracked,
            )
        });
        // Frame arrival minus frame time over the rate window (FR-CAP-003).
        let arrival = newest.and_then(|newest| {
            let base = self.baseline(&newest, RATE_WINDOW)?;
            let delta: Vec<u64> = newest
                .arrival
                .iter()
                .zip(base.arrival)
                .map(|(now, before)| now.saturating_sub(before))
                .collect();
            histogram_latency(&delta, crate::camera::ARRIVAL_BIN_US)
        });
        json!({
            "cap_fps": rate(|counters| counters.captured),
            "proc_fps": rate(|counters| counters.processed),
            "drops": drops,
            "drops_total": newest.map(|newest| newest.drops),
            "lat_capture_ms": latency,
            "lat_arrival_ms": arrival,
            "cpu_pct": cpu_pct,
            "tracking": tracking,
        })
    }
}

/// The `sys.perf.v1` record of one `perf` message (docs/16 §5.3,
/// FR-DATA-003): `lat_capture_ms` gives `lat_ms_p50` and `lat_ms_p95`,
/// `cpu_pct` gives `cpu`. An unknown value is NaN. The session actor sets
/// `drop` from `drops_total`.
pub fn stream_record(data: &Value) -> oosst_core::stream::SysPerfRecord {
    let value = |value: &Value| value.as_f64().map_or(f32::NAN, |value| value as f32);
    oosst_core::stream::SysPerfRecord {
        cap_fps: value(&data["cap_fps"]),
        proc_fps: value(&data["proc_fps"]),
        drop: 0,
        cpu: value(&data["cpu_pct"]),
        lat_ms_p50: value(&data["lat_capture_ms"]["p50"]),
        lat_ms_p95: value(&data["lat_capture_ms"]["p95"]),
        temp: None,
    }
}

/// The CPU time (user and system) of the station process.
#[cfg(target_os = "linux")]
pub fn process_cpu_time() -> Option<Duration> {
    let mut usage = std::mem::MaybeUninit::<libc::rusage>::zeroed();
    // SAFETY: `getrusage` writes one `rusage` struct to the pointer; the
    // struct is only read after a successful call.
    let result = unsafe { libc::getrusage(libc::RUSAGE_SELF, usage.as_mut_ptr()) };
    if result != 0 {
        return None;
    }
    // SAFETY: the call succeeded, so the struct is initialised.
    let usage = unsafe { usage.assume_init() };
    let time = |value: libc::timeval| {
        Duration::from_secs(u64::try_from(value.tv_sec).ok()?)
            .checked_add(Duration::from_micros(u64::try_from(value.tv_usec).ok()?))
    };
    time(usage.ru_utime)?.checked_add(time(usage.ru_stime)?)
}

/// The CPU time of the process is not measured on this platform.
#[cfg(not(target_os = "linux"))]
pub fn process_cpu_time() -> Option<Duration> {
    None
}

/// The state of the camera and the microphone (FR-HUB-024).
fn devices(state: &AppState) -> Value {
    let camera = if state
        .camera_settings
        .snapshot()
        .selected_device_id
        .is_some()
    {
        state.camera_settings.link.snapshot().condition()
    } else {
        DeviceCondition::Missing
    };
    json!({"camera": camera, "microphone": state.audio.condition()})
}

/// Sends one `perf` message every `period` until the station stops.
pub async fn run(state: AppState, period: Duration) {
    let mut ticker = tokio::time::interval(period);
    ticker.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
    let mut window = PerfWindow::default();
    loop {
        ticker.tick().await;
        let latency = crate::diagnostics::actor_snapshot(&state.commands)
            .await
            .ok()
            .and_then(|actor| actor.aim_latency_ms);
        let now = Instant::now();
        let performance = state
            .camera_settings
            .snapshot()
            .selected_device_id
            .and_then(|id| state.camera_settings.performance_for(&id));
        let mut data = window.message(now, performance.as_ref(), process_cpu_time(), latency);
        data["devices"] = devices(&state);
        // The session stores the record as `sys.perf.v1` (FR-DATA-003).
        let record = crate::session_actor::Command::Perf {
            at: now,
            record: stream_record(&data),
            drops_total: data["drops_total"].as_u64(),
        };
        if state.commands.send(record).await.is_err() {
            return;
        }
        let t_us = state
            .hub
            .session_offset_us()
            .map_or(0, |offset| state.hub.station_us(now) - offset);
        // No receiver only means that no hub runs yet.
        let _ = state.events.send(ServerEvent {
            kind: CHANNEL,
            ch: CHANNEL,
            seq: 0,
            t_us,
            data,
            audience: crate::access::Class::Public,
            text: None,
            frame: None,
            session_id: None,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn performance(captured: u64, drops: u64, valid: u64, tracked: u64) -> Value {
        json!({"captured": captured, "processed": captured, "pipeline_drops": drops,
            "decode_errors": 0, "driver_gaps": 0, "backpressure_drops": 0, "preview_errors": 0,
            // The tracker also processes the frames without a target.
            "tracker": {"valid": valid, "lost_in_aim": tracked - valid,
                "processed": 2 * tracked, "dropped_frames": 0}})
    }

    #[test]
    fn fr_net_005_perf_window_reports_rates_drops_tracking_and_cpu() {
        let start = Instant::now();
        let at = |s: u64| start + Duration::from_secs(s);
        let mut window = PerfWindow::default();
        let first = window.message(
            at(0),
            Some(&performance(0, 2, 0, 0)),
            Some(Duration::from_millis(100)),
            None,
        );
        assert!(first["cap_fps"].is_null(), "{first}");
        assert_eq!(first["drops"], 2);
        assert!(first["cpu_pct"].is_null());
        assert!(first["tracking"].is_null());
        let mut last = Value::Null;
        for second in 1..=6 {
            last = window.message(
                at(second),
                Some(&performance(
                    100 * second,
                    2 + second,
                    90 * second,
                    100 * second,
                )),
                Some(Duration::from_millis(100 + 250 * second)),
                Some(Latency {
                    p50: 12.0,
                    p95: 20.0,
                    samples: 10,
                }),
            );
        }
        // Rates over 5 s: 500 frames in 5 s.
        assert_eq!(last["cap_fps"], 100.0);
        assert_eq!(last["proc_fps"], 100.0);
        // Drops over 60 s: 8 - 2 since the first tick.
        assert_eq!(last["drops"], 6);
        assert_eq!(last["drops_total"], 8);
        assert_eq!(last["tracking"]["pct"], 90.0);
        // 250 ms of CPU time in 1 s is 25 % of one core.
        assert_eq!(last["cpu_pct"], 25.0);
        assert_eq!(last["lat_capture_ms"]["p95"], 20.0);
        // FR-DATA-003: the `sys.perf.v1` record takes the docs/16 names.
        let record = stream_record(&last);
        assert_eq!(
            (
                record.cap_fps,
                record.cpu,
                record.lat_ms_p50,
                record.lat_ms_p95
            ),
            (100.0, 25.0, 12.0, 20.0)
        );
        assert!(stream_record(&first).cap_fps.is_nan());
        // A restarted pipeline starts the windows again.
        let restarted = window.message(at(7), Some(&performance(10, 0, 9, 10)), None, None);
        assert!(restarted["cap_fps"].is_null(), "{restarted}");
        assert_eq!(restarted["drops"], 0);
        let none = window.message(at(8), None, None, None);
        assert!(
            none["cap_fps"].is_null() && none["drops"].is_null(),
            "{none}"
        );
    }

    /// The values of a session on a Raspberry Pi 4 on 2027-01-01. The first
    /// 16 damaged frames came before the first frame of the tracker.
    #[test]
    fn fr_net_005_a_lost_frame_counts_one_time() {
        let mut performance = performance(29_499, 26, 25_644, 27_724);
        performance["decode_errors"] = json!(29);
        performance["tracker"]["dropped_frames"] = json!(39);
        let message = PerfWindow::default().message(Instant::now(), Some(&performance), None, None);
        assert_eq!(
            (&message["drops"], &message["drops_total"]),
            (&json!(55), &json!(55))
        );
    }

    #[test]
    fn fr_cap_003_arrival_latency_from_the_histogram_window() {
        // Upper bin edges: 60 frames in bin 4 (2.0–2.5 ms), 40 in bin 9.
        let mut counts = vec![0_u64; 64];
        counts[4] = 60;
        counts[9] = 40;
        let latency = histogram_latency(&counts, 500).expect("latency");
        assert_eq!((latency.p50, latency.p95, latency.samples), (2.5, 5.0, 100));
        assert!(histogram_latency(&[0; 64], 500).is_none());

        // The perf message takes the difference over the 5 s rate window.
        let start = Instant::now();
        let at = |s: u64| start + Duration::from_secs(s);
        let with_bins = |captured: u64, bin: usize, count: u64| {
            let mut doc = performance(captured, 0, 0, 0);
            let mut bins = vec![0_u64; 64];
            bins[bin] = count;
            // Old frames in bin 30 stay in the cumulative counts.
            bins[30] = 500;
            doc["arrival_latency_bins"] = json!(bins);
            doc
        };
        let mut window = PerfWindow::default();
        let first = window.message(at(0), Some(&with_bins(0, 6, 0)), None, None);
        assert!(first["lat_arrival_ms"].is_null(), "{first}");
        let next = window.message(at(1), Some(&with_bins(100, 6, 100)), None, None);
        assert_eq!(next["lat_arrival_ms"]["p50"], 3.5, "{next}");
        assert_eq!(next["lat_arrival_ms"]["samples"], 100);
    }

    #[test]
    fn nfr_lat_001_aim_latency_stages_add_up_to_the_aim_latency() {
        let frame = Instant::now();
        let at = |us: u64| frame + Duration::from_micros(us);
        // (vision end, arrival, emission) in µs after the frame time.
        let cases = [
            (4_000, 6_500, 6_700),
            (8_000, 8_000, 8_000),
            (0, 0, 25_000),
            // Out of order instants (a late vision end, an early arrival).
            (9_000, 7_000, 8_000),
            (3_000, 1_000, 5_000),
        ];
        let mut latency = AimLatency::default();
        for (vision, arrival, emitted) in cases {
            let stages = latency_stages(frame, at(vision), at(arrival), at(emitted));
            assert_eq!(
                stages.iter().sum::<Duration>(),
                Duration::from_micros(emitted),
                "{vision} {arrival} {emitted}: {stages:?}"
            );
            latency.record(at(emitted), frame, Some(at(vision)), Some(at(arrival)));
        }
        assert_eq!(
            latency_stages(frame, at(4_000), at(6_500), at(6_700)),
            [
                Duration::from_micros(4_000),
                Duration::from_micros(2_500),
                Duration::from_micros(200)
            ]
        );
        // An emission before the frame time has no latency.
        let early = latency_stages(at(5_000), at(1_000), at(2_000), at(3_000));
        assert_eq!(early, [Duration::ZERO; 3]);
        let now = at(25_000);
        let stages = latency.stages(now).expect("stages");
        assert_eq!(latency.percentiles(now).expect("total").samples, 5);
        assert_eq!(
            (
                stages.frame_to_vision.samples,
                stages.vision_to_actor.samples
            ),
            (5, 5)
        );
        // A sample without stage instants counts in the total only.
        latency.record(now, frame, None, Some(now));
        assert_eq!(latency.percentiles(now).expect("total").samples, 6);
        assert_eq!(latency.stages(now).expect("stages").in_actor.samples, 5);
        assert_eq!(AimLatency::default().stages(now), None);
    }

    #[test]
    fn fr_net_005_latency_window_gives_nearest_rank_percentiles() {
        let start = Instant::now();
        let mut window = LatencyWindow::default();
        assert_eq!(window.percentiles(start), None);
        for ms in 1..=100 {
            window.record(start, Duration::from_millis(ms));
        }
        let latency = window.percentiles(start).expect("latency");
        assert_eq!(
            (latency.p50, latency.p95, latency.samples),
            (50.0, 95.0, 100)
        );
        // Samples older than 5 s leave the window.
        let later = start + Duration::from_secs(6);
        assert_eq!(window.percentiles(later), None);
        window.record(later, Duration::from_millis(7));
        assert_eq!(window.percentiles(later).expect("latency").samples, 1);
    }

    #[test]
    fn fr_net_005_process_cpu_time_is_measured_on_linux() {
        if cfg!(target_os = "linux") {
            assert!(process_cpu_time().is_some());
        }
    }
}
