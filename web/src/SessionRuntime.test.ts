import { describe, expect, it } from 'vitest';
import { headlineTotals, shotLabel } from './SessionRuntime';
import type { SessionSummary, Shot } from './types';

const shot = (extra: Partial<Shot>): Shot => ({
  t_us: 0,
  number: 3,
  x_mm: 0,
  y_mm: 0,
  score_int: 10,
  score_tenths: 104,
  inner_ten: true,
  ...extra,
});

const totals = (shots: number) => ({ shots, total_int: 0, total_tenths: 0, inner_tens: 0, out_of_window: 0 });

describe('FR-SES-006 session runtime helpers', () => {
  it('shows the renumbered display number, S for sighters and a dash for deleted shots', () => {
    expect(shotLabel(shot({ display_number: 1, kind: 'practice' }))).toBe('01');
    expect(shotLabel(shot({ display_number: 2, kind: 'sighter' }))).toBe('S02');
    expect(shotLabel(shot({ display_number: null, status: 'deleted' }))).toBe('—');
    expect(shotLabel(shot({}))).toBe('03');
  });

  it('FR-SCO-005 picks the core totals of the main kind', () => {
    const summary = { by_kind: { sighter: totals(2), match: totals(5) } } as unknown as SessionSummary;
    expect(headlineTotals(summary)?.shots).toBe(5);
    expect(headlineTotals(null)).toBeNull();
  });
});
