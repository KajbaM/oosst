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

  it('nfr_i18n_001 has the singular form in the messages of the trace and the camera', () => {
    expect(tCount('scopeGraphs.shots', 1, { n: 1 })).toBe('Mean of 1 shot');
    expect(tCount('stats.traceGroup.shots', 1, { count: 1 })).toBe('1 shot with a trace in the control time');
    expect(tCount('cameraImages.dropped', 1, { count: 1 })).toBe(
      'The disk was too slow, so 1 frame is missing.',
    );
  });

  it('keeps an argument that has no value', () => {
    expect(t('shooters.editLabel')).toBe('Edit {name}');
  });
});
