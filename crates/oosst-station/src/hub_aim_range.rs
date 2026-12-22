//! A range of the live aim samples from the memory of the hub
//! (`GET /api/v1/live/aim`, FR-NET-008, docs/17 §4.6).

use super::{Body, Entry, Hub, AIM};
use crate::protocol::{encode_aim_batch, AimRecord, AIM_BATCH_MAX};
use std::sync::Arc;

/// The hub does not have the start of the range.
#[derive(Debug, PartialEq, Eq)]
pub enum AimRangeGone {
    /// The epoch is not the epoch of this station run.
    Epoch,
    /// The first sample is older than the buffer.
    Expired { buffer_from_seq: u64 },
}

impl Hub {
    /// The samples `from_seq` to `to_seq` (both included) of the epoch
    /// `epoch`, as `aim` batches (docs/17 §3.5.1). A new batch starts after
    /// a missing sequence number, at a new episode and after 512 samples.
    /// The range stops at the newest sample. The samples are final: a spike
    /// has no position, and the sample that waits for its spike decision is
    /// not in the answer (FR-DET-009).
    pub fn aim_range(
        &self,
        epoch: &str,
        from_seq: u64,
        to_seq: u64,
    ) -> Result<Vec<u8>, AimRangeGone> {
        if epoch != self.epoch() {
            return Err(AimRangeGone::Epoch);
        }
        // The lock covers only the copy of the references (A4).
        let entries: Vec<Arc<Entry>> = {
            let inner = self.lock();
            let Some(ring) = inner.rings.get(AIM) else {
                return Ok(Vec::new());
            };
            let buffer_from_seq = ring.buffer_from_seq();
            if from_seq < buffer_from_seq {
                return Err(AimRangeGone::Expired { buffer_from_seq });
            }
            let held = inner.held.as_ref();
            ring.entries
                .iter()
                .skip_while(|entry| entry.seq < from_seq)
                .take_while(|entry| entry.seq <= to_seq)
                .filter(|entry| !held.is_some_and(|held| Arc::ptr_eq(held, entry)))
                .map(Arc::clone)
                .collect()
        };
        Ok(encode(&entries))
    }
}

/// The samples of `entries` as batches. The caller gives the entries in
/// the order of the sequence numbers.
fn encode(entries: &[Arc<Entry>]) -> Vec<u8> {
    let mut out = Vec::new();
    let mut batch: Vec<AimRecord> = Vec::new();
    let (mut first_seq, mut episode) = (0, [0; 16]);
    for entry in entries {
        // A message that is not a sample leaves a jump in the numbers.
        let Body::Aim {
            record,
            episode: of_sample,
            ..
        } = &entry.body
        else {
            continue;
        };
        let follows = entry.seq == first_seq + batch.len() as u64;
        if !batch.is_empty() && (!follows || *of_sample != episode || batch.len() == AIM_BATCH_MAX)
        {
            encode_aim_batch(first_seq, episode, &batch, &mut out);
            batch.clear();
        }
        if batch.is_empty() {
            (first_seq, episode) = (entry.seq, *of_sample);
        }
        batch.push(entry.effective(*record, true));
    }
    if !batch.is_empty() {
        encode_aim_batch(first_seq, episode, &batch, &mut out);
    }
    out
}
