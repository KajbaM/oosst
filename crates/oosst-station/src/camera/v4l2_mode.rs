//! Opens a V4L2 camera mode: the format, then the frame interval
//! (FR-CAP-002).
//!
//! A UVC driver sets the frame interval to the default interval of the
//! frame size on each `VIDIOC_S_FMT` (`uvc_v4l2_try_format`). A second
//! `set_format` on a new device handle therefore loses the selected frame
//! rate. Each open sets the frame interval after the format, and the
//! pipeline uses the interval that the driver gives back.

use std::io;
use v4l::{video::Capture, Device, Format, FourCC, Fraction};

/// The two calls that open a camera mode.
pub(super) trait ModeDevice {
    fn apply_format(&self, format: &Format) -> io::Result<Format>;
    fn apply_interval(&self, interval: Fraction) -> io::Result<Fraction>;
}

impl ModeDevice for Device {
    fn apply_format(&self, format: &Format) -> io::Result<Format> {
        self.set_format(format)
    }

    fn apply_interval(&self, interval: Fraction) -> io::Result<Fraction> {
        self.set_params(&v4l::video::capture::Parameters::new(interval))
            .map(|parameters| parameters.interval)
    }
}

/// The format and the frame interval that the driver applied.
#[derive(Debug, Clone, Copy)]
pub(super) struct AppliedMode {
    pub format: Format,
    pub interval: Fraction,
}

/// Why a mode did not open: the step and the driver error.
#[derive(Debug)]
pub(super) enum ModeError {
    Format(io::Error),
    Interval(io::Error),
}

impl std::fmt::Display for ModeError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Format(error) => write!(f, "{error}"),
            Self::Interval(error) => write!(f, "could not set the frame rate: {error}"),
        }
    }
}

/// Sets the format and then the frame interval
/// `interval_numerator / interval_denominator` (FR-CAP-002).
pub(super) fn apply_mode(
    device: &impl ModeDevice,
    width: u32,
    height: u32,
    fourcc: FourCC,
    interval: Fraction,
) -> Result<AppliedMode, ModeError> {
    let format = device
        .apply_format(&Format::new(width, height, fourcc))
        .map_err(ModeError::Format)?;
    let interval = device
        .apply_interval(interval)
        .map_err(ModeError::Interval)?;
    Ok(AppliedMode { format, interval })
}

/// True when two frame intervals are the same time.
pub(super) fn same_interval(a: Fraction, b: Fraction) -> bool {
    u64::from(a.numerator) * u64::from(b.denominator)
        == u64::from(b.numerator) * u64::from(a.denominator)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;

    /// A device that behaves like the UVC driver: each format call sets
    /// the default frame interval of the frame size.
    struct UvcLike {
        default: Fraction,
        interval: Cell<Fraction>,
        calls: Cell<u32>,
    }

    impl UvcLike {
        fn new(default: Fraction) -> Self {
            Self {
                default,
                interval: Cell::new(default),
                calls: Cell::new(0),
            }
        }
    }

    impl ModeDevice for UvcLike {
        fn apply_format(&self, format: &Format) -> io::Result<Format> {
            self.calls.set(self.calls.get() + 1);
            self.interval.set(self.default);
            Ok(*format)
        }

        fn apply_interval(&self, interval: Fraction) -> io::Result<Fraction> {
            self.interval.set(interval);
            Ok(interval)
        }
    }

    #[test]
    fn fr_cap_002_each_open_keeps_the_selected_frame_interval() {
        let device = UvcLike::new(Fraction::new(1, 120));
        let sixty = Fraction::new(1, 60);
        // The mode is selected, then the pipeline opens the device again.
        for _ in 0..2 {
            let applied =
                apply_mode(&device, 1280, 720, FourCC::new(b"MJPG"), sixty).expect("mode");
            assert!(same_interval(applied.interval, sixty));
            assert!(same_interval(device.interval.get(), sixty));
            assert_eq!((applied.format.width, applied.format.height), (1280, 720));
        }
        assert_eq!(device.calls.get(), 2);
    }

    #[test]
    fn fr_cap_002_interval_errors_name_the_frame_rate() {
        struct Refuses;
        impl ModeDevice for Refuses {
            fn apply_format(&self, format: &Format) -> io::Result<Format> {
                Ok(*format)
            }
            fn apply_interval(&self, _: Fraction) -> io::Result<Fraction> {
                Err(io::Error::from_raw_os_error(22))
            }
        }
        let error = apply_mode(
            &Refuses,
            640,
            480,
            FourCC::new(b"YUYV"),
            Fraction::new(1, 60),
        )
        .expect_err("refused");
        assert!(matches!(error, ModeError::Interval(_)));
        assert!(error
            .to_string()
            .starts_with("could not set the frame rate"));
    }

    #[test]
    fn fr_cap_002_same_interval_compares_the_time() {
        assert!(same_interval(Fraction::new(1, 60), Fraction::new(2, 120)));
        assert!(!same_interval(Fraction::new(1, 60), Fraction::new(1, 120)));
    }
}
