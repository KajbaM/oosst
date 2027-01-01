//! The samples and frames of the running capture, for the session, the shot
//! decision and the hole detection (docs/08 §7, docs/09 §7).

use super::counters::LATE_SAMPLES;
use super::{CameraSettingsStore, TimedDetection};
use std::{
    sync::{atomic::Ordering, Arc},
    time::Instant,
};

pub(super) struct LatestLumaFrame {
    pub(super) luma: Vec<u8>,
    /// The frame as the camera sent it, in an MJPEG mode. A preview client
    /// gets it without a new encoding.
    pub(super) mjpeg: Option<Vec<u8>>,
    pub(super) width: u32,
    pub(super) height: u32,
    pub(super) arrived_at: Instant,
    /// Mid-exposure time (A7).
    pub(super) at: Instant,
    /// The disc centre in this frame, raw pixels, when the tracker accepted
    /// one. The hole detection uses it (FR-CAL-013).
    pub(super) disc: Option<(f64, f64)>,
}

/// The newest camera frame with its disc, for the hole detection
/// (FR-CAL-013). It shares the frame with the camera pipeline.
pub(crate) struct NewestFrame(Arc<LatestLumaFrame>);

impl NewestFrame {
    pub(crate) fn captured_at(&self) -> Instant {
        self.0.at
    }

    /// The frame, when the tracker found the disc in it.
    pub(crate) fn disc_frame(&self) -> Option<crate::hole_watch::DiscFrame<'_>> {
        let (u_px, v_px) = self.0.disc?;
        let frame = &self.0;
        Some(crate::hole_watch::DiscFrame {
            luma: oosst_core::vision::LumaFrame::packed(frame.width, frame.height, &frame.luma)?,
            at: frame.at,
            u_px,
            v_px,
        })
    }
}

/// Aim position at an audio trigger (docs/09 §7).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TriggerAim {
    pub aim: oosst_core::AimPosition,
    /// The zero in `aim`.
    pub zero: oosst_core::AimPosition,
    /// Nearest-sample position instead of bracketing interpolation
    /// (`pos_approx`).
    pub pos_approx: bool,
    /// Bracketing frame seqs and weight (docs/09 §7 step 5).
    pub interp: Option<crate::session_actor::view::ShotInterp>,
}

/// Camera context of one shot decision (docs/09 §5, §7).
#[derive(Clone, Debug, PartialEq)]
pub struct ShotContext {
    /// Shot position, or why there is none (`unscored`).
    pub aim: Result<TriggerAim, String>,
    /// G4 aiming context.
    pub aiming: Result<(), String>,
    /// G7 evidence, when requested.
    pub motion: Option<oosst_core::audio::MotionEvidence>,
}

/// One tracker sample of one camera frame for the session actor
/// (FR-TRK-001, FR-DET-010). Valid and rejected samples both go to the
/// actor, so its aiming state machine sees every frame (docs/08 §7).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CameraSample {
    /// The frame time as an instant.
    pub at: Instant,
    /// The end of the tracker call that released the sample, for the aim
    /// latency stages (`shot-work-flat` design D1). `None` in tests.
    pub vision_end: Option<Instant>,
    /// The released tracker sample: frame seq, raw pixels, confidence,
    /// methods and flags. The `REJ_*` flag bits give the reject reason.
    pub sample: oosst_core::vision::AimSample,
    /// Calibrated aim point. `None` for a sample that is not valid, or
    /// that does not match the calibration.
    pub aim: Option<oosst_core::AimPosition>,
    /// The tracker joined this sample to the previous valid sample across
    /// a short gap (FR-DET-010, docs/08 §6.3).
    pub interpolated_join: bool,
    /// The tracker holds this valid sample for its look-ahead frame
    /// (FR-DET-009, docs/08 §6.2). The classified sample follows.
    pub provisional: bool,
    /// The raw frame of the transform that gave `aim` (FR-DATA-007).
    pub raw_frame: Option<crate::history::RawFrame>,
    /// The raw frame size of a valid sample when the camera has no
    /// calibration for the target. Only the calibration wizard uses such a
    /// sample: it has no aim point (FR-CAL-007).
    pub unscaled: Option<(u32, u32)>,
}

/// The newest sample that a reader got: the capture run and the frame
/// number in this run. Each start of a capture is a new run, and each run
/// has its own frame numbers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LivePosition {
    pub run: u64,
    pub seq: u64,
}

/// Result of [`CameraSettingsStore::live_aims_since`].
#[derive(Default)]
pub struct LiveAims {
    /// Every sample newer than the requested position, in sequence order.
    pub samples: Vec<CameraSample>,
    /// The sample that the tracker holds for look-ahead, when it is newer
    /// than every classified sample (FR-DET-009).
    pub provisional: Option<CameraSample>,
    /// Newest processed sample (valid or not).
    pub latest: Option<LivePosition>,
    /// Frame time of the newest sample, valid or not.
    pub last_sample_at: Option<Instant>,
    /// When the tracker released the newest sample.
    pub last_release_at: Option<Instant>,
    /// When the capture thread read the newest frame from the camera.
    pub last_read_at: Option<Instant>,
    /// Time without samples after which the input loop reports a stall.
    pub gap_break: std::time::Duration,
    /// The calibration version of the aim points; `None` without a
    /// version (FR-CAL-015).
    pub calib_version_id: Option<String>,
}

impl CameraSettingsStore {
    /// Every tracker sample newer than `after`, valid or rejected, in
    /// sequence order (A6, FR-TRK-001). The history ring is the bounded
    /// queue between the vision thread and the input loop: the vision
    /// thread overwrites the oldest entry and never waits (A4). Samples
    /// overwritten before this call are counted in `forward_overruns`
    /// (A10). `forwarded_held` is the held sample that the caller already
    /// has: the call does not return it again.
    pub fn live_aims_since(
        &self,
        id: &str,
        target_id: &str,
        after: Option<LivePosition>,
        forwarded_held: Option<u64>,
    ) -> LiveAims {
        let mut result = LiveAims {
            gap_break: self.gap_break(id),
            ..LiveAims::default()
        };
        let Some(counters) = self
            .performance
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .get(id)
            .cloned()
        else {
            return result;
        };
        // A new capture run has its own frame numbers; start over then.
        let same_run = after.filter(|after| after.run == counters.run);
        let after_seq = same_run.map(|after| after.seq);
        // Load the held sample before the history: the vision thread
        // stores it after the samples released with it.
        let held = counters.held.load_full();
        let released = counters.released_since(after_seq);
        counters
            .forward_overruns
            .fetch_add(released.overwritten, Ordering::Relaxed);
        if let Some(newest) = released.newest {
            counters.forwarded_end.store(newest + 1, Ordering::Release);
        }
        let newest = counters.newest_released();
        result.last_sample_at = newest.as_ref().map(|sample| sample.at);
        result.last_release_at = newest.map(|sample| sample.vision_end);
        result.last_read_at = counters.last_read_at();
        result.latest = released
            .newest
            .map(|seq| LivePosition {
                run: counters.run,
                seq,
            })
            .or(after);
        let lossless = counters.lossless.load(Ordering::Acquire);
        let fresh = |sample: &TimedDetection| match after_seq {
            Some(after) => sample.sample.seq > after,
            // First poll: only samples from the last gap-break interval. A
            // replay on a loaded computer runs late, and its result must not
            // depend on the clock (A15), so it uses each sample.
            // The age counts from the release: a large frame needs time for
            // its decode, and this delay does not make the sample old.
            None => lossless || sample.vision_end.elapsed() <= result.gap_break,
        };
        let held = held.filter(|held| {
            same_run.is_none_or(|_| forwarded_held != Some(held.sample.seq))
                && released
                    .newest
                    .is_none_or(|newest| held.sample.seq > newest)
                && fresh(held)
        });
        // Most calls find nothing new, and the transform costs more than
        // the rest of the call.
        if released.samples.is_empty() && held.is_none() {
            return result;
        }
        // Without a calibration, the samples have no aim point. The
        // calibration wizard measures the scale from them (FR-CAL-007).
        let calibration = self.aim_calibration(id, target_id).ok();
        result.calib_version_id = calibration
            .as_ref()
            .and_then(|calibration| calibration.version_id.clone());
        let forward = |sample: &TimedDetection, provisional: bool| {
            let calibration = calibration.as_ref();
            let camera = calibration
                .map(|calibration| &calibration.camera)
                .filter(|camera| {
                    (camera.image_width, camera.image_height) == (sample.width, sample.height)
                });
            let aim = sample
                .centre()
                .filter(|_| camera.is_some())
                .zip(calibration)
                .and_then(|((u, v), calibration)| calibration.transform.raw_to_aim(u, v).ok());
            CameraSample {
                at: sample.at,
                vision_end: Some(sample.vision_end),
                sample: sample.sample,
                raw_frame: aim.and(camera).map(|camera| crate::history::RawFrame {
                    width_px: camera.image_width,
                    height_px: camera.image_height,
                    auto_px_per_mm: camera.px_per_nominal_mm,
                }),
                // A scale of another image size is no scale for this frame.
                unscaled: sample
                    .centre()
                    .filter(|_| camera.is_none())
                    .map(|_| (sample.width, sample.height)),
                aim,
                interpolated_join: sample.interpolated_join,
                provisional,
            }
        };
        result.samples = released
            .samples
            .iter()
            .filter(|sample| fresh(sample))
            .map(|sample| forward(sample, false))
            .collect();
        result.provisional = held.map(|held| forward(&held, true));
        result
    }

    /// The raw frame size of the newest camera frame of a running capture.
    pub(crate) fn frame_size(&self, id: &str) -> Option<(u32, u32)> {
        let counters = self
            .performance
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .get(id)
            .cloned()?;
        counters
            .newest_released()
            .map(|sample| (sample.width, sample.height))
    }

    /// `trace.gap_break_ms` resolved for the device's camera mode.
    pub(super) fn gap_break(&self, id: &str) -> std::time::Duration {
        let settings = self.tracking.app.load();
        let gap_us = oosst_core::geometry::InterpolationLimits::resolve(
            &settings.trace,
            self.frame_period_us(id),
        )
        .map(|limits| limits.gap_break_us)
        .unwrap_or(40_000);
        std::time::Duration::from_micros(gap_us.max(0) as u64)
    }

    /// Nominal frame period of the device's camera mode, µs (1/30 s when
    /// unknown).
    pub(super) fn frame_period_us(&self, id: &str) -> i64 {
        self.mode_for(id)
            .map(|mode| {
                (1_000_000.0 * f64::from(mode.interval_numerator)
                    / f64::from(mode.interval_denominator.max(1)))
                .round() as i64
            })
            .filter(|period| *period >= 1)
            .unwrap_or(33_333)
    }

    /// Aim position at an audio trigger (docs/09 §6–7, FR-SHOT-008).
    ///
    /// The bracketing frame after the trigger must exist (docs/09 §5.2
    /// (a)). G4 must pass. See [`Self::shot_context`].
    #[cfg(test)]
    pub fn aim_at(&self, id: &str, target_id: &str, at: Instant) -> Result<TriggerAim, String> {
        if self.latest_sample_at(id).is_none_or(|latest| latest < at) {
            return Err("Waiting for camera samples around trigger".to_owned());
        }
        let context =
            self.shot_context(id, target_id, at, None, oosst_core::audio::FireKind::Dry)?;
        context.aiming?;
        context.aim
    }

    /// Arrival time of the newest processed frame (valid or not). The
    /// tests use it in place of the forwarded samples of the input loop.
    #[cfg(test)]
    pub fn latest_sample_at(&self, id: &str) -> Option<Instant> {
        let counters = self
            .performance
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .get(id)
            .cloned()?;
        counters.newest_released().map(|sample| sample.at)
    }

    /// The newest frame time of the device: the newest released sample or
    /// the held sample, valid or not.
    pub fn newest_frame_at(&self, id: &str) -> Option<Instant> {
        let counters = self
            .performance
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .get(id)
            .cloned()?;
        let held = counters.held.load_full().map(|sample| sample.at);
        counters.newest_released().map(|sample| sample.at).max(held)
    }

    /// True when the camera gives no more samples (a stall, docs/08 §7).
    ///
    /// A delay of the samples is no stall. A large frame can need more time
    /// for its decode than the gap break, and the decode threads release
    /// their samples in groups. So the check uses the time of the newest
    /// release and of the newest read, not the time of the frame. Without a
    /// sample for [`LATE_SAMPLES`], the pipeline does not work, also when
    /// the camera still gives frames. In a replay, the check uses the frame
    /// times on the data clock (FR-DATA-009).
    pub fn stalled(&self, aims: &LiveAims, newest_frame: Option<Instant>, now: Instant) -> bool {
        let older = |at: Option<Instant>, now: Instant, limit: std::time::Duration| {
            at.is_none_or(|at| now.saturating_duration_since(at) > limit)
        };
        if self
            .simulator
            .as_ref()
            .is_some_and(|simulator| simulator.playback.is_some())
        {
            let clock = self.decision_clock(newest_frame, now);
            return older(aims.last_sample_at, clock, aims.gap_break);
        }
        older(aims.last_release_at, now, aims.gap_break)
            && (older(aims.last_read_at, now, aims.gap_break)
                || older(aims.last_release_at, now, LATE_SAMPLES))
    }

    /// The clock of the shot decision timeouts and of the stall check: in a
    /// replay, the data clock with `newest_frame`, the newest sample that
    /// the input loop forwarded; else `now` (FR-DATA-009).
    pub fn decision_clock(&self, newest_frame: Option<Instant>, now: Instant) -> Instant {
        match &self.simulator {
            Some(simulator) if simulator.playback.is_some() => {
                simulator.replay_clock(newest_frame, now)
            }
            _ => now,
        }
    }

    /// True when the simulated devices lose no data and wait for the
    /// pipeline: `replay` and record mode (FR-DATA-009).
    pub fn lossless(&self) -> bool {
        self.simulator
            .as_ref()
            .is_some_and(|simulator| simulator.lossless())
    }

    /// `trace.interp_max_ms` resolved for the device's camera mode, µs.
    pub fn interp_max_us(&self, id: &str) -> i64 {
        let settings = self.tracking.app.load();
        oosst_core::geometry::InterpolationLimits::resolve(
            &settings.trace,
            self.frame_period_us(id),
        )
        .map(|limits| limits.interp_max_us)
        .unwrap_or(83_333)
    }

    /// Camera context of a shot at `at` (docs/09 §5, §7). The station
    /// collects the history. The core does the rules (A2):
    /// - `aim`: core `shot_position` over the valid raw detections
    ///   (interpolated, or the nearest within `trace.interp_max_ms` as
    ///   `pos_approx`), then transformed (docs/10 §4.7).
    /// - `aiming`: G4. Valid samples must cover
    ///   `shot.min_tracking_before_ms` before the shot without a gap longer
    ///   than `trace.gap_break_ms`. Single rejected frames are gaps like
    ///   dropped frames, not failures. Missing frames do not end the
    ///   tracking (FR-SHOT-017).
    /// - `motion`: G7 evidence in the confirmation window, when `motion`
    ///   gives `(window_us, speed_mm_s)`.
    ///
    /// The recoil correction is for a shot of the kind [`oosst_core::audio::FireKind::Live`]
    /// only (FR-SHOT-016).
    ///
    /// An error means that no camera context exists (`device_lost`).
    pub fn shot_context(
        &self,
        id: &str,
        target_id: &str,
        at: Instant,
        motion: Option<(i64, f64)>,
        kind: oosst_core::audio::FireKind,
    ) -> Result<ShotContext, String> {
        let calibration = self.aim_calibration(id, target_id)?;
        let counters = self
            .performance
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .get(id)
            .cloned()
            .ok_or("Camera capture is not active")?;
        let mut history: Vec<_> = counters
            .history
            .iter()
            .filter_map(|slot| slot.load_full())
            .collect();
        history.sort_by_key(|sample| sample.at);
        let relative_us = |sample: &TimedDetection| -> i64 {
            if sample.at >= at {
                sample.at.duration_since(at).as_micros() as i64
            } else {
                -(at.duration_since(sample.at).as_micros() as i64)
            }
        };
        let same_mode = |sample: &TimedDetection| {
            sample.width == calibration.camera.image_width
                && sample.height == calibration.camera.image_height
        };
        let mut mode_changed = false;
        let valid: Vec<_> = history
            .iter()
            .filter_map(|sample| {
                let (u, v) = sample.centre()?;
                if !same_mode(sample) {
                    mode_changed = true;
                    return None;
                }
                Some(oosst_core::geometry::TimedSample {
                    seq: sample.sample.seq,
                    t_us: relative_us(sample),
                    x: u,
                    y: v,
                })
            })
            .collect();
        if valid.is_empty() && mode_changed {
            return Err("Camera mode changed; lock scale again".to_owned());
        }
        let settings = self.tracking.app.load();
        let frame_period_us = self.frame_period_us(id);
        let limits =
            oosst_core::geometry::InterpolationLimits::resolve(&settings.trace, frame_period_us)
                .map_err(|error| format!("Invalid interpolation limits: {error:?}"))?;
        let frames_us: Vec<i64> = history.iter().map(|sample| relative_us(sample)).collect();
        let aiming_limits = oosst_core::audio::context::AimingLimits {
            required_us: i64::from(settings.shot.min_tracking_before_ms) * 1000,
            gap_break_us: limits.gap_break_us,
            stall_max_us: i64::from(settings.trace.trace_gap_ms) * 1000,
        };
        let aiming =
            oosst_core::audio::context::aiming_context(&valid, &frames_us, 0, aiming_limits)
                .map_err(|failure| match failure {
                    oosst_core::audio::context::AimingFailure::NotVisibleBefore => {
                        "Target not visible before trigger".to_owned()
                    }
                    oosst_core::audio::context::AimingFailure::ShortTracking => format!(
                        "Need {} ms of continuous tracking before trigger",
                        settings.shot.min_tracking_before_ms
                    ),
                });
        let recoil_scale = (settings.trace.recoil_correction
            && kind == oosst_core::audio::FireKind::Live)
            .then_some(calibration.transform.px_per_mm);
        let aim = oosst_core::geometry::shot_position(&valid, 0, limits, recoil_scale)
            .map_err(|error| format!("Interpolation failed: {error:?}"))
            .map(|position| match position {
                // The camera gave no frame at the shot (FR-SHOT-017).
                oosst_core::geometry::ShotPosition::Unscored => {
                    oosst_core::geometry::position_without_frames(&valid, &frames_us, 0)
                        .unwrap_or(position)
                }
                position => position,
            })
            .and_then(|position| {
                let interp = crate::session_actor::view::ShotInterp::of(&position);
                match position {
                    oosst_core::geometry::ShotPosition::Interpolated { x, y, .. } => {
                        Ok((x, y, false, interp))
                    }
                    oosst_core::geometry::ShotPosition::Approx { x, y, .. } => {
                        Ok((x, y, true, interp))
                    }
                    oosst_core::geometry::ShotPosition::Unscored => {
                        Err("Target not visible at trigger".to_owned())
                    }
                }
            })
            .and_then(|(u, v, approx, interp)| {
                calibration
                    .transform
                    .raw_to_aim(u, v)
                    .map(|aim| TriggerAim {
                        aim,
                        zero: calibration.transform.zero,
                        pos_approx: approx,
                        interp,
                    })
                    .map_err(|error| format!("Invalid aim: {error:?}"))
            });
        // G7 uses the raw (pre-gate) detections of all frames, in
        // scale-only millimetres.
        let motion = motion.map(|(window_us, speed_mm_s)| {
            let scale = calibration.transform.px_per_mm;
            let samples: Vec<_> = history
                .iter()
                .filter(|sample| same_mode(sample))
                .map(|sample| {
                    let (u, v) = (sample.sample.u_px, sample.sample.v_px);
                    oosst_core::audio::MotionSample {
                        t_us: relative_us(sample),
                        raw_mm: (u.is_finite() && v.is_finite() && scale > 0.0)
                            .then(|| [f64::from(u) / scale, f64::from(v) / scale]),
                        valid: sample.sample.is_valid(),
                    }
                })
                .collect();
            oosst_core::audio::context::motion_evidence(
                &samples,
                0,
                oosst_core::audio::MotionParams {
                    window_us,
                    speed_mm_s,
                    frame_period_us,
                    gap_break_us: limits.gap_break_us,
                },
            )
        });
        Ok(ShotContext {
            aim,
            aiming,
            motion,
        })
    }

    /// The newest frame of a running camera, without a wait (FR-CAL-013).
    pub(crate) fn newest_frame(&self, device_id: &str) -> Option<NewestFrame> {
        self.active_frame_for(device_id)
            .ok()
            .flatten()
            .map(NewestFrame)
    }

    pub(super) fn active_frame_for(
        &self,
        device_id: &str,
    ) -> Result<Option<Arc<LatestLumaFrame>>, String> {
        let counters = self
            .performance
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .get(device_id)
            .cloned();
        let Some(counters) = counters else {
            return Ok(None);
        };
        if counters.elapsed_us.load(Ordering::Acquire) != 0 {
            return Ok(None);
        }
        let Some(frame) = counters.latest_frame.load_full() else {
            return Err(
                "Camera pipeline has no frame yet; wait for live preview and retry".to_owned(),
            );
        };
        let age = frame.arrived_at.elapsed();
        if age > counters.fresh_limit() {
            return Err(format!(
                "Camera processing is falling behind (newest processed frame is {} ms old); \
                 lower the frame rate or resolution, or run a release build",
                age.as_millis()
            ));
        }
        Ok(Some(frame))
    }
}
