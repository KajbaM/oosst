import { useCallback, useState } from 'react';
import type { Snapshot, SoundEvent } from './types';

/**
 * The sound event log of the current session (FR-SHOT-010, FR-COACH-006,
 * docs/17 §3.9).
 *
 * The session state has the last 200 decisions without their envelopes.
 * The `sound` message of a decision and each later `sound.updated` message
 * have the full event with the envelope. The station sends all messages
 * in order, so the latest value of an event is correct. An envelope stays
 * on its event until a message gives a new envelope.
 */

/** The envelope window of an audio decision: 500 Hz, linear full scale × 65535. */
export interface SoundEnvelope {
  rate_hz: number;
  t0_us: number | null;
  values: (number | null)[];
}

export interface SoundLogEvent extends Omit<SoundEvent, 'similarity'> {
  decision: 'accepted' | 'rejected';
  level_dbfs: number | null;
  similarity: number | null;
  envelope: SoundEnvelope | null;
}

export interface SoundLog {
  sessionId: string | null;
  /** Newest first. */
  events: SoundLogEvent[];
}

export type SoundLogUpdate =
  { snapshot: Pick<Snapshot, 'session_id' | 'sound_events'> } | { message: unknown };

export const EMPTY_SOUND_LOG: SoundLog = { sessionId: null, events: [] };

/** The session state keeps the last 200 decisions (docs/17 §4.4). */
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

/** A log event from a snapshot event. The level is `features.peak_db`. */
function fromSnapshot(event: SoundEvent, envelope: SoundEnvelope | null): SoundLogEvent {
  const features = isRecord(event.features) ? event.features : {};
  return {
    ...event,
    decision: event.accepted ? 'accepted' : 'rejected',
    level_dbfs: numberOrNull(features.peak_db),
    similarity: numberOrNull(event.similarity),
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
 * Applies a session state or a `sound` / `sound.updated` message to the log.
 * A state of another session starts a new log. A state keeps the events of
 * newer messages that it does not have yet.
 */
export function mergeSoundLog(log: SoundLog, update: SoundLogUpdate): SoundLog {
  if ('snapshot' in update) {
    const { session_id: sessionId, sound_events: events = [] } = update.snapshot;
    const previous = sessionId === log.sessionId ? log.events : [];
    const known = new Map(previous.map((event) => [event.id, event]));
    const merged = events.map((event) => {
      const old = known.get(event.id);
      return fromSnapshot(event, old && old.t_us === event.t_us ? old.envelope : null);
    });
    const ids = new Set(events.map((event) => event.id));
    const newest = events.reduce((max, event) => Math.max(max, event.id), -1);
    const ahead = previous.filter((event) => !ids.has(event.id) && event.id > newest);
    return { sessionId, events: [...merged, ...ahead].sort(newestFirst).slice(0, LOG_LIMIT) };
  }
  const event = fromMessage(update.message);
  if (!event) return log;
  const old = log.events.find((item) => item.id === event.id);
  const next = { ...event, envelope: event.envelope ?? (old?.t_us === event.t_us ? old.envelope : null) };
  const events = [next, ...log.events.filter((item) => item.id !== event.id)];
  return { ...log, events: events.sort(newestFirst).slice(0, LOG_LIMIT) };
}

/** The log of the current session. `receive` applies each state and sound message. */
export function useSoundLog() {
  const [log, setLog] = useState<SoundLog>(EMPTY_SOUND_LOG);
  const receive = useCallback(
    (update: SoundLogUpdate) => setLog((current) => mergeSoundLog(current, update)),
    [],
  );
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
