import { describe, expect, it } from 'vitest';
import { enumValues, groupKeys, numericSetting, settingSchema } from './settingsSchema';

describe('settings schema access (A3)', () => {
  it('reads d1.threshold bounds and default from the generated schema', () => {
    expect(numericSetting('d1', 'threshold')).toEqual({ min: 0, max: 255, default: 80 });
    expect(() => numericSetting('d1', 'threshold_mode')).toThrow();
  });

  it('lists the detector.* options', () => {
    expect(enumValues('detector', 'fusion')).toEqual(['single', 'cascade', 'consensus']);
    expect(enumValues('detector', 'primary')).toEqual(['D1', 'D2', 'D3']);
    expect(enumValues('detector', 'consensus_set')).toEqual(['D1', 'D2', 'D3']);
    expect(settingSchema('detector', 'consensus_set')?.minItems).toBe(1);
    expect(groupKeys('detector').sort()).toEqual([
      'cascade_fallback',
      'cascade_refine',
      'consensus_set',
      'fusion',
      'noise_filter',
      'primary',
    ]);
  });
});
