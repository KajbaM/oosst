import { readFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { beforeAll, describe, expect, it, vi } from 'vitest';
import { initSync } from '../../pkg/oosst_wasm';
import type { Shot } from '../types';
import type { BoardRow } from './boardModel';
import { resultsCsv } from '../exports';
import { createRanker, rankEntries, rankRows, resultLines, type RankEntry } from './ranking';

beforeAll(() => {
  initSync({ module: readFileSync(resolve('pkg/oosst_wasm_bg.wasm')) });
});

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

const row = (id: string, discipline: string | null, list: Shot[]): BoardRow => ({
  id,
  lane: 1,
  name: id,
  sessionId: null,
  active: false,
  shooterId: null,
  shooter: null,
  mode: null,
  discipline,
  simulated: false,
  totals: null,
  series: [],
  oldSinceMs: null,
  kind: list.length ? 'match' : null,
  shots: list,
  startedMs: null,
});

describe('FR-HUB-009 ranking of the lanes', () => {
  it('fr_hub_026_a_simulated_session_takes_no_place_from_real_shots', () => {
    const rows = [
      row('real', 'Pistol', shots(100)),
      { ...row('simulated', 'Pistol', shots(109)), simulated: true },
      { ...row('no discipline', null, shots(90)), simulated: true },
    ];
    const lines = resultLines(rows, 'decimal');
    expect(lines.map((line) => [line.event, line.place])).toEqual([
      ['Pistol', 1],
      ['Pistol · simulator', 1],
      ['simulator', 1],
    ]);
  });

  it('FR-HUB-009 ranks each discipline with the core rule and puts lanes without shots last', () => {
    const rows = [
      row('a', 'Pistol', []),
      row('b', 'Pistol', shots(100, 100)),
      row('c', 'Rifle', shots(90)),
      row('d', 'Pistol', shots(104, 100)),
    ];
    const view = (by: 'integer' | 'decimal') =>
      rankRows(rows, by).map((group) => [
        group.discipline,
        group.rows.map((item) => [item.row.id, item.place?.rank ?? null, item.place?.decided_by ?? null]),
      ]);
    expect(view('integer')).toEqual([
      [
        'Pistol',
        [
          ['d', 1, null],
          ['b', 2, 'inner_tens'],
          ['a', null, null],
        ],
      ],
      ['Rifle', [['c', 1, null]]],
    ]);
    expect(rankRows(rows, 'decimal')[0].rows[1].place).toEqual({ id: 'b', rank: 2, decided_by: 'total' });
  });

  it('fr_hub_009_a_lane_with_missing_shots_has_no_place', () => {
    const totals = { shots: 3, total_int: 28, total_tenths: 290, inner_tens: 0, out_of_window: 0 };
    const rows = [
      // The page has 1 of the 3 shots: a place from it would be wrong.
      { ...row('a', 'Pistol', shots(100)), totals },
      { ...row('b', 'Pistol', shots(90, 91, 92)), totals },
    ];
    const places = (list: BoardRow[]) =>
      rankRows(list, 'decimal')[0].rows.map((item) => [item.row.id, item.place?.rank ?? null]);
    expect(places(rows)).toEqual([
      ['b', 1],
      ['a', null],
    ]);
    expect(places([{ ...rows[0], shots: shots(100, 95, 95) }, rows[1]])).toEqual([
      ['a', 1],
      ['b', 2],
    ]);
  });

  it('FR-HUB-009 asks the core again only after a change of the shots or of the mode', () => {
    const rank = createRanker();
    const first: RankEntry[] = [
      { id: 'a', kind: 'match', shots: shots(90) },
      { id: 'b', kind: 'match', shots: shots(95) },
    ];
    const places = rank(first, 'decimal');
    expect(places.map((place) => place.id)).toEqual(['b', 'a']);
    expect(rank([...first], 'decimal')).toBe(places);
    expect(rank(first, 'integer')).not.toBe(places);
    const next = [{ ...first[0], shots: shots(90, 90) }, first[1]];
    expect(rank(next, 'integer').map((place) => place.id)).toEqual(['a', 'b']);
    expect(rankEntries([], 'integer')).toEqual([]);
    const never = vi.fn(rankEntries);
    expect(rankRows([row('a', null, [])], 'integer', never)).toHaveLength(1);
    expect(never).not.toHaveBeenCalled();
  });

  it('FR-HUB-012 gives the results file in the order of the ranking', () => {
    const totals = { shots: 2, total_int: 20, total_tenths: 204, inner_tens: 1, out_of_window: 0 };
    const rows: BoardRow[] = [
      { ...row('a', 'Pistol', []), lane: 4 },
      { ...row('b', 'Pistol', shots(90)), shooter: 'Bor', sessionId: 's-b' },
      {
        ...row('c', 'Pistol', shots(104, 100)),
        shooter: 'Ana; Novak',
        sessionId: 's-c',
        totals,
        series: [totals],
        startedMs: Date.UTC(2026, 11, 29, 9),
      },
    ];
    const lines = resultsCsv(resultLines(rows, 'decimal'), true).split('\r\n');
    expect(lines.slice(1)).toEqual([
      'Pistol;decimal;1;"Ana; Novak";1;2026-12-29T09:00:00.000Z;2;20;20,4;1;20;20,4;s-c',
      'Pistol;decimal;2;Bor;1;;0;0;0,0;0;;;s-b',
      'Pistol;decimal;;;4;;0;0;0,0;0;;;',
      '',
    ]);
  });
});
