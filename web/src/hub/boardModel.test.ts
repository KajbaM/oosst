import { describe, expect, it } from 'vitest';
import type { SessionSummary, Totals } from '../types';
import { boardRow } from './boardModel';
import { emptyLane, type HubStation } from './hubModel';

const station: HubStation = {
  station_id: 's-1',
  name: 'Range 1',
  lane: 1,
  address: '192.168.1.21',
  port: 8080,
  state: 'online',
  last_seen_unix_ms: 1,
  source: 'mdns',
  paired: true,
  collect: { failed: 0, conflicts: 0, error: null },
  clock_difference_ms: null,
};

const totals = (shots: number, total_int: number, total_tenths: number): Totals => ({
  shots,
  total_int,
  total_tenths,
  inner_tens: 0,
  out_of_window: 0,
});

const summary: SessionSummary = {
  by_kind: { sighter: totals(5, 47, 498), match: totals(12, 115, 1201) },
  phases: [],
  series: [
    { run: 0, kind: 'sighter', series_index: 0, totals: totals(5, 47, 498) },
    { run: 0, kind: 'match', series_index: 1, totals: totals(2, 19, 199) },
    { run: 0, kind: 'match', series_index: 0, totals: totals(10, 96, 1002) },
  ],
  deleted_shots: 0,
  unscored_shots: 0,
  out_of_window_shots: 0,
  rejected: {},
  active_us: 0,
  paused_us: 0,
  issf_conform: true,
};

describe('FR-HUB-006 results board model', () => {
  it('FR-HUB-006 shows the match totals and the match series of the core summary', () => {
    const lane = {
      ...emptyLane(),
      state: 'connected' as const,
      summary,
      sessionId: 'live',
      sessionStatus: 'paused' as const,
      shooterId: 'ana',
      shooterName: 'Ana',
      disciplineId: '10m_air_pistol',
      presetName: 'ISSF 10 m Air Pistol – Qualification',
    };
    const row = boardRow(station, lane, new Map([['10m_air_pistol', '10 m Air Pistol']]));
    expect(row).toEqual({
      id: 's-1',
      lane: 1,
      name: 'Range 1',
      sessionId: 'live',
      active: true,
      shooterId: 'ana',
      shooter: 'Ana',
      mode: 'ISSF 10 m Air Pistol – Qualification',
      discipline: '10 m Air Pistol',
      simulated: false,
      totals: totals(12, 115, 1201),
      series: [totals(10, 96, 1002), totals(2, 19, 199)],
      oldSinceMs: null,
      kind: 'match',
      shots: [],
      startedMs: null,
    });
  });

  it('FR-HUB-006 falls back to the preset name and shows no totals without shots', () => {
    const lane = { ...emptyLane(), state: 'connected' as const, presetName: 'Free training' };
    const row = boardRow(station, lane, new Map());
    expect(row.discipline).toBe('Free training');
    expect(row.totals).toBeNull();
    expect(row.series).toEqual([]);
    expect(boardRow(station, undefined, new Map()).shooter).toBeNull();
  });

  it('FR-HUB-006 a lane that starts its match has no result from its sighters', () => {
    const sighters = { ...summary, by_kind: { sighter: totals(5, 47, 498) } };
    const lane = { ...emptyLane(), state: 'connected' as const, summary: sighters };
    expect(boardRow(station, { ...lane, shotKind: 'sighter' }, new Map()).totals?.shots).toBe(5);
    const match = boardRow(station, { ...lane, shotKind: 'match' }, new Map());
    expect(match).toMatchObject({ kind: null, totals: null, series: [] });
  });

  it('FR-HUB-006 keeps the values of a lost lane with the time of the last data', () => {
    const lane = { ...emptyLane(), summary, lastDataMs: 500 };
    expect(boardRow(station, { ...lane, state: 'connected' }, new Map()).oldSinceMs).toBeNull();
    const lost = boardRow(station, { ...lane, state: 'lost' }, new Map());
    expect(lost).toMatchObject({ totals: { shots: 12, total_tenths: 1201 }, oldSinceMs: 500 });
    expect(boardRow(station, { ...lane, state: 'offline' }, new Map()).oldSinceMs).toBe(500);
  });
});
