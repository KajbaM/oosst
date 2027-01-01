import { describe, expect, it } from 'vitest';
import { t, tCount } from './i18n';

describe('message catalogue', () => {
  it('replaces the named arguments of a message', () => {
    expect(t('shooters.editLabel', { name: 'Ana' })).toBe('Edit Ana');
    expect(t('shooters.summary', { hand: 'Left', eye: 'Right' })).toBe('Hand: Left · Eye: Right');
  });

  it('nfr_i18n_001 has the singular form for one thing', () => {
    const phases = (count: number) => tCount('presets.summary', count, { phases: count, start: 'Manual' });
    expect([0, 1, 2].map(phases)).toEqual([
      '0 phases · Manual start',
      '1 phase · Manual start',
      '2 phases · Manual start',
    ]);
  });

  it('keeps an argument that has no value', () => {
    expect(t('shooters.editLabel')).toBe('Edit {name}');
  });
});
