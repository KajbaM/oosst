//! The replay ring of a channel and the state of a client in the stream
//! hub, with its bounded queue and its gaps (docs/17 §3.3, FR-NET-002).

use super::{Entry, HubConfig, Outgoing, AIM, AIM_RETRACT, PREVIEW};
use crate::access::Role;
use crate::protocol::channel_exists_for;
use serde_json::Value;
use std::{
    collections::{BTreeMap, BTreeSet, VecDeque},
    sync::Arc,
    time::Instant,
};
use tokio::sync::Notify;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Gap {
    pub(super) from_seq: u64,
    pub(super) to_seq: u64,
    pub(super) t_from_us: Option<i64>,
    pub(super) t_to_us: Option<i64>,
    pub(super) dropped: u64,
    pub(super) reason: &'static str,
}

pub(super) struct Ring {
    pub(super) entries: VecDeque<Arc<Entry>>,
    pub(super) bytes: usize,
    pub(super) last_seq: u64,
}

impl Ring {
    pub(super) fn new() -> Self {
        Self {
            entries: VecDeque::new(),
            bytes: 0,
            last_seq: 0,
        }
    }

    /// First sequence number still replayable (`buffer_from_seq`).
    pub(super) fn buffer_from_seq(&self) -> u64 {
        self.entries
            .front()
            .map_or(self.last_seq + 1, |entry| entry.seq)
    }

    pub(super) fn prune(&mut self, ch: &str, config: &HubConfig, now: Instant) {
        while let Some(front) = self.entries.front() {
            let expired = if ch == AIM {
                self.entries.len() > config.aim_max_entries
                    || now.saturating_duration_since(front.arrived) > config.aim_retention
            } else {
                self.entries.len() > config.other_max_entries || self.bytes > config.other_max_bytes
            };
            if !expired {
                break;
            }
            self.bytes = self.bytes.saturating_sub(front.wire_bytes());
            self.entries.pop_front();
        }
    }
}

/// Per-client state inside the hub.
pub(super) struct Slot {
    pub(super) subs: BTreeSet<String>,
    pub(super) all: bool,
    pub(super) spike_delay: bool,
    pub(super) queue: VecDeque<Outgoing>,
    pub(super) queue_bytes: usize,
    pub(super) gaps: BTreeMap<&'static str, Vec<Gap>>,
    pub(super) notify: Arc<Notify>,
    pub(super) client_id: String,
    pub(super) client_name: String,
    pub(super) connected: Instant,
    pub(super) sent: u64,
    pub(super) dropped: u64,
    pub(super) gaps_sent: u64,
    pub(super) perf: Option<(Value, Instant)>,
    /// The paired client of the token of this socket (FR-NET-006).
    pub(super) paired: Option<String>,
    /// True after a revoke: the socket sends what is queued and closes.
    pub(super) revoked: bool,
    /// The role of the connection. It selects the messages (`audience`).
    pub(super) role: Role,
}

impl Slot {
    pub(super) fn subscribed(&self, ch: &str) -> bool {
        if !channel_exists_for(ch, self.role) {
            return false;
        }
        if ch == AIM_RETRACT {
            return self.subs.contains(ch) || (!self.spike_delay && self.subscribed(AIM));
        }
        (self.all && ch != PREVIEW) || self.subs.contains(ch)
    }

    pub(super) fn add_gap(&mut self, ch: &'static str, gap: Gap) {
        let gaps = self.gaps.entry(ch).or_default();
        match gaps.last_mut() {
            Some(last) if last.to_seq + 1 == gap.from_seq && last.reason == gap.reason => {
                last.to_seq = gap.to_seq;
                last.t_to_us = gap.t_to_us.or(last.t_to_us);
                last.dropped += gap.dropped;
            }
            _ => gaps.push(gap),
        }
        self.notify.notify_one();
    }

    pub(super) fn purge_channel(&mut self, ch: &str) {
        let mut bytes = self.queue_bytes;
        self.queue.retain(|item| match item {
            Outgoing::Entry(entry) if entry.ch == ch => {
                bytes = bytes.saturating_sub(entry.wire_bytes());
                false
            }
            _ => true,
        });
        self.queue_bytes = bytes;
        self.gaps.remove(ch);
    }
}
