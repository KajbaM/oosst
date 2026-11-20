import { describe, expect, it } from 'vitest';
import { progressPoints, type ProgressEntry } from './progressData';

const entry = (
  id: string,
  date: string,
  average: number | null,
  metrics: Record<string, number>,
): ProgressEntry => ({
  id,
  title: id,
  date,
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
      { date: '2026-11-02', value: 9.8 },
      { date: '2026-11-04', value: 10.2 },
    ]);
    expect(progressPoints(entries, new Set(['b']), 'average')).toEqual([{ date: '2026-11-04', value: 10.2 }]);
  });
  it('fr_hist_002 gives a metric and leaves out sessions without it', () => {
    expect(progressPoints(entries, new Set(['a', 'b']), 'aiming_time_s')).toEqual([
      { date: '2026-11-02', value: 5 },
    ]);
    expect(progressPoints(entries, new Set(['a']), 'total')).toEqual([{ date: '2026-11-02', value: 100 }]);
    expect(progressPoints(entries, new Set(['a']), 'mean_radius')).toEqual([
      { date: '2026-11-02', value: 4 },
    ]);
  });
});
