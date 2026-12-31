import { readFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { beforeAll, describe, expect, it } from 'vitest';
import { initSync } from '../../pkg/oosst_wasm';
import type { SessionSummary, Shot, ShotKind } from '../types';
import type { BoardRow } from './boardModel';
import { bestRows, createDayJoiner, dayOf, dayPath, type StoredResult } from './dayModel';

beforeAll(() => {
  initSync({ module: readFileSync(resolve('pkg/oosst_wasm_bg.wasm')) });
});

const DISCIPLINES = new Map([['ap', '10 m Air Pistol']]);
const DAY = '2026-12-29';

const shots = (...tenths: number[]): Shot[] =>
  tenths.map((value, index) => ({
    number: index + 1,
    t_us: index,
    x_mm: 0,
    y_mm: 0,
    score_int: Math.floor(value / 10),
    score_tenths: value,
    counted_int: Math.floor(value / 10),
    counted_tenths: value,
    inner_ten: value >= 104,
    kind: 'match',
    status: 'valid',
  }));

const summary = (kind: ShotKind | null, count = 1): SessionSummary => ({
  by_kind: kind
    ? { [kind]: { shots: count, total_int: 9, total_tenths: 95, inner_tens: 0, out_of_window: 0 } }
    : {},
  phases: [],
  series: [],
  deleted_shots: 0,
  unscored_shots: 0,
  out_of_window_shots: 0,
  rejected: {},
  active_us: 0,
  paused_us: 0,
  issf_conform: true,
});

const stored = (id: string, change: Partial<StoredResult> = {}): StoredResult => ({
  id,
  title: id,
  status: 'ended',
  started_utc: '2026-12-29T09:00:00.000Z',
  lane: { name: 'Range 2', number: 2 },
  shooter_id: 'ana',
  shooter_name: 'Ana',
  discipline_id: 'ap',
  preset_name: 'Qualification',
  summary: summary('match'),
  shots: shots(95),
  ...change,
});

const live = (sessionId: string, active: boolean): BoardRow => ({
  id: 's-1',
  lane: 1,
  name: 'Range 1',
  sessionId,
  active,
  shooterId: 'bor',
  shooter: 'Bor',
  mode: 'Qualification',
  discipline: '10 m Air Pistol',
  simulated: false,
  totals: null,
  series: [],
  oldSinceMs: null,
  kind: 'match',
  shots: shots(90),
  startedMs: null,
});

const ids = (rows: BoardRow[]) => rows.map((row) => row.id);

describe('FR-HUB-011 results of one day', () => {
  it('asks for the local day, also for the day of a clock change', () => {
    const range = (day: string) => {
      const query = new URL(dayPath(day)!, 'http://hub').searchParams;
      return ['from', 'to'].map((key) => new Date(query.get(key)!));
    };
    // Each start is a local midnight. A day of 23 h (March) and 25 h (October) is complete.
    for (const [day, next] of [
      ['2026-12-29', '2026-12-30'],
      ['2026-12-31', '2027-01-01'],
      ['2026-03-29', '2026-03-30'],
      ['2026-10-25', '2026-10-26'],
    ]) {
      const [from, to] = range(day);
      expect([dayOf(from), dayOf(to)]).toEqual([day, next]);
      expect([from, to].map((time) => time.getHours() * 60 + time.getMinutes())).toEqual([0, 0]);
    }
    for (const wrong of ['', '2026-12', '0026-12-29']) expect(dayPath(wrong)).toBeNull();
  });

  it('separates the session modes of one discipline and leaves out sessions without a shot', () => {
    const rows = createDayJoiner()(
      [
        stored('a'),
        stored('b', { preset_name: 'Final' }),
        stored('c', { discipline_id: null }),
        stored('d', { summary: summary(null), shots: [] }),
        stored('e', { summary: null, lane: null }),
      ],
      [],
      DISCIPLINES,
      DAY,
    );
    expect(rows.map((row) => [row.id, row.discipline])).toEqual([
      ['a', '10 m Air Pistol · Qualification'],
      ['b', '10 m Air Pistol · Final'],
      ['c', 'Qualification'],
    ]);
    expect(rows[0]).toMatchObject({
      lane: 2,
      shooter: 'Ana',
      kind: 'match',
      startedMs: Date.UTC(2026, 11, 29, 9),
    });
  });

  it('keeps an ended session of a lane until the hub has its copy', () => {
    const join = createDayJoiner();
    // The lane still shows its session of the day before: not a result of this day.
    expect(ids(join([], [live('old', false)], DISCIPLINES, DAY))).toEqual([]);
    expect(ids(join([], [live('new', true)], DISCIPLINES, DAY))).toEqual(['s-1']);
    expect(ids(join([], [live('new', false)], DISCIPLINES, DAY))).toEqual(['s-1']);
    expect(ids(join([stored('new')], [live('new', false)], DISCIPLINES, DAY))).toEqual(['new']);
  });

  it('leaves out the sessions of the day before after midnight', () => {
    const join = createDayJoiner();
    expect(ids(join([], [live('evening', true)], DISCIPLINES, '2026-12-31'))).toEqual(['s-1']);
    // The page stays open. The lane still has its session, active or ended.
    expect(ids(join([], [live('evening', true)], DISCIPLINES, '2027-01-01'))).toEqual([]);
    expect(ids(join([], [live('evening', false)], DISCIPLINES, '2027-01-01'))).toEqual([]);
    expect(ids(join([], [live('morning', true)], DISCIPLINES, '2027-01-01'))).toEqual(['s-1']);
  });

  it('gives the best result of each shooter in each event', () => {
    const rows = createDayJoiner()(
      [
        stored('first', { shots: shots(90) }),
        stored('second', { shots: shots(99) }),
        stored('final', { preset_name: 'Final', shots: shots(80) }),
        stored('guest 1', { shooter_id: null, shooter_name: null, shots: shots(70) }),
        stored('guest 2', { shooter_id: null, shooter_name: null, shots: shots(71) }),
      ],
      [],
      DISCIPLINES,
      DAY,
    );
    const [real, simulated] = createDayJoiner()(
      [stored('real'), stored('simulated', { input_mode: 'simulator', shots: shots(109) })],
      [],
      DISCIPLINES,
      DAY,
    );
    // FR-HUB-026: the simulator is another event, so it does not hide the real result.
    expect(ids(bestRows([real, simulated], 'decimal')).sort()).toEqual(['real', 'simulated']);
    // Two sessions without a shooter can belong to two persons.
    expect(ids(bestRows(rows, 'decimal')).sort()).toEqual(['final', 'guest 1', 'guest 2', 'second']);
  });
});
