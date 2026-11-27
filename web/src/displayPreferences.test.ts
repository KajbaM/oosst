import { afterEach, describe, expect, it } from 'vitest';
import { readTracePalette } from './displayPreferences';

const KEY = 'oosst.v1.view.live.trace_palette';

describe('FR-PAR-002 trace palette view setting', () => {
  afterEach(() => localStorage.clear());

  it('fr_par_002_stored_classic_palette_reads_as_the_station_default', () => {
    // The `classic` preset is removed (docs/21 Q-UX-2). The station default
    // `display.trace_color_preset` = `oosst_default` applies.
    localStorage.setItem(KEY, 'classic');
    expect(readTracePalette()).toBe('oosst');
  });

  it('fr_par_002_stored_presets_still_read', () => {
    localStorage.setItem(KEY, 'custom');
    expect(readTracePalette()).toBe('custom');
    localStorage.setItem(KEY, 'oosst');
    expect(readTracePalette()).toBe('oosst');
  });
});
