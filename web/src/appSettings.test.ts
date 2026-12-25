import { afterEach, describe, expect, it, vi } from 'vitest';
import { act, createElement } from 'react';
import { createRoot } from 'react-dom/client';
import {
  appSetting,
  loadAppSettings,
  pollAppSettings,
  publishAppSettings,
  resetAppSettings,
  useAppSettings,
  valueAt,
} from './appSettings';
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

  it('fr_set_006_the_poll_brings_a_change_of_another_browser', async () => {
    let samples = 500;
    vi.stubGlobal(
      'fetch',
      vi.fn(() =>
        Promise.resolve(
          new Response(JSON.stringify({ settings: { analysis: { probability: { samples } } } })),
        ),
      ),
    );
    const documents: unknown[] = [];
    const View = () => {
      documents.push(useAppSettings());
      return null;
    };
    // React's act() environment flag for non-RTL tests.
    vi.stubGlobal('IS_REACT_ACT_ENVIRONMENT', true);
    const root = createRoot(document.createElement('div'));
    await act(async () => root.render(createElement(View)));
    expect(appSetting<number>('analysis.probability.samples')).toBe(500);
    const renders = documents.length;
    // The same settings give no new document, so no view renders again.
    await act(async () => void (await pollAppSettings()));
    expect(documents).toHaveLength(renders);
    samples = 900;
    await act(async () => void (await pollAppSettings()));
    expect(valueAt(documents.at(-1), 'analysis.probability.samples')).toBe(900);
    act(() => root.unmount());
  });

  it('fr_set_006_a_slow_poll_does_not_replace_a_newer_apply', async () => {
    let answer: (response: Response) => void = () => undefined;
    vi.stubGlobal(
      'fetch',
      vi.fn(() => new Promise<Response>((resolve) => (answer = resolve))),
    );
    const poll = pollAppSettings();
    publishAppSettings({ analysis: { min_n_correlation: 7 } });
    answer(new Response(JSON.stringify({ settings: { analysis: { min_n_correlation: 3 } } })));
    await poll;
    expect(appSetting<number>('analysis.min_n_correlation')).toBe(7);
  });
});
