import { describe, expect, it } from 'vitest';
import {
  formatDbfs,
  meterPercent,
  nextReadDelay,
  parseThreshold,
  thresholdBounds,
  thresholdHint,
} from './audioMeter';

describe('FR-SHOT-013 calibration meter helpers', () => {
  it('takes the threshold range and default from the settings schema', () => {
    expect(thresholdBounds()).toEqual({ min: -80, max: 0, defaultValue: -30 });
  });

  it('maps dBFS onto the meter and clamps', () => {
    expect(meterPercent(-40, -80, 0)).toBe(50);
    expect(meterPercent(-120, -80, 0)).toBe(0);
    expect(meterPercent(3, -80, 0)).toBe(100);
    expect(meterPercent(undefined, -80, 0)).toBe(0);
  });

  it('formats silence and levels', () => {
    expect(formatDbfs(-120)).toBe('-inf');
    expect(formatDbfs(undefined)).toBe('-inf');
    expect(formatDbfs(-12.34)).toBe('−12.3');
  });

  it('explains the peak against the threshold', () => {
    expect(thresholdHint(-12.3, -21)).toBe('Peak −12.3 dBFS is 8.7 dB above threshold.');
    expect(thresholdHint(-35, -30)).toBe(
      'Peak −35.0 dBFS is 5.0 dB below the threshold. This sound does not trigger a shot.',
    );
    expect(thresholdHint(-30, -30)).toBe('Peak −30.0 dBFS is at the threshold.');
    expect(thresholdHint(-120, -30)).toBe('No signal in the peak-hold window.');
  });

  it('accepts only typed thresholds inside the schema range', () => {
    const bounds = thresholdBounds();
    expect(parseThreshold('-24.5', bounds)).toBe(-24.5);
    expect(parseThreshold('−24', bounds)).toBe(-24);
    expect(parseThreshold('-', bounds)).toBeNull();
    expect(parseThreshold('', bounds)).toBeNull();
    expect(parseThreshold('-81', bounds)).toBeNull();
    expect(parseThreshold('1', bounds)).toBeNull();
  });

  it('reads the level 20 times each second while the input runs', () => {
    // The time of the read is in the period.
    expect(nextReadDelay(1000, 1012, true)).toBe(38);
    // A slow answer: the next read starts at once.
    expect(nextReadDelay(1000, 1080, true)).toBe(0);
    expect(nextReadDelay(1000, 1010, false)).toBe(240);
  });
});
