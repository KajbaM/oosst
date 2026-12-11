//! Live metrics from the stored session (FR-MET-002, OpenSpec change
//! `live-metrics-consistency` design D1).
//!
//! The actor computes the metrics of a shot at the shot, from its trace
//! gate, and it keeps only W[−C, 0] of each shot afterwards. So it cannot
//! compute again the values that a placement correction, a promotion or a
//! shot edit changes. The actor marks these shots. After the next full
//! write it asks the history writer for their metrics, computed from the
//! stored samples as the recompute job does. A spawned task waits for the
//! answer, so the actor does not wait for the disk (A4). The actor applies
//! the values only when the shot list did not change since the request
//! (`shots_revision`), else it marks the shots again (A5).

use super::Actor;
use crate::history;
use serde_json::{json, Map, Value};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;
use tokio::sync::oneshot;

/// A request for the metrics of marked shots.
pub(crate) struct MetricsJob {
    session_id: String,
    revision: u64,
    ids: BTreeSet<u32>,
    pub(crate) answer: oneshot::Receiver<Result<Value, String>>,
}

impl Actor {
    /// Marks the shot `id` for metrics from the stored session.
    pub(crate) fn mark_metrics_stale(&mut self, id: u32) {
        self.metrics_stale.insert(id);
    }

    /// Marks the next shot after `t_us` that counts in the results: its
    /// `interval_s` uses the previous counted shot (Q-MET-5).
    pub(crate) fn mark_next_shot_stale(&mut self, t_us: i64) {
        let next = self
            .snapshot
            .shots
            .iter()
            .filter(|shot| shot.counts_in_results() && shot.t_us > t_us)
            .min_by_key(|shot| shot.t_us)
            .map(|shot| shot.id);
        if let Some(id) = next {
            self.mark_metrics_stale(id);
        }
    }

    /// Starts a request for the marked shots, after a full write stored the
    /// change. `None` without marks or without a stored session.
    pub(crate) fn start_metrics_job(
        &mut self,
        writer: &history::HistoryWriter,
    ) -> Option<MetricsJob> {
        if self.metrics_stale.is_empty() || self.dirty {
            return None;
        }
        let Some(session_id) = self.snapshot.session_id.clone() else {
            self.metrics_stale.clear();
            return None;
        };
        let ids = std::mem::take(&mut self.metrics_stale);
        let numbers: Vec<usize> = self
            .snapshot
            .shots
            .iter()
            .filter(|shot| ids.contains(&shot.id))
            .map(|shot| shot.number)
            .collect();
        if numbers.is_empty() {
            return None;
        }
        let control_ms = self.settings.metrics.control_time_ms;
        let (reply, answer) = oneshot::channel();
        let writer = writer.clone();
        let id = session_id.clone();
        tokio::spawn(async move {
            let _ = reply.send(writer.shot_metrics(id, numbers, control_ms).await);
        });
        Some(MetricsJob {
            session_id,
            revision: self.snapshot.shots_revision,
            ids,
            answer,
        })
    }

    /// Applies the answer of `job`: the changed values go to the shots and
    /// to the clients in one `shot.metrics_patch` (FR-SHOT-006). A changed
    /// shot list marks the shots again; a failed request is counted.
    pub(crate) fn finish_metrics_job(&mut self, job: MetricsJob, answer: Result<Value, String>) {
        if self.snapshot.session_id.as_deref() != Some(job.session_id.as_str()) {
            return;
        }
        let rows = match answer {
            Ok(rows) => rows,
            Err(error) => {
                // A10: counted and logged; the shots keep their values.
                self.metrics_job_failures += 1;
                tracing::warn!(%error, "live metrics from the stored session failed");
                return;
            }
        };
        if job.revision != self.snapshot.shots_revision {
            self.metrics_stale.extend(job.ids);
            return;
        }
        let mut patch: BTreeMap<String, Map<String, Value>> = BTreeMap::new();
        for row in rows["rows"].as_array().into_iter().flatten() {
            let Some(number) = row["number"].as_u64() else {
                continue;
            };
            let Some(shot) = self
                .snapshot
                .shots
                .iter_mut()
                .map(Arc::make_mut)
                .find(|shot| shot.number as u64 == number && job.ids.contains(&shot.id))
            else {
                continue;
            };
            let Some(values) = row["metrics"].as_object() else {
                continue;
            };
            let current = shot.metrics.get_or_insert_with(|| json!({}));
            for (key, value) in values {
                if current.get(key) != Some(value) {
                    current[key.as_str()] = value.clone();
                    patch
                        .entry(key.clone())
                        .or_default()
                        .insert(shot.id.to_string(), value.clone());
                }
            }
        }
        if patch.is_empty() {
            return;
        }
        let t_us = self.clock_us;
        let data = json!({ "metrics": patch });
        self.emit_shot("shot.metrics_patch", t_us, |_, shots_revision| {
            let mut data = data;
            data["shots_revision"] = json!(shots_revision);
            data
        });
        // The new values are stored with the next full write (A9).
        self.mark_changed();
    }
}
