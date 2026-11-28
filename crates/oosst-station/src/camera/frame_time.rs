//! The frame time: the driver timestamp, corrected to mid-exposure, on the
//! session clock (FR-CAP-003, docs/08 §1, A7).
//!
//! The functions here are pure, so tests do not need a camera. The V4L2
//! adapter and the simulator camera supply the inputs.

/// The point of the exposure that a driver timestamp marks.
// Only the V4L2 adapter makes `Start` and `End` stamps.
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExposurePoint {
    Start,
    Middle,
    End,
}

/// The driver timestamp of one buffer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DriverStamp {
    /// Driver clock, µs.
    pub t_us: i64,
    pub point: ExposurePoint,
}

/// How the station found the frame time.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FrameTimeSource {
    /// The driver timestamp, corrected to mid-exposure.
    MidExposure,
    /// The driver timestamp without a correction: the exposure time is not
    /// known.
    Uncorrected,
    /// The arrival time: the driver gave no usable timestamp.
    Arrival,
}

/// The time of one frame on the session clock.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FrameTime {
    /// Session clock, µs.
    pub t_us: i64,
    pub source: FrameTimeSource,
}

impl FrameTime {
    /// The timestamp-fallback flag: the frame time is not the mid-exposure
    /// driver time.
    pub fn fallback(&self) -> bool {
        self.source != FrameTimeSource::MidExposure
    }
}

/// The longest time from the driver timestamp to the arrival, µs. A driver
/// timestamp that is older is not usable.
const MAX_LATENCY_US: i64 = 1_000_000;

/// The largest time by which a driver timestamp can be after the arrival,
/// µs. It covers the rounding of the two clock readings.
const ARRIVAL_SLACK_US: i64 = 1_000;

/// The frame time of one buffer (FR-CAP-003, docs/08 §1).
///
/// - `stamp`: the driver timestamp, `None` when the driver gave none.
/// - `exposure_us`: the exposure read-back, `None` when it is not known.
/// - `driver_origin_us`: the driver clock at session time 0, `None` when
///   the station cannot map the driver clock.
/// - `arrival_us`: the arrival time on the session clock.
///
/// A start-of-exposure stamp gets half the exposure added. An
/// end-of-exposure stamp gets half the exposure subtracted. The result is
/// never after the arrival. A stamp that is not near the arrival is not
/// usable, so the function uses the arrival time.
pub fn frame_time(
    stamp: Option<DriverStamp>,
    exposure_us: Option<u32>,
    driver_origin_us: Option<i64>,
    arrival_us: i64,
) -> FrameTime {
    let arrival = FrameTime {
        t_us: arrival_us,
        source: FrameTimeSource::Arrival,
    };
    let (Some(stamp), Some(origin)) = (stamp, driver_origin_us) else {
        return arrival;
    };
    let Some(t_us) = stamp.t_us.checked_sub(origin) else {
        return arrival;
    };
    let latency_us = arrival_us.saturating_sub(t_us);
    if !(-ARRIVAL_SLACK_US..=MAX_LATENCY_US).contains(&latency_us) {
        return arrival;
    }
    let half_exposure_us = exposure_us
        .filter(|exposure| *exposure > 0)
        .map(|e| i64::from(e) / 2);
    let (t_us, source) = match (stamp.point, half_exposure_us) {
        (ExposurePoint::Middle, _) => (t_us, FrameTimeSource::MidExposure),
        (ExposurePoint::Start, Some(half)) => (t_us + half, FrameTimeSource::MidExposure),
        (ExposurePoint::End, Some(half)) => (t_us - half, FrameTimeSource::MidExposure),
        (_, None) => (t_us, FrameTimeSource::Uncorrected),
    };
    FrameTime {
        t_us: t_us.min(arrival_us),
        source,
    }
}

/// `V4L2_BUF_FLAG_TIMESTAMP_MASK`: the clock of the buffer timestamp.
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
const V4L2_TIMESTAMP_MASK: u32 = 0x0000_e000;
/// `V4L2_BUF_FLAG_TIMESTAMP_MONOTONIC`: the timestamp is CLOCK_MONOTONIC.
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
const V4L2_TIMESTAMP_MONOTONIC: u32 = 0x0000_2000;
/// `V4L2_BUF_FLAG_TSTAMP_SRC_MASK`: the point of the exposure.
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
const V4L2_TSTAMP_SRC_MASK: u32 = 0x0007_0000;
/// `V4L2_BUF_FLAG_TSTAMP_SRC_SOE`: start of exposure. The value 0 is
/// `V4L2_BUF_FLAG_TSTAMP_SRC_EOF`, end of frame.
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
const V4L2_TSTAMP_SRC_SOE: u32 = 0x0001_0000;

/// The driver stamp of a V4L2 buffer from its flags and timestamp. Only a
/// CLOCK_MONOTONIC timestamp is usable: the station maps that clock to the
/// session clock. A zero timestamp means that the driver set none.
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
pub fn v4l2_stamp(flags: u32, sec: i64, usec: i64) -> Option<DriverStamp> {
    if flags & V4L2_TIMESTAMP_MASK != V4L2_TIMESTAMP_MONOTONIC || (sec == 0 && usec == 0) {
        return None;
    }
    let t_us = sec.checked_mul(1_000_000)?.checked_add(usec)?;
    let point = match flags & V4L2_TSTAMP_SRC_MASK {
        V4L2_TSTAMP_SRC_SOE => ExposurePoint::Start,
        0 => ExposurePoint::End,
        _ => return None,
    };
    Some(DriverStamp { t_us, point })
}

#[cfg(test)]
mod tests {
    use super::*;

    const ORIGIN_US: i64 = 5_000_000;

    fn stamp(session_us: i64, point: ExposurePoint) -> Option<DriverStamp> {
        Some(DriverStamp {
            t_us: ORIGIN_US + session_us,
            point,
        })
    }

    #[test]
    fn fr_cap_003_frame_time_is_the_mid_exposure_driver_time() {
        // End-of-exposure stamp at session time 100 ms, exposure 2 ms.
        let time = frame_time(
            stamp(100_000, ExposurePoint::End),
            Some(2_000),
            Some(ORIGIN_US),
            104_000,
        );
        assert_eq!(time.t_us, 99_000);
        assert_eq!(time.source, FrameTimeSource::MidExposure);
        assert!(!time.fallback());
        // A start-of-exposure stamp moves forward by half the exposure.
        let time = frame_time(
            stamp(100_000, ExposurePoint::Start),
            Some(2_000),
            Some(ORIGIN_US),
            104_000,
        );
        assert_eq!((time.t_us, time.fallback()), (101_000, false));
        // A mid-exposure stamp needs no exposure time.
        let time = frame_time(
            stamp(100_000, ExposurePoint::Middle),
            None,
            Some(ORIGIN_US),
            104_000,
        );
        assert_eq!((time.t_us, time.fallback()), (100_000, false));
        // The result is never after the arrival.
        let time = frame_time(
            stamp(100_000, ExposurePoint::Start),
            Some(20_000),
            Some(ORIGIN_US),
            104_000,
        );
        assert_eq!(time.t_us, 104_000);
    }

    #[test]
    fn fr_cap_003_unknown_exposure_uses_the_stamp_and_sets_the_flag() {
        for exposure in [None, Some(0)] {
            let time = frame_time(
                stamp(100_000, ExposurePoint::End),
                exposure,
                Some(ORIGIN_US),
                104_000,
            );
            assert_eq!(time.t_us, 100_000);
            assert_eq!(time.source, FrameTimeSource::Uncorrected);
            assert!(time.fallback());
        }
    }

    #[test]
    fn fr_cap_003_missing_driver_timestamp_is_visible() {
        let arrival = |time: FrameTime| {
            assert_eq!(time.t_us, 104_000);
            assert_eq!(time.source, FrameTimeSource::Arrival);
            assert!(time.fallback());
        };
        // No stamp, no clock mapping, a stamp too old, a stamp in the
        // future, and a zero stamp.
        arrival(frame_time(None, Some(2_000), Some(ORIGIN_US), 104_000));
        let end = ExposurePoint::End;
        arrival(frame_time(stamp(100_000, end), Some(2_000), None, 104_000));
        arrival(frame_time(
            stamp(-1_000_000, end),
            None,
            Some(ORIGIN_US),
            104_000,
        ));
        arrival(frame_time(
            stamp(110_000, end),
            None,
            Some(ORIGIN_US),
            104_000,
        ));
        arrival(frame_time(
            stamp(-ORIGIN_US, end),
            None,
            Some(ORIGIN_US),
            104_000,
        ));
        // The pipeline counts each fallback in the diagnostics (A10).
        let counters = super::super::PipelineCounters::default();
        counters.count_frame_time(&frame_time(None, None, Some(ORIGIN_US), 104_000), 104_000);
        counters.count_frame_time(
            &frame_time(stamp(100_000, end), None, Some(ORIGIN_US), 104_000),
            104_000,
        );
        counters.count_frame_time(
            &frame_time(stamp(100_000, end), Some(2_000), Some(ORIGIN_US), 104_000),
            104_000,
        );
        let snapshot = counters.snapshot(80.0);
        assert_eq!(snapshot["timestamp_fallbacks"], 1);
        assert_eq!(snapshot["exposure_unknown"], 1);
        // The arrival latency of the two frames with a driver time: 4 ms
        // (uncorrected) and 5 ms (mid-exposure 99 ms), in bins of 0.5 ms.
        // The frame timed by its arrival is not counted.
        assert_eq!(snapshot["arrival_latency_bin_us"], 500);
        let bins = snapshot["arrival_latency_bins"].as_array().expect("bins");
        assert_eq!(bins.len(), 64);
        assert_eq!((bins[8].clone(), bins[10].clone()), (1.into(), 1.into()));
        assert_eq!(
            bins.iter()
                .filter_map(serde_json::Value::as_u64)
                .sum::<u64>(),
            2
        );
    }

    #[test]
    fn fr_cap_003_reads_the_v4l2_timestamp_flags() {
        let monotonic = 0x2000;
        assert_eq!(
            v4l2_stamp(monotonic | 0x1_0000, 12, 345),
            Some(DriverStamp {
                t_us: 12_000_345,
                point: ExposurePoint::Start
            })
        );
        assert_eq!(
            v4l2_stamp(monotonic, 12, 345).map(|stamp| stamp.point),
            Some(ExposurePoint::End)
        );
        // Unknown clock, copied timestamp, zero timestamp, unknown source.
        assert_eq!(v4l2_stamp(0, 12, 345), None);
        assert_eq!(v4l2_stamp(0x4000, 12, 345), None);
        assert_eq!(v4l2_stamp(monotonic, 0, 0), None);
        assert_eq!(v4l2_stamp(monotonic | 0x2_0000, 12, 345), None);
    }
}
