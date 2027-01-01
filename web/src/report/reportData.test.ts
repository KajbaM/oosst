import { readFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { afterEach, beforeAll, describe, expect, it, vi } from 'vitest';
import { initSync } from '../../pkg/oosst_wasm';
import type { ExportSessionInput } from '../exports';
import type { Shot, Target } from '../types';
import { reportInput } from './reportData';

beforeAll(() => {
  initSync({ module: readFileSync(resolve('pkg/oosst_wasm_bg.wasm')) });
});
afterEach(() => vi.unstubAllGlobals());

const target = JSON.parse(
  readFileSync(resolve('../data/targets/issf_10m_air_pistol.json'), 'utf8'),
) as Target;

type ReportRows = Parameters<typeof reportInput>[0]['rows'];

const shot: Shot = {
  number: 1,
  t_us: 1_000_000,
  x_mm: 1,
  y_mm: 0,
  score_int: 10,
  score_tenths: 105,
  counted_int: 10,
  counted_tenths: 105,
  inner_ten: true,
  kind: 'match',
  status: 'valid',
};

const report = (input_mode: string, shots = [shot], rows: ReportRows = []) =>
  reportInput({
    session: {
      snapshot: { session_id: 's', title: 'Evening', input_mode, target_id: target.id, shots },
      started_utc: '2026-12-30T10:00:00Z',
    } as unknown as ExportSessionInput,
    target,
    rows,
    metricKeys: [],
    minN: 5,
    version: '0',
    scoreMode: 'decimal',
    trendWindow: 5,
  });

describe('FR-HIST-006 the report of a simulated session', () => {
  it('fr_hist_006_the_report_names_the_simulator', async () => {
    vi.stubGlobal('fetch', async () => Response.json([]));
    const simulated = new Map((await report('simulator')).info);
    expect(simulated.get('Input source')).toBe('simulator');
    expect(simulated.get('Total')).toBe('10.5 (10)');
    expect(new Map((await report('camera')).info).has('Input source')).toBe(false);
  });
});

describe('FR-PAR-015 the shot table of the report', () => {
  it('fr_par_015_marks_a_shot_outside_its_time_window', async () => {
    vi.stubGlobal('fetch', async () => Response.json([]));
    const late = { ...shot, out_of_window: true };
    const { series } = await report('camera', [
      shot,
      { ...late, number: 2 },
      { ...late, number: 3, counted_int: 0, counted_tenths: 0 },
    ]);
    const rows = series.flatMap((item) => item.shots);
    expect(rows.map((row) => row.score)).toEqual(['10.5', '10.5 *', '10.5 * (0)']);
    expect(rows.map((row) => row.late)).toEqual([false, true, true]);
  });
});

describe('FR-REP-006 the correlation of the report', () => {
  it('fr_rep_006_equal_scores_are_the_reason_for_no_correlation', async () => {
    vi.stubGlobal('fetch', async () => Response.json([]));
    const shots = [1, 2, 3, 4, 5, 6].map((number) => ({ ...shot, number }));
    const rows = shots.map(({ number }) => ({ number, metrics: { aiming_time_s: number } }));
    const { correlation } = await report('camera', shots, rows);
    expect(correlation.points).toHaveLength(6);
    expect(correlation.line).toBeNull();
    expect(correlation.caption).toBe('All values of one axis are equal, so there is no correlation.');
  });
});
