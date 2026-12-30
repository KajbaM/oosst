//! Stream hub: per-channel sequence numbers, replay rings and bounded
//! per-client queues (docs/14 §3, §5.1; docs/17 §3.3, §6).
//!
//! Implements FR-NET-002 (sequence-numbered channels, replay buffers,
//! explicit gaps) and the protocol part of FR-DET-009 (`aim.retract`,
//! `spike_delay`). Producers keep publishing `ServerEvent`s on the station
//! broadcast channel; the hub pump is its only consumer, assigns the
//! **hub** sequence number per channel (the producer `seq` is ignored) and
//! appends each message once to the channel ring. Every client has its own
//! cursor (a queue of shared `Arc<Entry>`), so a read never consumes or
//! clears shared state (A6), and a slow client only loses its own oldest
//! queued messages, with an explicit `gap` and counters (A4, A10).
//!
//! All operations take one short mutex section without I/O or awaiting;
//! the pump never waits on a socket, so the session actor is never blocked.
//!
//! A message has an audience: the roles that receive it (FR-NET-003). A
//! client of another role gets a `withheld` message with the same `ch`,
//! `seq` and `t_us` and an empty `data`. Thus each client sees the same
//! sequence numbers, and a jump in `seq` is always a real gap. The
//! physiological sensor channels do not exist for a role other than `owner`
//! (FR-SEN-040): such a client gets no message in their place.

use crate::access::{Class, Role};
use crate::diagnostics::StationStats;
use crate::protocol::{channel_exists_for, AimRecord};
use crate::{task_guard::TaskGuard, ServerEvent};
use axum::{body::Bytes, extract::ws::Utf8Bytes};
use oosst_core::vision::flags;
use serde_json::{json, Value};
use std::{
    collections::{BTreeMap, BTreeSet, VecDeque},
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Mutex, MutexGuard, PoisonError,
    },
    time::{Duration, Instant},
};
use tokio::sync::{broadcast, Notify};

pub const AIM: &str = "aim";
pub const AIM_RETRACT: &str = "aim.retract";
/// The producer confirmed its last provisional sample, and the next frame
/// has no aim point. It releases the held sample; no client gets it.
pub const AIM_CONFIRM: &str = "aim.confirm";
pub const PREVIEW: &str = "preview";
/// Subscribes to every channel except `preview` (additive to docs/17 §3.2).
pub const ALL: &str = "*";
/// The type of a message in place of one that the role must not get.
pub const WITHHELD: &str = "withheld";
/// Channels whose latest message per type forms the snapshot (docs/17 §3.4).
const SNAPSHOT_CHANNELS: [&str; 2] = ["state", "episode"];
const SNAPSHOT_EXCLUDED_KINDS: [&str; 2] = ["error", "log"];
/// Window of the session-clock estimate (see [`Hub::session_offset_us`]).
const CLOCK_WINDOW_US: i64 = 2_000_000;
/// How far back an `aim.retract` may reach (provisional samples are
/// retracted one frame later, docs/08 §6.2).
const RETRACT_SEARCH: usize = 64;

/// Longest hold of a provisional aim sample, ms (docs/08 §6.2).
const SPIKE_HOLD_MS: u64 = 100;

/// Buffer sizes (docs/17 §3.3, §6).
#[derive(Clone, Debug)]
pub struct HubConfig {
    /// `aim` ring: the last 120 s by hub arrival time…
    pub aim_retention: Duration,
    /// …but never more entries than this (120 s at 250 Hz).
    pub aim_max_entries: usize,
    /// Other rings: the last 1000 messages…
    pub other_max_entries: usize,
    /// …and at most this many bytes (full `state` snapshots are large).
    pub other_max_bytes: usize,
    /// Per-client send queue bound (4 MB); drop-oldest past it.
    pub client_queue_bytes: usize,
    /// Longest hold of a provisional aim sample for `spike_delay` clients.
    pub spike_hold: Duration,
}

impl HubConfig {
    /// The rings and the client queues of the settings (A3):
    /// `network.aim_replay_buffer_s` (start) and `network.client_queue_max_mb`
    /// (live, through [`Hub::set_client_queue_bytes`]). The `aim` ring holds
    /// at most 250 samples per second of retention.
    pub fn from_settings(settings: &oosst_core::settings::Settings) -> Self {
        let seconds = u64::from(settings.network.aim_replay_buffer_s);
        Self {
            aim_retention: Duration::from_secs(seconds),
            aim_max_entries: usize::try_from(seconds * 250).unwrap_or(usize::MAX),
            other_max_entries: 1000,
            other_max_bytes: 8 << 20,
            client_queue_bytes: (settings.network.client_queue_max_mb as usize) << 20,
            spike_hold: Duration::from_millis(SPIKE_HOLD_MS),
        }
    }
}

impl Default for HubConfig {
    fn default() -> Self {
        Self::from_settings(&oosst_core::settings::Settings::default())
    }
}

/// Payload of a ring entry.
pub enum Body {
    /// A live aim sample, sent in binary batches (docs/17 §3.5.1).
    Aim {
        record: AimRecord,
        episode: [u8; 16],
        /// Not yet spike-classified (docs/08 §6.2); held for `spike_delay`.
        provisional: bool,
        producer_seq: u64,
    },
    /// Any other message, serialised once as the full JSON text frame.
    Json(Utf8Bytes),
    /// A binary frame of a sensor channel (docs/17 §3.5.4).
    Frame(Bytes),
}

/// One sequenced message, shared by the ring and every client queue.
pub struct Entry {
    /// Hub arrival order across channels (merged replays keep it).
    pub gseq: u64,
    pub ch: &'static str,
    pub kind: &'static str,
    pub seq: u64,
    pub t_us: i64,
    pub arrived: Instant,
    pub body: Body,
    /// Reclassified as a spike by a later `aim.retract`.
    pub retracted: AtomicBool,
    /// The roles that receive the message.
    pub audience: Class,
}

impl Entry {
    /// The message that a client outside the audience gets in place of
    /// this one: no type and no data of the original.
    fn withheld(&self) -> Utf8Bytes {
        json_text(&json!({"type": WITHHELD, "ch": self.ch, "seq": self.seq,
            "t_us": self.t_us, "data": {}}))
    }

    fn wire_bytes(&self) -> usize {
        match &self.body {
            Body::Aim { .. } => crate::protocol::AIM_RECORD_BYTES,
            Body::Json(text) => text.len(),
            Body::Frame(bytes) => bytes.len(),
        }
    }

    /// The message as JSON (aim samples in the `aim_encoding: json` form).
    pub fn to_json(&self, spike_delay: bool) -> Value {
        match &self.body {
            Body::Json(text) => serde_json::from_str(text.as_str()).unwrap_or(Value::Null),
            Body::Frame(_) => Value::Null,
            Body::Aim { record, .. } => {
                let record = self.effective(*record, spike_delay);
                let coordinate = |v: f32| {
                    if v.is_finite() {
                        json!(f64::from(v))
                    } else {
                        Value::Null
                    }
                };
                let mut message = json!({"type": self.kind, "ch": self.ch, "seq": self.seq,
                    "t_us": self.t_us, "data": {"x_mm": coordinate(record.x_mm),
                    "y_mm": coordinate(record.y_mm), "flags": record.flags, "conf": record.conf,
                    "methods": record.methods}});
                if record.flags & flags::PROVISIONAL != 0 {
                    message["data"]["provisional"] = json!(true);
                }
                message
            }
        }
    }

    /// The record as the client must see it (FR-DET-009): a client without
    /// `spike_delay` gets a provisional sample with the `PROVISIONAL` flag.
    /// A `spike_delay` client gets a retracted sample without a position.
    pub fn effective(&self, record: AimRecord, spike_delay: bool) -> AimRecord {
        let record = AimRecord {
            flags: record.flags & !flags::PROVISIONAL,
            ..record
        };
        let provisional = matches!(
            self.body,
            Body::Aim {
                provisional: true,
                ..
            }
        );
        if spike_delay && self.retracted.load(Ordering::Relaxed) {
            record.retracted()
        } else if provisional && !spike_delay {
            AimRecord {
                flags: record.flags | flags::PROVISIONAL,
                ..record
            }
        } else {
            record
        }
    }
}

/// What a client socket task sends next.
pub enum Outgoing {
    Entry(Arc<Entry>),
    /// Control message (`welcome`, `gap`, `ack`, `snapshot`, `error`).
    Control(Utf8Bytes),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Gap {
    from_seq: u64,
    to_seq: u64,
    t_from_us: Option<i64>,
    t_to_us: Option<i64>,
    dropped: u64,
    reason: &'static str,
}

struct Ring {
    entries: VecDeque<Arc<Entry>>,
    bytes: usize,
    last_seq: u64,
}

impl Ring {
    fn new() -> Self {
        Self {
            entries: VecDeque::new(),
            bytes: 0,
            last_seq: 0,
        }
    }

    /// First sequence number still replayable (`buffer_from_seq`).
    fn buffer_from_seq(&self) -> u64 {
        self.entries
            .front()
            .map_or(self.last_seq + 1, |entry| entry.seq)
    }

    fn prune(&mut self, ch: &str, config: &HubConfig, now: Instant) {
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
struct Slot {
    subs: BTreeSet<String>,
    all: bool,
    spike_delay: bool,
    queue: VecDeque<Outgoing>,
    queue_bytes: usize,
    gaps: BTreeMap<&'static str, Vec<Gap>>,
    notify: Arc<Notify>,
    client_id: String,
    client_name: String,
    connected: Instant,
    sent: u64,
    dropped: u64,
    gaps_sent: u64,
    perf: Option<(Value, Instant)>,
    /// The paired client of the token of this socket (FR-NET-006).
    paired: Option<String>,
    /// True after a revoke: the socket sends what is queued and closes.
    revoked: bool,
    /// The role of the connection. It selects the messages (`audience`).
    role: Role,
}

impl Slot {
    fn subscribed(&self, ch: &str) -> bool {
        if !channel_exists_for(ch, self.role) {
            return false;
        }
        if ch == AIM_RETRACT {
            return self.subs.contains(ch) || (!self.spike_delay && self.subscribed(AIM));
        }
        (self.all && ch != PREVIEW) || self.subs.contains(ch)
    }

    fn add_gap(&mut self, ch: &'static str, gap: Gap) {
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

    fn purge_channel(&mut self, ch: &str) {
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

/// A subscription request (`subscribe`, or a `hello` resume entry).
#[derive(Clone, Debug, Default)]
pub struct Subscribe {
    pub ch: String,
    /// First wanted seq; `None` starts live.
    pub from_seq: Option<u64>,
    /// The epoch `from_seq` belongs to; another epoch is a gap.
    pub epoch: Option<String>,
    pub spike_delay: Option<bool>,
}

/// A client registration from `hello` (docs/17 §3.2).
pub struct Connect {
    pub client_id: String,
    pub client_name: String,
    pub want: Vec<String>,
    pub spike_delay: bool,
    /// Channels to resume, with the epoch the seqs belong to.
    pub resume: Option<(Option<String>, BTreeMap<String, u64>)>,
    /// Session snapshot to use when no `state` message was published yet.
    pub fallback_session: Option<Value>,
    /// The paired client of the token of the socket; `None` for the owner.
    pub paired: Option<String>,
    /// The role of the connection (docs/17 §2).
    pub role: Role,
}

#[derive(Default)]
struct Counters {
    ingested: u64,
    hub_lag_occurrences: u64,
    hub_lagged_events: u64,
    retract_unmatched: u64,
    dropped: u64,
    gaps: u64,
    connections: u64,
}

struct Inner {
    next_gseq: u64,
    rings: BTreeMap<&'static str, Ring>,
    latest: BTreeMap<(&'static str, &'static str), Arc<Entry>>,
    clients: BTreeMap<u64, Slot>,
    next_client: u64,
    held: Option<Arc<Entry>>,
    /// (station µs, station µs − session µs) of recent events.
    clock: VecDeque<(i64, i64)>,
    /// `session_id` of the last `state` event: a new id restarts the session clock.
    clock_session: Option<Value>,
    counters: Counters,
}

struct Shared {
    inner: Mutex<Inner>,
    config: HubConfig,
    /// The client queue bound; `network.client_queue_max_mb` changes it live.
    queue_limit: std::sync::atomic::AtomicUsize,
    epoch: String,
    started: Instant,
    stats: Arc<StationStats>,
}

/// Handle to the stream hub (cheap to clone).
#[derive(Clone)]
pub struct Hub(Arc<Shared>);

/// A registered client; unregisters on drop.
pub struct ClientHandle {
    hub: Hub,
    pub id: u64,
    notify: Arc<Notify>,
}

impl ClientHandle {
    /// Resolves when the client queue has something to send.
    pub async fn notified(&self) {
        self.notify.notified().await;
    }
}

impl Drop for ClientHandle {
    fn drop(&mut self) {
        self.hub.lock().clients.remove(&self.id);
    }
}

fn json_text(value: &Value) -> Utf8Bytes {
    Utf8Bytes::from(value.to_string())
}

impl Hub {
    pub fn new(config: HubConfig, stats: Arc<StationStats>) -> Self {
        Self(Arc::new(Shared {
            inner: Mutex::new(Inner {
                next_gseq: 0,
                rings: BTreeMap::new(),
                latest: BTreeMap::new(),
                clients: BTreeMap::new(),
                next_client: 0,
                held: None,
                clock: VecDeque::new(),
                clock_session: None,
                counters: Counters::default(),
            }),
            queue_limit: std::sync::atomic::AtomicUsize::new(config.client_queue_bytes),
            config,
            epoch: uuid::Uuid::now_v7().to_string(),
            started: Instant::now(),
            stats,
        }))
    }

    fn lock(&self) -> MutexGuard<'_, Inner> {
        // A panic while holding the lock leaves consistent-enough state
        // (every mutation is a single push/pop); keep streaming.
        self.0.inner.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Station run id; all sequence numbers restart when it changes.
    pub fn epoch(&self) -> &str {
        &self.0.epoch
    }

    pub fn config(&self) -> &HubConfig {
        &self.0.config
    }

    /// Sets the per-client queue bound (`network.client_queue_max_mb`, live).
    pub fn set_client_queue_bytes(&self, bytes: usize) {
        self.0
            .queue_limit
            .store(bytes.max(1), std::sync::atomic::Ordering::Relaxed);
    }

    /// The per-client queue bound in bytes.
    pub fn client_queue_bytes(&self) -> usize {
        self.0
            .queue_limit
            .load(std::sync::atomic::Ordering::Relaxed)
    }

    /// Station clock: µs since the hub started (monotonic).
    pub fn station_us(&self, at: Instant) -> i64 {
        i64::try_from(at.saturating_duration_since(self.0.started).as_micros()).unwrap_or(i64::MAX)
    }

    /// Consumes the producer broadcast; the hub's only input. After a
    /// defect, the next run goes on with the same receiver, so it loses only
    /// the event of the defect (NFR-REL-021).
    pub fn start_pump(&self, guard: &TaskGuard, events: broadcast::Receiver<ServerEvent>) {
        let hub = self.clone();
        let events = Arc::new(tokio::sync::Mutex::new(events));
        guard.run("live stream", move || hub.clone().pump(Arc::clone(&events)));
    }

    async fn pump(self, events: Arc<tokio::sync::Mutex<broadcast::Receiver<ServerEvent>>>) {
        let mut events = events.lock().await;
        let mut tick = tokio::time::interval(Duration::from_millis(25));
        tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
        loop {
            tokio::select! {
                event = events.recv() => match event {
                    Ok(event) => self.ingest(event, Instant::now()),
                    Err(broadcast::error::RecvError::Lagged(count)) => self.lagged(count),
                    Err(broadcast::error::RecvError::Closed) => break,
                },
                _ = tick.tick() => self.tick(Instant::now()),
            }
        }
    }

    /// Sequences one producer event and fans it out.
    pub fn ingest(&self, event: ServerEvent, now: Instant) {
        let station_us = self.station_us(now);
        let record = (event.kind == "aim" && event.ch == AIM)
            .then(|| AimRecord::from_event(event.t_us, &event.data))
            .flatten();
        // The text of a JSON message, made before the lock. A `state` message
        // comes as text (FR-NET-011, design D2): keep it. An aim sample needs
        // no text: clients get it as a binary record.
        let data_text: std::borrow::Cow<'_, str> = match event.text.as_deref() {
            _ if record.is_some() => "".into(),
            Some(text) => text.into(),
            None => event.data.to_string().into(),
        };
        let mut inner = self.lock();
        // The diagnostics show this counter to each role (FR-SEN-040).
        inner.counters.ingested += u64::from(channel_exists_for(event.ch, Role::Viewer));
        // Only events stamped with the current session time estimate the
        // clock: `signal.cue` is sent ahead of its `t_us`, and shot,
        // episode and timer events can carry an earlier time.
        // A new session starts its clock at 0: the offsets of the old session
        // must not stay in the minimum (FR-MOD-004).
        if event.ch == "state" {
            let session = event
                .session_id
                .as_ref()
                .or_else(|| event.data.get("session_id"));
            if let Some(session) = session {
                if inner.clock_session.as_ref() != Some(session) {
                    inner.clock.clear();
                    inner.clock_session = Some(session.clone());
                }
            }
        }
        if event.t_us > 0 && (event.ch == AIM || event.ch == "state") {
            inner.clock.push_back((station_us, station_us - event.t_us));
            while inner.clock.len() > 512
                || inner
                    .clock
                    .front()
                    .is_some_and(|(at, _)| station_us - at > CLOCK_WINDOW_US)
            {
                inner.clock.pop_front();
            }
        }
        if event.kind == AIM_RETRACT {
            self.retract(&mut inner, &event, now);
            return;
        }
        if event.ch == AIM {
            self.release_held(&mut inner);
        }
        if event.kind == AIM_CONFIRM {
            return;
        }
        let ch = event.ch;
        let ring = inner.rings.entry(ch).or_insert_with(Ring::new);
        ring.last_seq += 1;
        let seq = ring.last_seq;
        let provisional = event.data.get("provisional").and_then(Value::as_bool) == Some(true);
        let body = match record {
            _ if event.frame.is_some() => {
                let mut bytes = event.frame.as_deref().unwrap_or_default().to_vec();
                crate::protocol::set_sensor_seq(&mut bytes, seq);
                Body::Frame(bytes.into())
            }
            Some(record) => Body::Aim {
                record,
                episode: crate::protocol::episode_bytes(&event.data),
                provisional,
                producer_seq: event.seq,
            },
            None => Body::Json(Utf8Bytes::from(format!(
                r#"{{"type":{},"ch":{},"seq":{seq},"t_us":{},"data":{data_text}}}"#,
                Value::from(event.kind),
                Value::from(ch),
                event.t_us
            ))),
        };
        self.append(
            &mut inner,
            ch,
            event.kind,
            seq,
            event.t_us,
            body,
            event.audience,
            now,
        );
    }

    #[allow(clippy::too_many_arguments)]
    fn append(
        &self,
        inner: &mut Inner,
        ch: &'static str,
        kind: &'static str,
        seq: u64,
        t_us: i64,
        body: Body,
        audience: Class,
        now: Instant,
    ) -> Arc<Entry> {
        inner.next_gseq += 1;
        let hold = matches!(
            body,
            Body::Aim {
                provisional: true,
                ..
            }
        );
        let entry = Arc::new(Entry {
            gseq: inner.next_gseq,
            ch,
            kind,
            seq,
            t_us,
            arrived: now,
            body,
            retracted: AtomicBool::new(false),
            audience,
        });
        let config = &self.0.config;
        let ring = inner.rings.entry(ch).or_insert_with(Ring::new);
        ring.last_seq = ring.last_seq.max(seq);
        ring.bytes += entry.wire_bytes();
        ring.entries.push_back(Arc::clone(&entry));
        ring.prune(ch, config, now);
        // Each role gets the snapshot, so it has only messages for all.
        if SNAPSHOT_CHANNELS.contains(&ch)
            && !SNAPSHOT_EXCLUDED_KINDS.contains(&kind)
            && audience == Class::Public
        {
            inner.latest.insert((ch, kind), Arc::clone(&entry));
        }
        let Inner {
            clients, counters, ..
        } = &mut *inner;
        for slot in clients.values_mut() {
            if slot.subscribed(ch) && !(hold && slot.spike_delay) {
                self.push(slot, counters, Outgoing::Entry(Arc::clone(&entry)));
            }
        }
        if hold {
            inner.held = Some(Arc::clone(&entry));
        }
        entry
    }

    /// `aim.retract` from a producer: `data.seq` (producer seq) or
    /// `data.t_us` names the sample (FR-DET-009, docs/08 §6.2).
    fn retract(&self, inner: &mut Inner, event: &ServerEvent, now: Instant) {
        let producer_seq = event.data.get("seq").and_then(Value::as_u64);
        let t_us = event
            .data
            .get("t_us")
            .and_then(Value::as_i64)
            .unwrap_or(event.t_us);
        let found = inner.rings.get(AIM).and_then(|ring| {
            ring.entries
                .iter()
                .rev()
                .take(RETRACT_SEARCH)
                .find(|entry| match &entry.body {
                    Body::Aim {
                        producer_seq: p, ..
                    } => producer_seq.map_or(entry.t_us == t_us, |wanted| *p == wanted),
                    Body::Json(_) | Body::Frame(_) => false,
                })
                .cloned()
        });
        let Some(target) = found else {
            inner.counters.retract_unmatched += 1;
            tracing::warn!(?producer_seq, t_us, "aim.retract names no buffered sample");
            return;
        };
        target.retracted.store(true, Ordering::Relaxed);
        let ring = inner.rings.entry(AIM_RETRACT).or_insert_with(Ring::new);
        ring.last_seq += 1;
        let seq = ring.last_seq;
        let text = json_text(&json!({"type": AIM_RETRACT, "ch": AIM_RETRACT, "seq": seq,
            "t_us": target.t_us, "data": {"seq": target.seq, "t_us": target.t_us}}));
        self.append(
            inner,
            AIM_RETRACT,
            AIM_RETRACT,
            seq,
            target.t_us,
            Body::Json(text),
            Class::Public,
            now,
        );
        if inner
            .held
            .as_ref()
            .is_some_and(|held| Arc::ptr_eq(held, &target))
        {
            self.release_held(inner);
        }
    }

    /// Sends the held provisional sample to `spike_delay` clients.
    fn release_held(&self, inner: &mut Inner) {
        let Some(entry) = inner.held.take() else {
            return;
        };
        let Inner {
            clients, counters, ..
        } = &mut *inner;
        for slot in clients.values_mut() {
            if slot.spike_delay && slot.subscribed(AIM) {
                self.push(slot, counters, Outgoing::Entry(Arc::clone(&entry)));
            }
        }
    }

    /// Periodic work: release an overdue held sample, expire old aim.
    pub fn tick(&self, now: Instant) {
        let mut inner = self.lock();
        if inner.held.as_ref().is_some_and(|held| {
            now.saturating_duration_since(held.arrived) >= self.0.config.spike_hold
        }) {
            self.release_held(&mut inner);
        }
        if let Some(ring) = inner.rings.get_mut(AIM) {
            ring.prune(AIM, &self.0.config, now);
        }
    }

    /// The hub fell behind the producer broadcast and lost `count` events
    /// whose channels are unknown: every channel reserves one sequence
    /// number for the loss and every subscriber gets an explicit gap (A6).
    pub fn lagged(&self, count: u64) {
        let mut inner = self.lock();
        inner.counters.hub_lag_occurrences += 1;
        inner.counters.hub_lagged_events += count;
        tracing::warn!(count, "stream hub lagged behind the producer broadcast");
        let Inner {
            rings,
            clients,
            counters,
            ..
        } = &mut *inner;
        for (ch, ring) in rings.iter_mut() {
            ring.last_seq += 1;
            let gap = Gap {
                from_seq: ring.last_seq,
                to_seq: ring.last_seq,
                t_from_us: ring.entries.back().map(|entry| entry.t_us),
                t_to_us: None,
                dropped: count,
                reason: "hub_lagged",
            };
            for slot in clients.values_mut() {
                if slot.subscribed(ch) {
                    counters.gaps += 1;
                    slot.add_gap(ch, gap);
                }
            }
        }
    }

    /// Enqueues one message for a client, dropping its oldest queued
    /// entries past the byte bound (preview first) with a recorded gap.
    fn push(&self, slot: &mut Slot, counters: &mut Counters, item: Outgoing) {
        slot.queue_bytes += match &item {
            Outgoing::Entry(entry) => entry.wire_bytes(),
            Outgoing::Control(text) => text.len(),
        };
        slot.queue.push_back(item);
        let mut dropped = 0;
        while slot.queue_bytes > self.client_queue_bytes() {
            let entry_at = |preview: bool| {
                slot.queue.iter().position(|item| {
                    matches!(item, Outgoing::Entry(entry) if !preview || entry.ch == PREVIEW)
                })
            };
            let Some(victim) = entry_at(true).or_else(|| entry_at(false)) else {
                break;
            };
            let Some(Outgoing::Entry(entry)) = slot.queue.remove(victim) else {
                break;
            };
            slot.queue_bytes = slot.queue_bytes.saturating_sub(entry.wire_bytes());
            slot.dropped += 1;
            dropped += 1;
            slot.add_gap(
                entry.ch,
                Gap {
                    from_seq: entry.seq,
                    to_seq: entry.seq,
                    t_from_us: Some(entry.t_us),
                    t_to_us: Some(entry.t_us),
                    dropped: 1,
                    reason: "slow_client",
                },
            );
        }
        if dropped > 0 {
            counters.dropped += dropped;
            self.0.stats.lagged(dropped);
        }
        slot.notify.notify_one();
    }

    fn gap_message(&self, ch: &str, gap: &Gap) -> Utf8Bytes {
        json_text(&json!({"type": "gap", "ch": ch, "data": {
            "epoch": self.0.epoch, "from_seq": gap.from_seq, "to_seq": gap.to_seq,
            "t_from_us": gap.t_from_us, "t_to_us": gap.t_to_us,
            "reason": gap.reason, "dropped": gap.dropped}}))
    }

    /// Whether a `state` message was published (else `hello` needs a
    /// fallback session snapshot).
    pub fn has_session_state(&self) -> bool {
        self.lock().latest.contains_key(&("state", "state"))
    }

    /// The latest `state` message, if any. The status tray reads the
    /// session status from it (NFR-INST-002).
    pub fn latest_session_state(&self) -> Option<Arc<Entry>> {
        self.lock().latest.get(&("state", "state")).cloned()
    }

    /// The `snapshot` document (docs/17 §3.4): the latest message of every
    /// type on the `state` and `episode` channels, consistent with the
    /// stream position at which it is enqueued.
    fn snapshot_locked(inner: &Inner, fallback: Option<Value>) -> Value {
        let mut latest: Vec<&Arc<Entry>> = inner.latest.values().collect();
        latest.sort_by_key(|entry| entry.gseq);
        let mut messages: Vec<Value> = latest.iter().map(|entry| entry.to_json(true)).collect();
        let mut session = inner
            .latest
            .get(&("state", "state"))
            .map(|entry| entry.to_json(true)["data"].clone());
        if session.is_none() {
            if let Some(fallback) = fallback {
                let seq = inner.rings.get("state").map_or(0, |ring| ring.last_seq);
                // `now_us` is the session clock of every `t_us` (A7).
                let t_us = fallback
                    .get("now_us")
                    .or_else(|| fallback.get("elapsed_us"))
                    .and_then(Value::as_i64)
                    .unwrap_or(0);
                messages.insert(0, json!({"type": "state", "ch": "state", "seq": seq, "t_us": t_us, "data": fallback}));
                session = Some(fallback);
            }
        }
        json!({"session": session, "messages": messages})
    }

    /// The channel table for `role`.
    fn channels_locked(inner: &Inner, role: Role) -> Value {
        let channels: serde_json::Map<String, Value> = inner
            .rings
            .iter()
            .filter(|(ch, _)| channel_exists_for(ch, role))
            .map(|(ch, ring)| {
                (
                    (*ch).to_owned(),
                    json!({"last_seq": ring.last_seq, "buffer_from_seq": ring.buffer_from_seq()}),
                )
            })
            .collect();
        Value::Object(channels)
    }
}

#[path = "hub_aim_range.rs"]
mod aim_range;
pub use aim_range::AimRangeGone;
#[path = "hub_clients.rs"]
mod clients;

#[cfg(test)]
#[path = "hub_sensor_tests.rs"]
mod sensor_tests;
#[cfg(test)]
#[path = "hub_tests.rs"]
mod tests;
