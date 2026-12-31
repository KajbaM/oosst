//! The status of the audio service for the API (docs/17 §4.6).

use super::{
    capture::requested_buffer_us, config::AudioConfig, run::finite_or_null, snippets::SNIPPET_RING,
    AudioService,
};
use crate::device_link::DeviceCondition;
use oosst_core::audio::{peak_dbfs, FireKind, PEAK_HOLD_WINDOW_US};
use oosst_core::settings::Settings;
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::sync::atomic::Ordering;

pub(super) fn merge(into: &mut Value, from: Value) {
    if let (Some(into), Value::Object(from)) = (into.as_object_mut(), from) {
        into.extend(from);
    }
}

impl AudioService {
    /// The microphone that the status shows: the input of the wanted
    /// capture, or after a stop the stored selection, which a client can
    /// change before the next start (FR-CAP-009). The simulated microphone
    /// is never stored, so it stays the choice of the client.
    pub(super) fn reported_device<'a>(&self, of_run: &'a str, settings: &'a Settings) -> &'a str {
        let wanted = self
            .wanted
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .is_some();
        if wanted || of_run == crate::sim::MICROPHONE_ID {
            return of_run;
        }
        settings.audio.device_id.as_deref().unwrap_or("auto")
    }

    /// The state of the microphone (FR-HUB-024). After "Stop capture" the
    /// station does not use the microphone, so its state is not a problem.
    pub fn condition(&self) -> DeviceCondition {
        if self.stopped_by_user.load(Ordering::Relaxed) {
            return DeviceCondition::Ok;
        }
        self.link.snapshot().condition()
    }

    pub fn status(&self) -> Value {
        self.collect_snippets();
        let settings = self.settings();
        let fingerprints: BTreeMap<&str, Value> = FireKind::ALL
            .iter()
            .map(|kind| {
                let print = self
                    .fingerprints
                    .read()
                    .unwrap_or_else(std::sync::PoisonError::into_inner)
                    .get(kind)
                    .map_or(Value::Null, |print| json!(print));
                (kind.as_str(), print)
            })
            .collect();
        let teach = self.teach_status();
        let snippets = json!({
            "policy": settings.audio.save_snippets,
            "stored": self.snippets.read().unwrap_or_else(std::sync::PoisonError::into_inner).len(),
            "evicted": self.snippets_evicted.load(Ordering::Relaxed),
            "outbox_dropped": self.snippet_outbox_dropped.load(Ordering::Relaxed),
            "capacity": SNIPPET_RING,
        });
        let common = json!({
            "settings": {
                "hp_hz": settings.audio.hp_hz,
                "abs_threshold_db": settings.audio.abs_threshold_db,
                "snr_margin_db": settings.audio.snr_margin_db,
                "preset": settings.audio.preset,
            },
            "fingerprints": fingerprints,
            "live_fire_mode": self.live_fire_mode(),
            "teach": teach,
            "snippets": snippets,
            "stopped_by_user": self.stopped_by_user.load(Ordering::Relaxed),
            "last_event": *self.last_event.read().unwrap_or_else(std::sync::PoisonError::into_inner),
            "recent_events": *self.recent_events.read().unwrap_or_else(std::sync::PoisonError::into_inner),
        });
        let current = self
            .current
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let link = serde_json::to_value(self.link.snapshot()).unwrap_or(Value::Null);
        let Some(run) = current.as_ref() else {
            let mut status = json!({
                "running": false,
                "config": AudioConfig::from_settings(
                    settings.audio.device_id.as_deref().unwrap_or("auto"),
                    &settings,
                ),
                "link": link,
            });
            merge(&mut status, common);
            return status;
        };
        let clock = **run.clock.load();
        let detector = **run.detector.load();
        let mut status = json!({
            // A retry after a loss installs a new run before its open
            // fails; it is not running until the input opened (FR-CAP-008).
            "running":run.running.load(Ordering::Acquire) && run.opened.load(Ordering::Acquire),
            "config":AudioConfig::from_settings(
                self.reported_device(&run.config.device_id, &settings),
                &settings,
            ),
            "sample_rate":run.sample_rate.load(Ordering::Relaxed), "channels":1,
            // The stereo-to-mono step (docs/09 §2): the input channels,
            // the mode and the channel that `max` uses.
            "input_channels":run.input_channels.load(Ordering::Relaxed),
            "channel_mode":settings.audio.channel_mode,
            "selected_channel":run.selected_channel.load(Ordering::Relaxed),
            // Requested device buffer (NFR-LAT-003).
            "requested_buffer_us": requested_buffer_us(),
            "captured_samples":run.captured.load(Ordering::Relaxed),
            "dropped_samples":run.dropped.load(Ordering::Relaxed),
            "input_overruns":run.input_overruns(),
            "candidates":run.candidates.load(Ordering::Relaxed),
            "event_overruns":run.event_overruns.load(Ordering::Relaxed),
            "envelope_drops":run.envelope_drops.load(Ordering::Relaxed),
            "level_dbfs":peak_dbfs(f32::from_bits(run.peak.load(Ordering::Relaxed))),
            "last_trigger_dbfs":peak_dbfs(f32::from_bits(run.last_trigger.load(Ordering::Relaxed))),
            "peak_hold_dbfs":peak_dbfs(f32::from_bits(run.peak_hold.load(Ordering::Relaxed))),
            "peak_hold_window_ms":PEAK_HOLD_WINDOW_US / 1000,
            "max_dbfs":peak_dbfs(f32::from_bits(run.max_peak.load(Ordering::Relaxed))),
            "peak_resets":run.peak_resets.load(Ordering::Relaxed),
            "noise_floor_dbfs":finite_or_null(&run.noise_floor),
            "trigger_dbfs":finite_or_null(&run.trigger_level),
            "timestamp_kind":"clock_model",
            "clock":{
                "residual_rms_us":clock.residual_rms_us, "drift_ppm":clock.drift_ppm,
                "pairs":clock.pairs, "outliers":clock.outliers, "resyncs":clock.resyncs,
                "period_drops":run.period_drops.load(Ordering::Relaxed),
            },
            "detector":detector,
            "snippet_drops":run.snippet_drops.load(Ordering::Relaxed),
            "error":*run.error.read().unwrap_or_else(std::sync::PoisonError::into_inner),
            "input":*run.input.read().unwrap_or_else(std::sync::PoisonError::into_inner),
            "link": link,
        });
        // While the link is lost, a retry run can exist that has no error of
        // its own yet. Report the loss of the link so that `running`,
        // `error` and `link` always agree (FR-CAP-008).
        if status["link"]["status"] == "lost" {
            status["running"] = Value::Bool(false);
            if status["error"].is_null() {
                status["error"] = status["link"]["last_error"].clone();
            }
        }
        merge(&mut status, common);
        status
    }
}
