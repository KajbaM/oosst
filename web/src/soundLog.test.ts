import { describe, expect, it } from 'vitest';
import {
  EMPTY_SOUND_LOG,
  envelopePath,
  fireKindText,
  mergeSoundLog,
  similarityText,
  soundEventAction,
  soundEventCommand,
  type SoundLog,
} from './soundLog';
import type { SoundEvent } from './types';

const event = (
  id: number,
  accepted: boolean,
  reason: string | null,
  extra: Partial<SoundEvent> = {},
): SoundEvent => ({
  id,
  t_us: 1_000_000 * (id + 1),
  source: 'audio',
  accepted,
  reason,
  message: reason ?? 'accepted',
  shot_id: accepted ? id : null,
  x_mm: 1,
  y_mm: 2,
  features: { peak_db: -12.5 },
  ...extra,
});

const envelope = (peak: number) => ({ rate_hz: 500, t0_us: 0, values: [100, null, peak] });
const message = (base: SoundEvent, data: object) => ({
  message: {
    ...base,
    decision: base.accepted ? 'accepted' : 'rejected',
    level_dbfs: -12.5,
    similarity: null,
    ...data,
  },
});
const ids = (log: SoundLog) => log.events.map((item) => item.id);

describe('FR-COACH-006 sound event log', () => {
  it('fr_coach_006_merge_sound_messages_with_the_state', () => {
    const first = event(0, true, null);
    const second = event(1, false, 'relative_level');
    let log = mergeSoundLog(EMPTY_SOUND_LOG, { snapshot: { session_id: 's1', sound_events: [first] } });
    expect(log.events[0]).toMatchObject({ id: 0, decision: 'accepted', level_dbfs: -12.5, envelope: null });
    // The held `sound` message gives the envelope of a known event.
    log = mergeSoundLog(log, message(first, { envelope: envelope(60000) }));
    expect(log.events[0].envelope?.values).toEqual([100, null, 60000]);
    // A message of a new event comes before the state that has it. The
    // state keeps it, and the newest event is first.
    log = mergeSoundLog(log, message(second, { envelope: envelope(3000), similarity: 0.4 }));
    log = mergeSoundLog(log, { snapshot: { session_id: 's1', sound_events: [first] } });
    expect(ids(log)).toEqual([1, 0]);
    expect(log.events[0]).toMatchObject({ decision: 'rejected', reason: 'relative_level', similarity: 0.4 });
    // A state keeps the envelopes. A later state changes the decision.
    const rejected = { ...first, accepted: false, reason: 'manual_reject' };
    log = mergeSoundLog(log, { snapshot: { session_id: 's1', sound_events: [rejected, second] } });
    expect(log.events[1]).toMatchObject({ id: 0, decision: 'rejected', reason: 'manual_reject' });
    expect(log.events.map((item) => item.envelope?.values[2])).toEqual([3000, 60000]);
    // `sound.updated` without an envelope keeps the envelope.
    log = mergeSoundLog(log, message(first, { envelope: null }));
    expect(log.events[1]).toMatchObject({ decision: 'accepted', reason: null });
    expect(log.events[1].envelope?.values[2]).toBe(60000);
    // A message that is not a sound event changes nothing.
    expect(mergeSoundLog(log, { message: { id: 'x' } })).toBe(log);
    // The state of another session starts a new log.
    log = mergeSoundLog(log, { snapshot: { session_id: 's2', sound_events: [event(0, true, null)] } });
    expect(log.sessionId).toBe('s2');
    expect(log.events.map((item) => item.envelope)).toEqual([null]);
  });

  it('fr_net_011_ui_keeps_its_sound_log', () => {
    // 25 events of session s1 from `sound` messages, then a state with the
    // last 20 (`sound_events_offset` 5).
    const all = Array.from({ length: 25 }, (_, id) => event(id, id % 2 === 0, id % 2 === 0 ? null : 'level'));
    let log = EMPTY_SOUND_LOG;
    log = mergeSoundLog(log, { snapshot: { session_id: 's1', sound_events: [] } });
    for (const item of all) log = mergeSoundLog(log, message(item, { envelope: envelope(item.id) }));
    log = mergeSoundLog(log, { snapshot: { session_id: 's1', sound_events: all.slice(5) } });
    expect(ids(log)).toEqual(all.map((item) => item.id).reverse());
    // The older events keep their envelopes.
    expect(log.events[24].envelope?.values[2]).toBe(0);
    // A state of another session drops them.
    log = mergeSoundLog(log, { snapshot: { session_id: 's2', sound_events: all.slice(20) } });
    expect(ids(log)).toEqual([24, 23, 22, 21, 20]);
    // The log keeps at most the newest 200 events.
    const many = Array.from({ length: 230 }, (_, id) => event(id, true, null));
    log = mergeSoundLog(EMPTY_SOUND_LOG, { snapshot: { session_id: 's3', sound_events: [] } });
    for (const item of many) log = mergeSoundLog(log, message(item, {}));
    log = mergeSoundLog(log, { snapshot: { session_id: 's3', sound_events: many.slice(210) } });
    expect(log.events).toHaveLength(200);
    expect(log.events[0].id).toBe(229);
    expect(log.events[199].id).toBe(30);
  });

  it('fr_coach_006_stored_envelopes_fill_older_rows', () => {
    // The stored row `number` is the live event id, `detail.t_us` the live time.
    const row = (number: number, tUs: number, peak: number | null) => ({
      id: `row-${number}`,
      number,
      detail: { t_us: tUs },
      features: peak === null ? { peak_db: -12.5 } : { peak_db: -12.5, envelope: envelope(peak) },
    });
    const older = event(0, true, null);
    const newer = event(1, false, 'rise');
    // The stored rows come before the first state: the state uses them.
    let log = mergeSoundLog(EMPTY_SOUND_LOG, {
      stored: { sessionId: 's1', rows: [row(0, older.t_us, 1000), row(1, newer.t_us, null)] },
    });
    log = mergeSoundLog(log, { snapshot: { session_id: 's1', sound_events: [older, newer] } });
    expect(log.events.map((item) => item.envelope?.values[2] ?? null)).toEqual([null, 1000]);
    // Stored rows after the state fill only the events without an envelope.
    // A row with another time is not the same event.
    log = mergeSoundLog(log, message(newer, { envelope: envelope(2000) }));
    log = mergeSoundLog(log, {
      stored: { sessionId: 's1', rows: [row(0, older.t_us, 5000), row(1, newer.t_us, 3000)] },
    });
    expect(log.events.map((item) => item.envelope?.values[2])).toEqual([2000, 1000]);
    const fresh = mergeSoundLog(EMPTY_SOUND_LOG, { snapshot: { session_id: 's1', sound_events: [older] } });
    const moved = mergeSoundLog(fresh, { stored: { sessionId: 's1', rows: [row(0, older.t_us + 1, 1000)] } });
    expect(moved.events[0].envelope).toBeNull();
    // The rows of another session or rows that are not valid give nothing.
    const other = mergeSoundLog(fresh, { stored: { sessionId: 's2', rows: [row(0, older.t_us, 1000)] } });
    expect(other.events[0].envelope).toBeNull();
    expect(mergeSoundLog(fresh, { stored: { sessionId: 's1', rows: 'none' } }).events[0].envelope).toBeNull();
    // A message without an envelope gets the stored one.
    const stored = mergeSoundLog(fresh, { stored: { sessionId: 's1', rows: [row(1, newer.t_us, 4000)] } });
    const late = mergeSoundLog(stored, message(newer, { envelope: null }));
    expect(late.events[0].envelope?.values[2]).toBe(4000);
  });

  it('fr_coach_006_row_actions', () => {
    expect(soundEventAction(event(0, true, null))).toBe('reject');
    expect(soundEventAction(event(1, false, 'relative_level'))).toBe('promote');
    expect(soundEventAction(event(1, false, 'rise', { x_mm: null }))).toBeNull();
    expect(soundEventAction(event(1, false, 'not_aiming', { promoted: true }))).toBeNull();
    expect(soundEventAction(event(2, false, 'manual_reject', { shot_id: 2 }))).toBe('restore');
    expect(soundEventCommand('promote', event(1, false, 'level'))).toEqual({
      name: 'shot.promote',
      args: { sound_event_id: 1 },
    });
    expect(soundEventCommand('reject', event(3, true, null))).toEqual({
      name: 'shot.delete',
      args: { shot_id: 3 },
    });
    expect(soundEventCommand('restore', event(3, true, null))).toEqual({
      name: 'shot.restore',
      args: { shot_id: 3 },
    });
  });

  it('fr_coach_006_envelope_path', () => {
    // Full scale is the top, the floor (-60 dBFS) and zero are the bottom,
    // and a missing bin breaks the line.
    expect(envelopePath([65535, 65.535, 0, null, 6553.5], 40, 10)).toBe(
      'M0.0 0.0 L10.0 10.0 L20.0 10.0 M40.0 3.3',
    );
    expect(envelopePath([], 40, 10)).toBe('');
  });

  it('fr_shot_015_log_shows_the_fire_kind_and_the_similarities', () => {
    const labelled = event(0, true, null, { fire_kind: 'dry', similarity_dry: 0.91, similarity_live: 0.2 });
    const log = mergeSoundLog(EMPTY_SOUND_LOG, { snapshot: { session_id: 's1', sound_events: [labelled] } });
    const row = log.events[0];
    expect(row).toMatchObject({ fire_kind: 'dry', similarity_dry: 0.91, similarity_live: 0.2 });
    expect(fireKindText(row)).toBe('Dry shot');
    expect(similarityText(row)).toBe('live 0.20 · dry 0.91');
    // Only one taught fire kind: one similarity.
    expect(similarityText({ ...row, similarity_dry: null })).toBe('live 0.20');
    // An older session has the one fingerprint similarity, or none.
    const older = mergeSoundLog(EMPTY_SOUND_LOG, {
      snapshot: { session_id: 's1', sound_events: [event(1, true, null, { similarity: 0.5 })] },
    }).events[0];
    expect(fireKindText(older)).toBe('--');
    expect(similarityText(older)).toBe('0.50');
    expect(similarityText({ ...older, similarity: null })).toBe('--');
  });
});
