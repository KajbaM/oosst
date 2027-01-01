import { describe, expect, it } from 'vitest';
import { headlineTotals, shotLabel, warningText } from './SessionRuntime';
import type { SessionSummary, SessionWarning, Shot } from './types';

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

  it('FR-SCO-005 a match without a shot does not show the total of the sighters', () => {
    const summary = { by_kind: { sighter: totals(28) } } as unknown as SessionSummary;
    expect(headlineTotals(summary, 'sighter')?.shots).toBe(28);
    expect(headlineTotals(summary, null)?.shots).toBe(28);
    expect(headlineTotals(summary, 'match')).toBeNull();
    expect(headlineTotals(summary, 'practice')).toBeNull();
    const both = { by_kind: { sighter: totals(28), practice: totals(3) } } as unknown as SessionSummary;
    expect(headlineTotals(both, 'sighter')?.shots).toBe(3);
  });

  it('FR-CAL-010 calibration shots have no headline total', () => {
    const summary = { by_kind: { calibration: totals(5) } } as unknown as SessionSummary;
    expect(headlineTotals(summary, 'calibration')).toBeNull();
    expect(headlineTotals(summary, 'practice')).toBeNull();
  });
});

describe('FR-MOD-008 session warnings', () => {
  const targets = [{ id: 'issf_10m_air_rifle', name: '10 m Air Rifle' }];
  const warning = (code: string, target_id: string): SessionWarning => ({
    code,
    target_id,
    t_us: 1,
    message: `station text for ${target_id}`,
  });

  it('names the target with the name of the target list', () => {
    expect(warningText(warning('swap_without_scale', 'issf_10m_air_rifle'), targets)).toBe(
      'Target change to 10 m Air Rifle without a scale',
    );
    expect(warningText(warning('swap_profile_failed', 'issf_10m_air_rifle'), targets)).toBe(
      'No calibration profile for 10 m Air Rifle after the target change',
    );
  });

  it('FR-SHOT-014 suggests a new tap test with the measured time', () => {
    expect(warningText({ ...warning('av_drift', 'issf_10m_air_rifle'), delay_us: 22_640 }, targets)).toBe(
      'The recoil starts 22.6 ms after the shot sound (expected: 0 to 10 ms). Do the tap test of the calibration wizard again.',
    );
  });

  it('keeps the target id for an unknown target and the station text for an unknown code', () => {
    expect(warningText(warning('swap_without_scale', 'custom_face'), targets)).toBe(
      'Target change to custom_face without a scale',
    );
    expect(warningText(warning('other', 'issf_10m_air_rifle'), targets)).toBe(
      'station text for issf_10m_air_rifle',
    );
  });
});
