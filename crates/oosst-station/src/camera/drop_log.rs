//! One log line for the moment of a lost frame (FR-CAP-016, A10).
//!
//! The counters tell how many frames the station lost in a capture, but not
//! why. The line has the work of the vision thread in the second of the
//! loss, so a log is sufficient to find a slow scene or a busy computer.

use super::PipelineCounters;
use std::sync::atomic::Ordering;

/// Length of one window, µs.
const WINDOW_US: i64 = 1_000_000;
/// The shortest time between two lines, µs: a slow computer must not fill
/// the log.
const LINE_US: i64 = 60_000_000;

/// The counters at the start of a window.
#[derive(Clone, Copy, Debug, Default)]
struct Totals {
    processed: u64,
    processing_us: u64,
    with_target: u64,
    preview: u64,
}

impl Totals {
    fn read(counters: &PipelineCounters) -> Self {
        let count = |counter: &std::sync::atomic::AtomicU64| counter.load(Ordering::Relaxed);
        Self {
            processed: count(&counters.processed),
            processing_us: count(&counters.processing_us),
            with_target: counters
                .tracker
                .load()
                .as_ref()
                .map_or(0, |tracker| tracker.valid),
            preview: count(&counters.preview_sent),
        }
    }
}

/// The window of a lost frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct DropReport {
    /// The lost frames in this window, and since the last line.
    pub lost: u64,
    pub lost_since_last_line: u64,
    pub processed: u64,
    /// The processed frames with a disc that the tracker accepted.
    pub with_target: u64,
    /// The processing time of a frame.
    pub mean_us: u64,
    pub max_us: u64,
    pub preview_images: u64,
}

/// Collects the windows of one capture. Only the capture thread uses it.
#[derive(Debug, Default)]
pub(super) struct DropLog {
    start_us: Option<i64>,
    start: Totals,
    lost: u64,
    unreported: u64,
    line_us: Option<i64>,
}

impl DropLog {
    /// Counts one frame. The first frame after the end of a window with a
    /// lost frame gives its report, at most one time in each [`LINE_US`].
    pub fn push(
        &mut self,
        counters: &PipelineCounters,
        t_us: i64,
        lost: bool,
    ) -> Option<DropReport> {
        let mut report = None;
        if self
            .start_us
            .is_none_or(|start_us| t_us - start_us >= WINDOW_US)
        {
            let now = Totals::read(counters);
            let max_us = counters.processing_max_us.swap(0, Ordering::Relaxed);
            self.unreported += self.lost;
            if self.lost > 0 && self.line_us.is_none_or(|line_us| t_us - line_us >= LINE_US) {
                let processed = now.processed.saturating_sub(self.start.processed);
                let used_us = now.processing_us.saturating_sub(self.start.processing_us);
                report = Some(DropReport {
                    lost: self.lost,
                    lost_since_last_line: self.unreported,
                    processed,
                    with_target: now.with_target.saturating_sub(self.start.with_target),
                    mean_us: used_us / processed.max(1),
                    max_us,
                    preview_images: now.preview.saturating_sub(self.start.preview),
                });
                self.line_us = Some(t_us);
                self.unreported = 0;
            }
            (self.start_us, self.start, self.lost) = (Some(t_us), now, 0);
        }
        self.lost += u64::from(lost);
        report
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;

    /// Pushes the frames `from..to` of a 100 fps camera. The vision thread
    /// uses `used_us` for each frame, and `lost` tells the lost frames.
    fn run(
        log: &mut DropLog,
        counters: &PipelineCounters,
        frames: std::ops::Range<i64>,
        used_us: u64,
        lost: impl Fn(i64) -> bool,
    ) -> Vec<DropReport> {
        frames
            .filter_map(|i| {
                let report = log.push(counters, i * 10_000, lost(i));
                if !lost(i) {
                    counters.processed.fetch_add(1, Ordering::Relaxed);
                    counters.processing_us.fetch_add(used_us, Ordering::Relaxed);
                    counters
                        .processing_max_us
                        .fetch_max(used_us, Ordering::Relaxed);
                    let mut tracker = counters
                        .tracker
                        .load()
                        .as_deref()
                        .copied()
                        .unwrap_or_default();
                    tracker.valid += u64::from(i % 2 == 0);
                    counters.tracker.store(Some(Arc::new(tracker)));
                }
                report
            })
            .collect()
    }

    #[test]
    fn fr_cap_016_a_lost_frame_gives_the_work_of_its_second() {
        let counters = PipelineCounters::default();
        let mut log = DropLog::default();
        assert!(run(&mut log, &counters, 0..300, 4_000, |_| false).is_empty());
        // 4 of 100 frames: below the limit of the banner.
        let reports = run(&mut log, &counters, 300..401, 12_000, |i| i % 25 == 1);
        let report = DropReport {
            lost: 4,
            lost_since_last_line: 4,
            processed: 96,
            with_target: 48,
            mean_us: 12_000,
            max_us: 12_000,
            preview_images: 0,
        };
        assert_eq!(reports, [report]);
    }

    #[test]
    fn fr_cap_016_lost_frames_give_at_most_one_line_per_minute() {
        let counters = PipelineCounters::default();
        let mut log = DropLog::default();
        // One lost frame in each second of 2 min and 1 s.
        let reports = run(&mut log, &counters, 0..12_102, 12_000, |i| i % 100 == 50);
        let lost: Vec<_> = reports
            .iter()
            .map(|report| (report.lost, report.lost_since_last_line))
            .collect();
        assert_eq!(lost, [(1, 1), (1, 60), (1, 60)]);
    }
}
