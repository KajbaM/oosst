import { describe, expect, it } from 'vitest';
import { peakDbfs } from './audioLevel';

describe('microphone level meter', () => {
  it('reports amplitude in dBFS', () => {
    expect(peakDbfs(new Float32Array([0.5, -0.5]))).toBeCloseTo(-6.02, 1);
    expect(peakDbfs(new Float32Array([0]))).toBe(-120);
  });

  it('ignores non-finite samples', () => {
    expect(peakDbfs(new Float32Array([Number.NaN, Number.POSITIVE_INFINITY, 0.25])))
      .toBeCloseTo(-12.04, 1);
  });
});