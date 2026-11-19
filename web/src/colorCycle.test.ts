import { describe, expect, it } from 'vitest';
import { nextColorChoice, type ColorChoice } from './displayPreferences';

/** All choices that the C shortcut visits from `start`, in order. */
function cycle(start: ColorChoice, hasCustom: boolean): ColorChoice[] {
  const seen: ColorChoice[] = [start];
  for (let next = nextColorChoice(start, hasCustom); next !== start; next = nextColorChoice(next, hasCustom))
    seen.push(next);
  return seen;
}

describe('FR-UI-003 FR-PAR-002 colour cycle shortcut', () => {
  it('fr_ui_003_c_cycles_the_presets_and_modes_without_custom_intervals', () => {
    expect(cycle('oosst', false)).toEqual(['oosst', 'classic', 'speed', 'score', 'group']);
  });

  it('fr_par_002_c_includes_the_custom_preset_when_custom_intervals_exist', () => {
    expect(cycle('oosst', true)).toEqual(['oosst', 'classic', 'custom', 'speed', 'score', 'group']);
    expect(nextColorChoice('classic', true)).toBe('custom');
    expect(nextColorChoice('custom', true)).toBe('speed');
  });
});
