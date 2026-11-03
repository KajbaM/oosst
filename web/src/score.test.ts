import { describe, expect, it } from 'vitest';
import { formatScore } from './score';

describe('score display', () => {
  it('formats tenths without recomputing the score', () => {
    expect(formatScore(109)).toBe('10.9');
    expect(formatScore(0)).toBe('0.0');
  });
});
