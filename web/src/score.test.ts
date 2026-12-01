import { describe, expect, it } from 'vitest';
import { formatScore } from './score';

describe('score display', () => {
  it('formats tenths without recomputing the score', () => {
    expect(formatScore(109)).toBe('10.9');
    expect(formatScore(0)).toBe('0.0');
  });

  it('nfr_i18n_002_scores_keep_the_dot_decimal_point_in_every_locale', () => {
    // docs/21 Q-I18N-2: the score text does not depend on the locale.
    expect(formatScore(106)).toBe('10.6');
    expect(formatScore(1009)).toBe('100.9');
    expect(formatScore(106)).not.toContain(',');
  });
});
