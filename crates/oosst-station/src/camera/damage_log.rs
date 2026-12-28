//! The damaged camera frames in the diagnostics and in the log (FR-CAP-013).

use super::{PipelineCounters, RawFrame};
use oosst_core::devices::damage::{DamageCheck, DamageMeter};
use serde::Serialize;
use std::sync::Arc;

/// The damaged frames of one measurement (FR-CAP-013).
#[derive(Clone, Debug, Serialize)]
pub(super) struct DamageReport {
    #[serde(flatten)]
    pub check: DamageCheck,
    /// Why the station refused the last damaged frame of this capture.
    pub reason: Option<String>,
    /// The damaged frames of this capture that the driver marked.
    pub driver_marked: u64,
}

/// Measures the damaged frames and tells why the station refused them
/// (FR-CAP-013, A10).
pub(super) struct DamageLog<'a> {
    camera: &'a str,
    meter: DamageMeter,
    /// The problem and the size in bytes of the last damaged frame.
    last: Option<(String, usize)>,
    /// The warning state of the last log line; `None` before a damaged frame.
    logged: Option<bool>,
    driver_marked: u64,
}

impl<'a> DamageLog<'a> {
    pub fn new(camera: &'a str) -> Self {
        Self {
            camera,
            meter: Default::default(),
            last: None,
            logged: None,
            driver_marked: 0,
        }
    }

    pub fn push(
        &mut self,
        counters: &PipelineCounters,
        t_us: i64,
        frame: &RawFrame,
        problem: Option<&str>,
    ) {
        // The result is for the frames before this one.
        if let Some(check) = self.meter.push(t_us, problem.is_some()) {
            // One log line for the first damaged frames and one for each
            // change of the warning: a bad cable must not fill the log.
            let changed = self.logged != Some(check.warn);
            if let Some((reason, bytes)) = self.last.as_ref().filter(|_| changed) {
                self.logged = Some(check.warn);
                tracing::warn!(
                    camera = self.camera,
                    frames = check.frames,
                    damaged = check.damaged,
                    reason,
                    bytes,
                    driver_marked = self.driver_marked,
                    "Damaged camera frames"
                );
            }
            let reason = self.last.as_ref().map(|(reason, _)| reason.clone());
            counters.damage.store(Some(Arc::new(DamageReport {
                check,
                reason,
                driver_marked: self.driver_marked,
            })));
        }
        if let Some(problem) = problem {
            self.last = Some((problem.to_owned(), frame.bytes.len()));
        }
        self.driver_marked += u64::from(frame.damaged);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Instant;

    fn frame(bytes: usize, damaged: bool) -> RawFrame {
        RawFrame {
            bytes: vec![0; bytes],
            sequence: 0,
            stamp: None,
            exposure_us: None,
            arrived_at: Instant::now(),
            damaged,
        }
    }

    #[test]
    fn fr_cap_013_the_report_has_the_part_and_the_reason() {
        let counters = PipelineCounters::default();
        let mut log = DamageLog::new("camera");
        let report = || counters.damage.load_full().map(|report| (*report).clone());
        // 100 fps: each tenth frame lost data, and the driver marked one.
        for i in 0..500 {
            let problem = (i % 10 == 0).then_some("the image data is not complete");
            log.push(&counters, i * 10_000, &frame(900, i == 100), problem);
        }
        assert!(report().is_none(), "the measurement needs 5 s");
        log.push(&counters, 5_000_000, &frame(900, false), None);
        let damage = report().expect("report");
        assert_eq!((damage.check.frames, damage.check.damaged), (500, 50));
        assert!(damage.check.warn);
        assert_eq!(damage.driver_marked, 1);
        let reason = damage.reason.as_deref();
        assert_eq!(reason, Some("the image data is not complete"));
        assert_eq!(log.logged, Some(true));
        // Good frames only: the warning ends, and the log tells it one time.
        for i in 501..1_501 {
            log.push(&counters, i * 10_000, &frame(900, false), None);
        }
        assert!(!report().expect("report").check.warn);
        assert_eq!(log.logged, Some(false));
    }

    #[test]
    fn fr_cap_013_a_capture_without_a_damaged_frame_logs_nothing() {
        let counters = PipelineCounters::default();
        let mut log = DamageLog::new("camera");
        for i in 0..600 {
            log.push(&counters, i * 10_000, &frame(900, false), None);
        }
        assert_eq!(log.logged, None);
        let json = serde_json::json!(*counters.damage.load_full().expect("report"));
        assert_eq!(json["pct"], 0.0);
        assert_eq!(json["warn"], false);
        assert!(json["reason"].is_null());
    }
}
