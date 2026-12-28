//! Device rules that the station adapters share (docs/14 §8, docs/13 §7.1).
//!
//! - [`identity`]: the stable identity of a USB device and the rules that
//!   find a stored device again after a reconnect or a `/dev/video*`
//!   renumbering (FR-CAP-001, FR-CAP-008). The rules that select the
//!   microphone (FR-CAP-009).
//! - [`bandwidth`]: the USB bandwidth estimate of a camera mode and the
//!   suggestion of a lower mode (FR-CAP-002).
//! - [`rate`]: the delivered frame rate and the low-rate warning
//!   (FR-CAP-012).
//!
//! All functions are pure. The station reads sysfs, V4L2 and the audio
//! library, and gives the values to these functions.

pub mod bandwidth;
pub mod damage;
pub mod identity;
pub mod rate;
