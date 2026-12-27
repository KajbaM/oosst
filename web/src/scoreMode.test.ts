import { describe, expect, it } from 'vitest';
import { progressPoints, type ProgressEntry } from './progressData';
import { formatShotScore, formatTenths, formatTotal } from './scoreMode';

describe('score display (FR-SCO-010)', () => {
  it('fr_sco_010 shows a shot, a total and a core value in both modes', () => {
    const shot = { score_tenths: 98, score_int: 9 };
    expect([formatShotScore(shot, 'decimal'), formatShotScore(shot, 'integer')]).toEqual(['9.8', '9']);
    const total = { total_tenths: 987, total_int: 94 };
    expect([formatTotal(total, 'decimal'), formatTotal(total, 'integer')]).toEqual(['98.7', '94']);
    // The core gives ten times the whole points in the integer mode.
    expect([formatTenths(987, 'decimal'), formatTenths(940, 'integer')]).toEqual(['98.7', '94']);
  });

  it('fr_hist_002 the progress chart uses the values of the score display', () => {
    const entry = {
      id: 'a',
      date: '2026-12-01',
      started_utc: '2026-12-01T10:00:00Z',
      total_tenths: 987,
      average_tenths: 98.7,
      total_int: 94,
      average_int: 9.4,
    } as ProgressEntry;
    const values = (key: string, mode?: 'decimal' | 'integer', from = entry) =>
      progressPoints([from], new Set(['a']), key, mode).map((point) => point.value);
    expect([values('total'), values('total', 'integer')]).toEqual([[98.7], [94]]);
    expect(values('average', 'integer')).toEqual([9.4]);
    // An answer without the integer values gives no point, and not a decimal value.
    expect(values('total', 'integer', { ...entry, total_int: undefined })).toEqual([]);
  });
});
