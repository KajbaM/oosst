/// <reference types="node" />
import { readFileSync } from 'node:fs';
import { dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { afterEach, beforeAll, describe, expect, it, vi } from 'vitest';
import { initSync, progress_json } from '../pkg/oosst_wasm';
import {
  comparableSessions,
  groupTimes,
  localEntries,
  monthColumns,
  progressPoints,
  type ProgressEntry,
  type ProgressGroup,
} from './progressData';

const here = dirname(fileURLToPath(import.meta.url));
beforeAll(() => {
  initSync({ module: readFileSync(resolve(here, '../pkg/oosst_wasm_bg.wasm')) });
});

const entry = (
  id: string,
  date: string,
  average: number | null,
  metrics: Record<string, number>,
): ProgressEntry => ({
  id,
  title: id,
  date,
  started_utc: `${date}T10:00:00.000Z`,
  shooter_id: null,
  discipline_id: null,
  preset_id: null,
  preset_name: null,
  fire_mode: null,
  shots: 10,
  total_tenths: 1000,
  average_tenths: average,
  series_tenths: [1000],
  mean_radius_mm: 4,
  complete: true,
  metrics,
});

describe('FR-HIST-002 progress data', () => {
  const entries = [entry('a', '2026-11-02', 98, { aiming_time_s: 5 }), entry('b', '2026-11-04', 102, {})];
  it('fr_hist_002 gives the average score in points for the sessions of the filters', () => {
    expect(progressPoints(entries, new Set(['a', 'b']), 'average')).toEqual([
      { date: '2026-11-02', started_utc: '2026-11-02T10:00:00.000Z', id: 'a', value: 9.8 },
      { date: '2026-11-04', started_utc: '2026-11-04T10:00:00.000Z', id: 'b', value: 10.2 },
    ]);
    expect(progressPoints(entries, new Set(['b']), 'average')).toEqual([
      { date: '2026-11-04', started_utc: '2026-11-04T10:00:00.000Z', id: 'b', value: 10.2 },
    ]);
  });
  it('fr_hist_002 gives no total for a session without a result', () => {
    const empty = { total_tenths: 0, total_int: 0, average_tenths: null, average_int: null };
    const sessions: ProgressEntry[] = [
      { ...entries[0], total_int: 960, result_shots: 10 },
      { ...entries[1], ...empty, id: 'sighters', shots: 5, result_shots: 0 },
      { ...entries[1], ...empty, id: 'none', shots: 0, result_shots: 0 },
    ];
    const ids = new Set(sessions.map((session) => session.id));
    const totals = (mode: 'decimal' | 'integer') =>
      progressPoints(sessions, ids, 'total', mode).map((point) => [point.id, point.value]);
    expect(totals('decimal')).toEqual([['a', 100]]);
    expect(totals('integer')).toEqual([['a', 960]]);
  });
  it('fr_hist_002 gives a metric and leaves out sessions without it', () => {
    const value = (key: string, ids: string[]) =>
      progressPoints(entries, new Set(ids), key).map((point) => [point.date, point.value]);
    expect(value('aiming_time_s', ['a', 'b'])).toEqual([['2026-11-02', 5]]);
    expect(value('total', ['a'])).toEqual([['2026-11-02', 100]]);
    expect(value('mean_radius', ['a'])).toEqual([['2026-11-02', 4]]);
  });
});

describe('FR-HIST-002 time order', () => {
  /** The core groups of the progress points (A2: the core sorts). */
  const groups = (points: { date: string; value: number }[], grouping: string) => {
    const answer = JSON.parse(progress_json(JSON.stringify(points), grouping, 'average')) as {
      ok: boolean;
      result: ProgressGroup[];
    };
    expect(answer.ok).toBe(true);
    return answer.result;
  };

  it('fr_hist_002_time_order: sessions of one day are in start-time order and x always grows', () => {
    // The station lists the sessions newest first.
    const entries = [
      { ...entry('c', '2026-11-04', 103, {}), started_utc: '2026-11-04T18:00:00.000Z' },
      { ...entry('b', '2026-11-04', 102, {}), started_utc: '2026-11-04T09:00:00.000Z' },
      { ...entry('a', '2026-11-03', 101, {}), started_utc: '2026-11-03T12:00:00.000Z' },
    ];
    const result = groups(progressPoints(entries, new Set(['a', 'b', 'c']), 'average'), 'session');
    expect(result.map((group) => [group.start, group.started_utc, group.mean])).toEqual([
      ['2026-11-03', '2026-11-03T12:00:00.000Z', 10.1],
      ['2026-11-04', '2026-11-04T09:00:00.000Z', 10.2],
      ['2026-11-04', '2026-11-04T18:00:00.000Z', 10.3],
    ]);
    const times = groupTimes(result);
    expect(times).toEqual(result.map((group) => Date.parse(group.started_utc!)));
    for (let index = 1; index < times.length; index += 1)
      expect(times[index]).toBeGreaterThan(times[index - 1]);
  });

  it('fr_hist_002_time_order: a week or a month is at the local midnight of its first day', () => {
    const result = groups(
      [
        { date: '2026-11-04', value: 1 },
        { date: '2026-11-10', value: 2 },
      ],
      'week',
    );
    expect(groupTimes(result)).toEqual([new Date(2026, 10, 2).getTime(), new Date(2026, 10, 9).getTime()]);
  });

  it('fr_hist_002_time_order: the same start time still gives a larger x', () => {
    const same = '2026-11-04T09:00:00.000Z';
    const times = groupTimes([
      { start: '2026-11-04', started_utc: same, n: 1, mean: 1 },
      { start: '2026-11-04', started_utc: same, n: 1, mean: 2 },
    ]);
    expect(times[1]).toBeGreaterThan(times[0]);
  });
});

describe('FR-HIST-004 local days', () => {
  afterEach(() => vi.unstubAllEnvs());

  it('fr_hist_004_a_session_is_on_its_local_day', () => {
    const late = { ...entry('late', '2026-11-02', 100, {}), started_utc: '2026-11-02T23:30:00.000Z' };
    vi.stubEnv('TZ', 'Europe/Ljubljana');
    expect(localEntries([late])[0].date).toBe('2026-11-03');
    vi.stubEnv('TZ', 'America/New_York');
    expect(localEntries([late])[0].date).toBe('2026-11-02');
    const early = { ...late, started_utc: '2026-11-03T02:00:00.000Z' };
    expect(localEntries([early])[0].date).toBe('2026-11-02');
  });
});

describe('FR-HIST-006 the sessions of a personal best', () => {
  it('fr_hist_006_the_image_compares_sessions_of_the_same_source', () => {
    const session = (id: string, shooter_id: string | null, input_mode?: string): ProgressEntry => ({
      ...entry(id, '2026-11-02', 98, {}),
      shooter_id,
      ...(input_mode ? { input_mode } : {}),
    });
    const all = [
      session('real', 'ana', 'camera'),
      session('simulated', 'ana', 'simulator'),
      session('older station', 'ana'),
      session('other', 'bor', 'camera'),
      session('nobody', null, 'camera'),
    ];
    const ids = (shown: Parameters<typeof comparableSessions>[1]) =>
      comparableSessions(all, shown).map((item) => item.id);
    expect(ids({ shooter_id: 'ana', input_mode: 'camera' })).toEqual(['real', 'older station']);
    expect(ids({ shooter_id: 'ana', input_mode: 'simulator' })).toEqual(['simulated']);
    expect(ids({ input_mode: 'camera' })).toEqual(['nobody']);
  });
});

it('fr_hist_004_each_month_name_is_above_the_week_of_its_first_day', () => {
  const start = Date.UTC(2026, 4, 22);
  const days = Array.from({ length: 183 }, (_, index) =>
    new Date(start + index * 86_400_000).toISOString().slice(0, 10),
  );
  expect(days.at(-1)).toBe('2026-11-20');
  expect(monthColumns(days, 'en-US').map(({ month, column }) => [month, column])).toEqual([
    ['Jun', 2],
    ['Jul', 6],
    ['Aug', 11],
    ['Sep', 15],
    ['Oct', 19],
    ['Nov', 24],
  ]);
});
