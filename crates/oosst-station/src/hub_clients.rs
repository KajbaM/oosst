//! Client side of the stream hub: registration, replay, subscriptions,
//! queue drain and diagnostics (FR-NET-002, FR-NET-005). The pump side is
//! in `hub.rs`.

use super::*;

impl Hub {
    /// Registers a client. `welcome` builds the welcome text from the
    /// channel table and snapshot; it is queued first, followed by any
    /// resume replay (merged across channels in hub order) and then live
    /// messages — all decided atomically against the stream.
    pub fn connect(
        &self,
        request: Connect,
        welcome: impl FnOnce(Value, Value) -> String,
    ) -> ClientHandle {
        let notify = Arc::new(Notify::new());
        let mut inner = self.lock();
        inner.next_client += 1;
        inner.counters.connections += 1;
        let id = inner.next_client;
        let mut slot = Slot {
            subs: BTreeSet::new(),
            all: false,
            spike_delay: request.spike_delay,
            queue: VecDeque::new(),
            queue_bytes: 0,
            gaps: BTreeMap::new(),
            notify: Arc::clone(&notify),
            client_id: request.client_id,
            client_name: request.client_name,
            connected: Instant::now(),
            sent: 0,
            dropped: 0,
            gaps_sent: 0,
            perf: None,
            paired: request.paired,
            revoked: false,
            role: request.role,
        };
        for ch in request.want {
            if ch == ALL {
                slot.all = true;
            } else {
                slot.subs.insert(ch);
            }
        }
        let text = welcome(
            Self::channels_locked(&inner, request.role),
            Self::snapshot_locked(&inner, request.fallback_session),
        );
        let Inner { counters, .. } = &mut *inner;
        self.push(
            &mut slot,
            counters,
            Outgoing::Control(Utf8Bytes::from(text)),
        );
        if let Some((epoch, from)) = request.resume {
            let subscriptions: Vec<Subscribe> = from
                .into_iter()
                .map(|(ch, from_seq)| Subscribe {
                    ch,
                    from_seq: Some(from_seq),
                    epoch: epoch.clone(),
                    spike_delay: None,
                })
                .collect();
            self.replay(&mut inner, &mut slot, &subscriptions);
        }
        inner.clients.insert(id, slot);
        ClientHandle {
            hub: self.clone(),
            id,
            notify,
        }
    }

    /// Queues the replay of `subscriptions` (channels the slot receives),
    /// merged in hub arrival order, with a `gap` before each channel whose
    /// `from_seq` expired, belongs to another epoch or hits a lost seq.
    /// Returns the number of replayed messages.
    fn replay(&self, inner: &mut Inner, slot: &mut Slot, subscriptions: &[Subscribe]) -> usize {
        // (gseq, order, item): a gap sorts before the entry that follows it.
        let mut items: Vec<(u64, u8, Outgoing)> = Vec::new();
        for sub in subscriptions {
            let Some(from) = sub.from_seq else { continue };
            let Some((&ch, ring)) = inner.rings.get_key_value(sub.ch.as_str()) else {
                continue;
            };
            if !slot.subscribed(ch) {
                continue;
            }
            if sub.epoch.as_deref() != Some(self.0.epoch.as_str()) {
                let gap = json_text(&json!({"type": "gap", "ch": ch, "data": {
                    "epoch": self.0.epoch, "from_seq": from, "to_seq": null,
                    "t_from_us": null, "t_to_us": null, "reason": "epoch", "dropped": null}}));
                items.push((0, 0, Outgoing::Control(gap)));
                continue;
            }
            let mut expected = from.max(1);
            let held = inner.held.as_ref();
            for entry in ring.entries.iter().filter(|entry| entry.seq >= from) {
                if slot.spike_delay && held.is_some_and(|held| Arc::ptr_eq(held, entry)) {
                    continue; // released to this client with the next frame
                }
                if entry.seq > expected {
                    let gap = Gap {
                        from_seq: expected,
                        to_seq: entry.seq - 1,
                        t_from_us: None,
                        t_to_us: Some(entry.t_us),
                        dropped: entry.seq - expected,
                        reason: if expected < ring.buffer_from_seq() {
                            "expired"
                        } else {
                            "hub_lagged"
                        },
                    };
                    items.push((entry.gseq, 0, Outgoing::Control(self.gap_message(ch, &gap))));
                }
                expected = entry.seq + 1;
                items.push((entry.gseq, 1, Outgoing::Entry(Arc::clone(entry))));
            }
            if expected <= ring.last_seq
                && ring.entries.back().is_none_or(|last| last.seq < expected)
            {
                // Everything from `from` on is gone (or lost): explicit gap.
                let gap = Gap {
                    from_seq: expected,
                    to_seq: ring.last_seq,
                    t_from_us: None,
                    t_to_us: None,
                    dropped: ring.last_seq + 1 - expected,
                    reason: if expected < ring.buffer_from_seq() {
                        "expired"
                    } else {
                        "hub_lagged"
                    },
                };
                items.push((u64::MAX, 0, Outgoing::Control(self.gap_message(ch, &gap))));
            }
        }
        items.sort_by_key(|(gseq, order, _)| (*gseq, *order));
        let replayed = items
            .iter()
            .filter(|(_, _, item)| matches!(item, Outgoing::Entry(_)))
            .count();
        let gaps = items.len() - replayed;
        inner.counters.gaps += gaps as u64;
        for (_, _, item) in items {
            self.push(slot, &mut inner.counters, item);
        }
        replayed
    }

    /// The number of channels of the client without `ch`.
    pub fn other_subscriptions(&self, client: &ClientHandle, ch: &str) -> usize {
        let inner = self.lock();
        inner.clients.get(&client.id).map_or(0, |slot| {
            slot.subs.len() - usize::from(slot.subs.contains(ch))
        })
    }

    /// `subscribe` (docs/17 §3.3). With `from_seq`, queued messages of the
    /// channel are discarded and the channel is replayed from there.
    pub fn subscribe(&self, client: &ClientHandle, sub: &Subscribe) -> Value {
        let mut inner = self.lock();
        let Some(mut slot) = inner.clients.remove(&client.id) else {
            return Value::Null;
        };
        if sub.ch == AIM {
            if let Some(spike_delay) = sub.spike_delay {
                slot.spike_delay = spike_delay;
            }
        }
        if sub.ch == ALL {
            slot.all = true;
        } else {
            slot.subs.insert(sub.ch.clone());
        }
        let mut replayed = 0;
        if sub.from_seq.is_some() && sub.ch != ALL {
            slot.purge_channel(&sub.ch);
            replayed = self.replay(&mut inner, &mut slot, std::slice::from_ref(sub));
        }
        let ring = inner.rings.get(sub.ch.as_str());
        let result = json!({"ch": sub.ch, "replayed": replayed, "spike_delay": slot.spike_delay,
            "last_seq": ring.map_or(0, |ring| ring.last_seq),
            "buffer_from_seq": ring.map_or(1, Ring::buffer_from_seq)});
        inner.clients.insert(client.id, slot);
        result
    }

    /// `unsubscribe`: stops a channel and discards its queued messages.
    pub fn unsubscribe(&self, client: &ClientHandle, ch: &str) {
        let mut inner = self.lock();
        if let Some(slot) = inner.clients.get_mut(&client.id) {
            if ch == ALL {
                slot.all = false;
            }
            slot.subs.remove(ch);
            if !slot.subscribed(ch) {
                slot.purge_channel(ch);
            }
        }
    }

    /// Queues a control message (`ack`, `snapshot`, `error`) in stream order.
    pub fn push_control(&self, client: &ClientHandle, text: String) {
        let mut inner = self.lock();
        let Inner {
            clients, counters, ..
        } = &mut *inner;
        if let Some(slot) = clients.get_mut(&client.id) {
            self.push(slot, counters, Outgoing::Control(Utf8Bytes::from(text)));
        }
    }

    /// Queues the current snapshot as a `snapshot` reply (`snapshot.get`).
    pub fn push_snapshot(&self, client: &ClientHandle, id: Option<Value>) {
        let mut inner = self.lock();
        let snapshot = Self::snapshot_locked(&inner, None);
        let role = inner.clients.get(&client.id).map(|slot| slot.role);
        let channels = Self::channels_locked(&inner, role.unwrap_or(Role::Viewer));
        let text = json_text(&json!({"type": "snapshot", "id": id, "data": {
            "epoch": self.0.epoch, "channels": channels, "snapshot": snapshot}}));
        let Inner {
            clients, counters, ..
        } = &mut *inner;
        if let Some(slot) = clients.get_mut(&client.id) {
            self.push(slot, counters, Outgoing::Control(text));
        }
    }

    /// Takes everything queued for the client, with pending gaps placed
    /// before the next message of their channel. Returns the client's
    /// `spike_delay` option for encoding.
    pub fn drain(&self, client: &ClientHandle) -> (Vec<Outgoing>, bool) {
        let mut inner = self.lock();
        let Inner {
            clients, counters, ..
        } = &mut *inner;
        let Some(slot) = clients.get_mut(&client.id) else {
            return (Vec::new(), true);
        };
        let queue = std::mem::take(&mut slot.queue);
        slot.queue_bytes = 0;
        let mut out = Vec::with_capacity(queue.len() + slot.gaps.len());
        for item in queue {
            if let Outgoing::Entry(entry) = &item {
                if let Some(gaps) = slot.gaps.get_mut(entry.ch) {
                    let ready = gaps.iter().take_while(|gap| gap.to_seq < entry.seq).count();
                    for gap in gaps.drain(..ready) {
                        out.push(Outgoing::Control(self.gap_message(entry.ch, &gap)));
                        slot.gaps_sent += 1;
                        counters.gaps += 1;
                    }
                }
                slot.sent += 1;
                // The single exit point of a queue: the audience applies
                // to live messages and to replays (FR-NET-003).
                if !entry.audience.allows(Some(slot.role)) {
                    out.push(Outgoing::Control(entry.withheld()));
                    continue;
                }
            }
            out.push(item);
        }
        for (ch, gaps) in std::mem::take(&mut slot.gaps) {
            for gap in gaps {
                out.push(Outgoing::Control(self.gap_message(ch, &gap)));
                slot.gaps_sent += 1;
                counters.gaps += 1;
            }
        }
        (out, slot.spike_delay)
    }

    /// Revokes the sockets of the paired client `client_id` (FR-NET-006).
    /// Each one drops its queue, gets `error` `revoked` and no other
    /// message, and closes. Returns the number of sockets.
    pub fn revoke(&self, client_id: &str) -> usize {
        let text = Utf8Bytes::from(
            json!({"type": "error", "id": null, "data": {"code": "revoked",
                "message": "the owner revoked this client"}})
            .to_string(),
        );
        let mut inner = self.lock();
        let Inner {
            clients, counters, ..
        } = &mut *inner;
        let mut count = 0;
        for slot in clients.values_mut() {
            if slot.revoked || slot.paired.as_deref() != Some(client_id) {
                continue;
            }
            slot.revoked = true;
            slot.subs.clear();
            slot.all = false;
            slot.queue.clear();
            slot.queue_bytes = 0;
            slot.gaps.clear();
            self.push(slot, counters, Outgoing::Control(text.clone()));
            slot.notify.notify_one();
            count += 1;
        }
        count
    }

    /// True after [`Hub::revoke`] of the client of this socket.
    pub fn is_revoked(&self, client: &ClientHandle) -> bool {
        self.lock()
            .clients
            .get(&client.id)
            .is_none_or(|slot| slot.revoked)
    }

    /// The `client_name` of the `hello` of this socket (FR-COACH-005).
    pub fn client_name(&self, client: &ClientHandle) -> String {
        self.lock()
            .clients
            .get(&client.id)
            .map(|slot| slot.client_name.clone())
            .unwrap_or_default()
    }

    /// The number of open sockets of each paired client.
    pub fn paired_sockets(&self) -> BTreeMap<String, usize> {
        let mut sockets = BTreeMap::new();
        for slot in self.lock().clients.values() {
            if let (Some(id), false) = (&slot.paired, slot.revoked) {
                *sockets.entry(id.clone()).or_insert(0) += 1;
            }
        }
        sockets
    }

    /// Stores a client's `client.perf` report (FR-NET-005).
    pub fn record_perf(&self, client: &ClientHandle, perf: Value) {
        if let Some(slot) = self.lock().clients.get_mut(&client.id) {
            slot.perf = Some((perf, Instant::now()));
        }
    }

    /// Estimated station-clock µs at session time 0 (station − session),
    /// the minimum of (hub arrival − event `t_us`) over the last 2 s: the
    /// event with the least pipeline delay bounds the offset. `None`
    /// before any timed event.
    pub fn session_offset_us(&self) -> Option<i64> {
        self.lock().clock.iter().map(|(_, offset)| *offset).min()
    }

    /// The session time of this moment, for a message that no session makes.
    pub fn session_now_us(&self) -> i64 {
        self.session_offset_us()
            .map_or(0, |offset| self.station_us(Instant::now()) - offset)
    }

    /// Hub counters, rings and per-client state for `/api/v1/diagnostics`.
    /// A physiological channel is not in it (FR-SEN-040).
    pub fn diagnostics(&self) -> Value {
        let inner = self.lock();
        let now = Instant::now();
        let channels: serde_json::Map<String, Value> = inner
            .rings
            .iter()
            .filter(|(ch, _)| channel_exists_for(ch, Role::Viewer))
            .map(|(ch, ring)| {
                (
                    (*ch).to_owned(),
                    json!({"last_seq": ring.last_seq, "buffer_from_seq": ring.buffer_from_seq(),
                    "entries": ring.entries.len(), "bytes": ring.bytes}),
                )
            })
            .collect();
        let clients: Vec<Value> = inner
            .clients
            .values()
            .map(|slot| {
                json!({"client_id": slot.client_id, "client_name": slot.client_name,
                    "connected_s": now.saturating_duration_since(slot.connected).as_secs_f64(),
                    "subscriptions": slot.subs, "all_channels": slot.all, "spike_delay": slot.spike_delay,
                    "queued": slot.queue.len(), "queue_bytes": slot.queue_bytes,
                    "sent": slot.sent, "dropped": slot.dropped, "gaps": slot.gaps_sent,
                    "perf": slot.perf.as_ref().map(|(perf, _)| perf),
                    "perf_age_s": slot.perf.as_ref().map(|(_, at)| now.saturating_duration_since(*at).as_secs_f64())})
            })
            .collect();
        let c = &inner.counters;
        json!({"epoch": self.0.epoch, "ingested": c.ingested,
            "hub_lag_occurrences": c.hub_lag_occurrences, "hub_lagged_events": c.hub_lagged_events,
            "retract_unmatched": c.retract_unmatched, "dropped_events": c.dropped, "gaps": c.gaps,
            "connections": c.connections, "held_provisional": inner.held.is_some(),
            "client_queue_bytes": self.client_queue_bytes(),
            "channels": channels, "clients": clients})
    }
}
