import { afterEach, describe, expect, it, vi } from 'vitest';
import { appSetting, loadAppSettings, publishAppSettings, resetAppSettings, valueAt } from './appSettings';
import { defaultAt } from './settingsSchema';

describe('FR-SET-006 app settings store', () => {
  afterEach(() => {
    resetAppSettings();
    vi.unstubAllGlobals();
  });

  it('fr_set_006_value_falls_back_to_the_schema_default', () => {
    expect(appSetting<number>('analysis.min_n_correlation')).toBe(
      defaultAt<number>('analysis.min_n_correlation'),
    );
    publishAppSettings({ analysis: { min_n_correlation: 3 } });
    expect(appSetting<number>('analysis.min_n_correlation')).toBe(3);
    // A key that the answer does not have keeps its default.
    expect(appSetting<number>('analysis.moving_average_window')).toBe(
      defaultAt<number>('analysis.moving_average_window'),
    );
  });

  it('fr_set_006_one_read_of_the_station_settings', async () => {
    const fetchMock = vi.fn(() =>
      Promise.resolve(
        new Response(JSON.stringify({ settings: { analysis: { probability: { samples: 500 } } } })),
      ),
    );
    vi.stubGlobal('fetch', fetchMock);
    await Promise.all([loadAppSettings(), loadAppSettings()]);
    expect(fetchMock).toHaveBeenCalledTimes(1);
    expect(appSetting<number>('analysis.probability.samples')).toBe(500);
    expect(valueAt({ a: { b: null } }, 'a.b')).toBeNull();
    expect(valueAt({ a: 1 }, 'a.b')).toBeUndefined();
  });
});
