import { useCallback, useEffect, useState } from 'react';
import { requestJson } from './api';
import { t } from './i18n';
import type { Snapshot, SoundEvent } from './types';

/**
 * The sound event log of the current session (FR-SHOT-010, FR-COACH-006,
 * docs/17 §3.9).
 *
 * A `state` message has the last 20 decisions without their envelopes
 * (FR-NET-011). The log keeps the older events of the same session, up to
 * 200.
 * The `sound` message of a decision and each later `sound.updated` message
 * have the full event with the envelope. The station sends all messages
 * in order, so the latest value of an event is correct. An envelope stays
 * on its event until a message gives a new envelope.
 *
 * An event from before the page load or a reconnection has no message. Its
 * envelope comes from the stored row of the live session
 * (`GET /api/v1/sessions/{id}/sound-events`, docs/17 §4.4). The stored row
 * `number` is the live event `id` (docs/16 §4.3), and `detail.t_us` is the
 * live `t_us`.
 */

/** The envelope window of an audio decision: 500 Hz, linear full scale × 65535. */
export interface SoundEnvelope {
  rate_hz: number;
  t0_us: number | null;
  values: (number | null)[];
}

export interface SoundLogEvent extends Omit<
  SoundEvent,
  'similarity' | 'similarity_dry' | 'similarity_live' | 'fire_kind'
> {
  decision: 'accepted' | 'rejected';
  level_dbfs: number | null;
  similarity: number | null;
  /** The fire kind label (FR-SHOT-015); `null` for a candidate without a label. */
  fire_kind: 'dry' | 'live' | null;
  similarity_dry: number | null;
  similarity_live: number | null;
  envelope: SoundEnvelope | null;
}

/**
 * The similarity cell of the sound log (FR-SHOT-005): the similarity to
 * each taught fire kind, else the one fingerprint similarity of an older
 * session, else "--".
 */
export function similarityText(
  event: Pick<SoundLogEvent, 'similarity' | 'similarity_dry' | 'similarity_live'>,
): string {
  const parts: string[] = [];
  if (event.similarity_live !== null)
    parts.push(t('coach.sound.similarityLive', { similarity: event.similarity_live.toFixed(2) }));
  if (event.similarity_dry !== null)
    parts.push(t('coach.sound.similarityDry', { similarity: event.similarity_dry.toFixed(2) }));
  if (parts.length > 0) return parts.join(' · ');
  return event.similarity === null ? t('coach.sound.none') : event.similarity.toFixed(2);
}

/** The fire kind cell of the sound log (FR-SHOT-015). */
export function fireKindText(event: Pick<SoundLogEvent, 'fire_kind'>): string {
  return event.fire_kind === null ? t('coach.sound.none') : t(`audioTeach.kind.${event.fire_kind}`);
}

/** The stored envelopes of one session, by live event id. */
export interface StoredEnvelopes {
  sessionId: string | null;
  byId: ReadonlyMap<number, { t_us: number; envelope: SoundEnvelope }>;
}

export interface SoundLog {
  sessionId: string | null;
  /** Newest first. */
  events: SoundLogEvent[];
  stored: StoredEnvelopes;
}

export type SoundLogUpdate =
  | { snapshot: Pick<Snapshot, 'session_id' | 'sound_events'> }
  | { message: unknown }
  | { stored: { sessionId: string; rows: unknown } };

export const EMPTY_SOUND_LOG: SoundLog = {
  sessionId: null,
  events: [],
  stored: { sessionId: null, byId: new Map() },
};

/** The log keeps the last 200 decisions of the session (docs/17 §4.4). */
const LOG_LIMIT = 200;

function isRecord(value: unknown): value is Record<string, unknown> {
  return typeof value === 'object' && value !== null && !Array.isArray(value);
}

const numberOrNull = (value: unknown): number | null =>
  typeof value === 'number' && Number.isFinite(value) ? value : null;

function parseEnvelope(value: unknown): SoundEnvelope | null {
  if (!isRecord(value) || !Array.isArray(value.values) || typeof value.rate_hz !== 'number') return null;
  return {
    rate_hz: value.rate_hz,
    t0_us: numberOrNull(value.t0_us),
    values: value.values.map(numberOrNull),
  };
}

/** The envelopes of the stored rows that have one. */
function parseStored(rows: unknown): StoredEnvelopes['byId'] {
  const byId = new Map<number, { t_us: number; envelope: SoundEnvelope }>();
  if (!Array.isArray(rows)) return byId;
  for (const row of rows) {
    if (!isRecord(row) || typeof row.number !== 'number') continue;
    const tUs = isRecord(row.detail) ? numberOrNull(row.detail.t_us) : null;
    const envelope = isRecord(row.features) ? parseEnvelope(row.features.envelope) : null;
    if (tUs !== null && envelope) byId.set(row.number, { t_us: tUs, envelope });
  }
  return byId;
}

/** The stored envelope of a live event of session `sessionId`, else null. */
function storedEnvelope(
  stored: StoredEnvelopes,
  sessionId: string | null,
  event: Pick<SoundEvent, 'id' | 't_us'>,
): SoundEnvelope | null {
  if (stored.sessionId !== sessionId) return null;
  const row = stored.byId.get(event.id);
  return row && row.t_us === event.t_us ? row.envelope : null;
}

/** A log event from a snapshot event. The level is `features.peak_db`. */
function fromSnapshot(event: SoundEvent, envelope: SoundEnvelope | null): SoundLogEvent {
  const features = isRecord(event.features) ? event.features : {};
  return {
    ...event,
    decision: event.accepted ? 'accepted' : 'rejected',
    level_dbfs: numberOrNull(features.peak_db),
    similarity: numberOrNull(event.similarity),
    fire_kind: event.fire_kind === 'dry' || event.fire_kind === 'live' ? event.fire_kind : null,
    similarity_dry: numberOrNull(event.similarity_dry),
    similarity_live: numberOrNull(event.similarity_live),
    envelope,
  };
}

/** A log event from the data of a `sound` or `sound.updated` message. */
function fromMessage(data: unknown): SoundLogEvent | null {
  if (!isRecord(data) || typeof data.id !== 'number' || typeof data.t_us !== 'number') return null;
  if (typeof data.accepted !== 'boolean') return null;
  const event = data as unknown as SoundEvent;
  const decision =
    data.decision === 'accepted' || data.decision === 'rejected'
      ? data.decision
      : data.accepted
        ? 'accepted'
        : 'rejected';
  return {
    ...fromSnapshot(event, parseEnvelope(data.envelope)),
    decision,
    level_dbfs: numberOrNull(data.level_dbfs),
  };
}

const newestFirst = (a: SoundLogEvent, b: SoundLogEvent) => b.t_us - a.t_us || b.id - a.id;

/**
 * Applies a session state, a `sound` / `sound.updated` message or the
 * stored rows of the live session to the log. A state of another session
 * starts a new log. A state keeps the events of newer messages that it
 * does not have yet, and the older events of the same session that it
 * leaves out. An event without an envelope gets the stored one.
 */
export function mergeSoundLog(log: SoundLog, update: SoundLogUpdate): SoundLog {
  if ('stored' in update) {
    const stored = { sessionId: update.stored.sessionId, byId: parseStored(update.stored.rows) };
    const events = log.events.map((event) =>
      event.envelope ? event : { ...event, envelope: storedEnvelope(stored, log.sessionId, event) },
    );
    return { ...log, events, stored };
  }
  if ('snapshot' in update) {
    const { session_id: sessionId, sound_events: events = [] } = update.snapshot;
    const previous = sessionId === log.sessionId ? log.events : [];
    const known = new Map(previous.map((event) => [event.id, event]));
    const merged = events.map((event) => {
      const old = known.get(event.id);
      const kept = old && old.t_us === event.t_us ? old.envelope : null;
      return fromSnapshot(event, kept ?? storedEnvelope(log.stored, sessionId, event));
    });
    const ids = new Set(events.map((event) => event.id));
    const newest = events.reduce((max, event) => Math.max(max, event.id), -1);
    const oldest = events.reduce((min, event) => Math.min(min, event.id), Infinity);
    // Newer events from messages, and the older events of the same session
    // that a bounded state leaves out (FR-NET-011, `sound_events_offset`).
    const kept = previous.filter((event) => !ids.has(event.id) && (event.id > newest || event.id < oldest));
    const all = [...merged, ...kept].sort(newestFirst).slice(0, LOG_LIMIT);
    return { sessionId, events: all, stored: log.stored };
  }
  const event = fromMessage(update.message);
  if (!event) return log;
  const old = log.events.find((item) => item.id === event.id);
  const kept = old?.t_us === event.t_us ? old.envelope : null;
  const next = {
    ...event,
    envelope: event.envelope ?? kept ?? storedEnvelope(log.stored, log.sessionId, event),
  };
  const events = [next, ...log.events.filter((item) => item.id !== event.id)];
  return { ...log, events: events.sort(newestFirst).slice(0, LOG_LIMIT) };
}

/**
 * The waits before the second and the third read of the stored rows, ms.
 * The station stores the rows of the last second with its next periodic
 * save (`storage.stream_flush_ms`), so the first read after a page load or
 * a reconnection can miss the newest decisions (E2E-14).
 */
export const STORED_READ_DELAYS_MS: readonly number[] = [1500, 2500];

/**
 * The log of the current session. `receive` applies each state and sound
 * message. The hook reads the stored rows of session `sessionId` at the
 * start, for a new session and after each new connection (`connection`
 * changes), and two more times after `STORED_READ_DELAYS_MS`, so the older
 * events get their envelopes.
 */
export function useSoundLog(sessionId: string | null, connection: number) {
  const [log, setLog] = useState<SoundLog>(EMPTY_SOUND_LOG);
  const receive = useCallback(
    (update: SoundLogUpdate) => setLog((current) => mergeSoundLog(current, update)),
    [],
  );
  useEffect(() => {
    if (!sessionId || connection < 0) return;
    let active = true;
    let timer: ReturnType<typeof setTimeout> | undefined;
    const read = (next: number) => {
      requestJson<unknown>(`/api/v1/sessions/${encodeURIComponent(sessionId)}/sound-events`)
        .then((rows) => {
          if (active) receive({ stored: { sessionId, rows } });
        })
        // A new session has no stored rows yet. The live messages give the envelopes.
        .catch(() => {});
      const delay = STORED_READ_DELAYS_MS[next];
      if (delay !== undefined) timer = setTimeout(() => read(next + 1), delay);
    };
    read(0);
    return () => {
      active = false;
      clearTimeout(timer);
    };
  }, [sessionId, connection, receive]);
  return { log, receive };
}

export type SoundEventAction = 'promote' | 'reject' | 'restore';

/**
 * The manual override of a logged event (docs/09 §5.3): Promote a rejected
 * event with a position, Reject an accepted shot, or Restore the shot of a
 * `manual_reject` event. A promoted event has no action.
 */
export function soundEventAction(
  event: Pick<SoundEvent, 'accepted' | 'reason' | 'shot_id' | 'x_mm' | 'promoted'>,
): SoundEventAction | null {
  if (event.promoted) return null;
  if (event.reason === 'manual_reject') return event.shot_id === null ? null : 'restore';
  if (event.accepted) return event.shot_id === null ? null : 'reject';
  return event.x_mm === null ? null : 'promote';
}

/** The command and the arguments of an action (docs/17 §3.7). */
export function soundEventCommand(
  action: SoundEventAction,
  event: Pick<SoundEvent, 'id' | 'shot_id'>,
): { name: 'shot.promote' | 'shot.delete' | 'shot.restore'; args: Record<string, number> } {
  if (action === 'promote') return { name: 'shot.promote', args: { sound_event_id: event.id } };
  return {
    name: action === 'reject' ? 'shot.delete' : 'shot.restore',
    args: { shot_id: event.shot_id ?? -1 },
  };
}

/** The lowest level of the mini waveform, dBFS. */
export const WAVEFORM_FLOOR_DB = -60;

/**
 * The SVG path of an envelope in a `width` × `height` box. The level scale
 * is dBFS from `WAVEFORM_FLOOR_DB` (bottom) to 0 (top). A missing bin
 * breaks the line.
 */
export function envelopePath(values: readonly (number | null)[], width: number, height: number): string {
  const step = values.length > 1 ? width / (values.length - 1) : 0;
  const parts: string[] = [];
  let open = false;
  values.forEach((value, index) => {
    if (value === null) {
      open = false;
      return;
    }
    const db = value > 0 ? 20 * Math.log10(value / 65535) : WAVEFORM_FLOOR_DB;
    const level = Math.min(1, Math.max(0, 1 - db / WAVEFORM_FLOOR_DB));
    const x = (index * step).toFixed(1);
    const y = (height * (1 - level)).toFixed(1);
    parts.push(`${open ? 'L' : 'M'}${x} ${y}`);
    open = true;
  });
  return parts.join(' ');
}
