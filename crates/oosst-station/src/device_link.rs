//! The connection state of the camera and the microphone (FR-CAP-008,
//! NFR-REL-003, docs/14 §10).
//!
//! The capture code reports state changes: the first data after an open
//! (`connected`), a lost device (`lost`, with the reason and the time
//! from the last data to the detection) and a requested stop (`idle`).
//! The device watcher reports whether the selected device is present.
//! The diagnostics endpoint shows the state, and the UI shows the banners.
//!
//! Calls happen only on state changes, never per frame or per audio
//! period, so the short mutex does not touch the real-time path (A4).

use serde::Serialize;
use std::{
    sync::Mutex,
    time::{Duration, Instant},
};

/// The state of a device link.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum LinkStatus {
    /// No capture runs.
    #[default]
    Idle,
    /// Capture runs and data arrives.
    Connected,
    /// Capture is wanted, but the device is lost. The station tries to
    /// open it again every second.
    Lost,
}

/// A snapshot of a device link.
#[derive(Clone, Debug, Default, Serialize)]
pub struct LinkState {
    pub status: LinkStatus,
    pub device_id: Option<String>,
    /// True or false from the device watcher; `None` before its first
    /// check.
    pub present: Option<bool>,
    /// Unix ms of the last status change.
    pub since_unix_ms: Option<u64>,
    /// How often the device was lost.
    pub losses: u64,
    /// How often the device came back after a loss.
    pub recoveries: u64,
    /// Failed open attempts during the current loss.
    pub retries: u64,
    pub last_error: Option<String>,
    /// Time from the last data to the detection of the last loss, ms.
    pub last_detection_ms: Option<u64>,
    /// Duration of the last loss, ms.
    pub last_outage_ms: Option<u64>,
    #[serde(skip)]
    lost_at: Option<Instant>,
}

/// The state of a device in one word for a client that shows no details, for
/// example the lane tile of the hub (FR-HUB-024).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum DeviceCondition {
    Ok,
    /// Capture is wanted, but the device gives no data.
    Lost,
    /// No capture runs, and the selected device is not connected.
    Missing,
}

impl LinkState {
    pub fn condition(&self) -> DeviceCondition {
        match (self.status, self.present) {
            (LinkStatus::Lost, _) => DeviceCondition::Lost,
            (LinkStatus::Idle, Some(false)) => DeviceCondition::Missing,
            _ => DeviceCondition::Ok,
        }
    }
}

/// The shared state of one device link.
#[derive(Default)]
pub struct DeviceLink {
    state: Mutex<LinkState>,
}

fn duration_ms(duration: Duration) -> u64 {
    u64::try_from(duration.as_millis()).unwrap_or(u64::MAX)
}

impl DeviceLink {
    fn with<T>(&self, change: impl FnOnce(&mut LinkState) -> T) -> T {
        let mut state = self
            .state
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        change(&mut state)
    }

    /// Data arrives from `device_id` after an open.
    pub fn connected(&self, device_id: &str) {
        self.with(|state| {
            if state.status == LinkStatus::Lost {
                state.recoveries += 1;
                state.last_outage_ms = state.lost_at.map(|at| duration_ms(at.elapsed()));
                tracing::info!(
                    device = device_id,
                    outage_ms = state.last_outage_ms,
                    "Device is back"
                );
            }
            if state.status != LinkStatus::Connected {
                state.since_unix_ms = Some(crate::camera::unix_ms_now());
            }
            state.status = LinkStatus::Connected;
            state.device_id = Some(device_id.to_owned());
            state.present = Some(true);
            state.retries = 0;
            state.lost_at = None;
        });
    }

    /// The device stopped or could not be opened while capture is wanted.
    /// `last_data_at` is the time of the last frame or audio period.
    pub fn lost(&self, device_id: &str, reason: &str, last_data_at: Option<Instant>) {
        self.with(|state| {
            if state.status == LinkStatus::Lost {
                state.retries += 1;
                // A retry each second gives a new line only for a new reason.
                if state.last_error.as_deref() != Some(reason) {
                    tracing::warn!(device = device_id, reason, "Device not opened again");
                }
            } else {
                state.losses += 1;
                state.lost_at = Some(Instant::now());
                state.since_unix_ms = Some(crate::camera::unix_ms_now());
                state.last_detection_ms = last_data_at.map(|at| duration_ms(at.elapsed()));
                tracing::warn!(
                    device = device_id,
                    reason,
                    detection_ms = state.last_detection_ms,
                    "Device lost"
                );
            }
            state.status = LinkStatus::Lost;
            state.device_id = Some(device_id.to_owned());
            state.last_error = Some(reason.to_owned());
        });
    }

    /// Capture stopped on request.
    pub fn idle(&self) {
        self.with(|state| {
            if state.status != LinkStatus::Idle {
                state.since_unix_ms = Some(crate::camera::unix_ms_now());
            }
            state.status = LinkStatus::Idle;
            state.retries = 0;
            state.lost_at = None;
        });
    }

    /// The device watcher's presence check of the selected device.
    pub fn set_present(&self, device_id: Option<&str>, present: bool) {
        self.with(|state| {
            if state.present != Some(present) {
                tracing::info!(device = device_id, present, "Device presence changed");
            }
            state.present = Some(present);
            if state.status == LinkStatus::Idle {
                state.device_id = device_id.map(str::to_owned);
            }
        });
    }

    pub fn status(&self) -> LinkStatus {
        self.with(|state| state.status)
    }

    pub fn snapshot(&self) -> LinkState {
        self.with(|state| state.clone())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nfr_rel_003_link_counts_losses_retries_and_recoveries() {
        let link = DeviceLink::default();
        assert_eq!(link.status(), LinkStatus::Idle);
        link.connected("cam");
        let last_frame = Instant::now();
        link.lost("cam", "Camera lost: no frame for 800 ms", Some(last_frame));
        link.lost("cam", "Camera cam is not connected", None);
        let state = link.snapshot();
        assert_eq!(state.status, LinkStatus::Lost);
        assert_eq!((state.losses, state.retries), (1, 1));
        assert_eq!(
            state.last_error.as_deref(),
            Some("Camera cam is not connected")
        );
        assert!(state.last_detection_ms.is_some_and(|ms| ms < 1000));
        link.connected("cam");
        let state = link.snapshot();
        assert_eq!(state.status, LinkStatus::Connected);
        assert_eq!((state.recoveries, state.retries), (1, 0));
        assert!(state.last_outage_ms.is_some());
        link.set_present(Some("cam"), false);
        assert_eq!(link.snapshot().present, Some(false));
        link.idle();
        assert_eq!(link.status(), LinkStatus::Idle);
        let json = serde_json::to_value(link.snapshot()).expect("json");
        assert_eq!(json["status"], "idle");
        assert!(json.get("lost_at").is_none());
    }

    #[test]
    fn fr_hub_024_condition_of_a_device() {
        let link = DeviceLink::default();
        let condition = || link.snapshot().condition();
        // Before the first check, the station does not know the device state.
        assert_eq!(condition(), DeviceCondition::Ok);
        link.set_present(Some("cam"), false);
        assert_eq!(condition(), DeviceCondition::Missing);
        link.connected("cam");
        assert_eq!(condition(), DeviceCondition::Ok);
        link.lost("cam", "Camera lost: no frame for 800 ms", None);
        assert_eq!(condition(), DeviceCondition::Lost);
        link.set_present(Some("cam"), false);
        assert_eq!(condition(), DeviceCondition::Lost);
        link.idle();
        assert_eq!(condition(), DeviceCondition::Missing);
    }
}
