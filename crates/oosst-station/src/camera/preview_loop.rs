//! The loop of the preview thread: it sends the preview images and the
//! debug data to the clients (docs/08 §8, FR-DET-012).

use super::debug::DebugOutput;
use super::jpeg::{preview_jpeg, preview_quality};
use super::pipeline::Pipeline;
use super::preview::PreviewLimits;
use std::{sync::atomic::Ordering, time::Duration};

/// The next preview time: `interval` (`preview.max_fps`) after the last
/// one, or after `captured_at` when the capture stalled.
pub(super) fn advance_preview_deadline(
    deadline: Duration,
    captured_at: Duration,
    interval: Duration,
) -> Duration {
    let next = deadline + interval;
    if next <= captured_at {
        captured_at + interval
    } else {
        next
    }
}

/// Sends the newest frame at the rate of the client until the capture ends.
/// The loop also sends the debug data. It works while a preview client or a
/// debug client is present.
pub(super) fn run(
    pipeline: &Pipeline<'_>,
    frames: &tokio::sync::mpsc::Sender<Result<Vec<u8>, String>>,
    limits: PreviewLimits,
) {
    let Pipeline {
        settings,
        counters,
        preview,
        debug,
        ..
    } = pipeline;
    let demand = &settings.tracking.debug;
    let mut next_preview_at = Duration::ZERO;
    let mut debug_output = DebugOutput::default();
    while pipeline.running.load(Ordering::Acquire) {
        let open = !frames.is_closed();
        if !open && demand.request().is_none() && debug.is_empty() {
            std::thread::park_timeout(Duration::from_millis(40));
            continue;
        }
        debug_output.collect(debug, &counters.debug);
        let now = pipeline.started_at.elapsed();
        let ready = (open && !preview.is_empty()) || debug_output.has_pending();
        if now < next_preview_at || !ready {
            // Fewer polls before the next preview time. At 250 fps,
            // the debug queue holds 16 ms: 5 ms cannot fill it.
            let wait = next_preview_at.saturating_sub(now);
            std::thread::park_timeout(
                wait.clamp(Duration::from_millis(1), Duration::from_millis(5)),
            );
            continue;
        }
        debug_output.publish(now, demand, &counters.debug, |item| {
            settings.calibrated_centres(pipeline.id, item.width, item.height)
        });
        next_preview_at = advance_preview_deadline(next_preview_at, now, limits.interval());
        let Some(frame) = preview.pop().filter(|_| open) else {
            continue;
        };
        match preview_jpeg(&frame, preview_quality(settings), limits) {
            Ok(jpeg) => {
                if frames.try_send(Ok(jpeg)).is_ok() {
                    counters.preview_sent.fetch_add(1, Ordering::Relaxed);
                } else {
                    counters.backpressure_drops.fetch_add(1, Ordering::Relaxed);
                }
            }
            Err(_) => {
                counters.preview_errors.fetch_add(1, Ordering::Relaxed);
            }
        }
    }
}
