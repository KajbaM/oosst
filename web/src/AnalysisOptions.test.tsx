/// <reference types="node" />
import { readFileSync } from 'node:fs';
import { dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { act } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, beforeAll, beforeEach, describe, expect, it } from 'vitest';
import { analysis_settings_json, initSync, metric_presets_json } from '../pkg/oosst_wasm';
import AnalysisOptions, { presetLabel } from './AnalysisOptions';
import { useAnalysisPreferences, type AnalysisPreferences, type MetricPreset } from './analysisPreferences';

/**
 * FR-MET-011 (change `metric-presets`): the "Metrics and graphs" panel
 * has a preset select and "Reset to default". The preset sets come from
 * the core through `oosst-wasm`; this test reads them from there too.
 */

declare global {
  // React's act() environment flag for non-RTL tests.
  var IS_REACT_ACT_ENVIRONMENT: boolean;
}

const here = dirname(fileURLToPath(import.meta.url));
const STORAGE_KEY = 'oosst.v1.view.analysis.preferences';

beforeAll(() => {
  initSync({ module: readFileSync(resolve(here, '../pkg/oosst_wasm_bg.wasm')) });
});

const presets = () => JSON.parse(metric_presets_json()) as MetricPreset[];
const keysOf = (id: string) => presets().find((preset) => preset.id === id)?.keys ?? [];
const defaults = () => JSON.parse(analysis_settings_json('')) as AnalysisPreferences;
const stored = () => JSON.parse(localStorage.getItem(STORAGE_KEY) ?? 'null') as AnalysisPreferences | null;

/** Shows the visible metrics, as the selected shot metrics and the metric averages use them. */
function ShownMetrics() {
  const [settings] = useAnalysisPreferences();
  return <output data-testid="shown-metrics">{settings.visible_metrics.join(' ')}</output>;
}

describe('FR-MET-011 metric presets and reset', () => {
  let container: HTMLDivElement;
  let root: Root;

  beforeEach(() => {
    globalThis.IS_REACT_ACT_ENVIRONMENT = true;
    localStorage.clear();
    container = document.createElement('div');
    document.body.append(container);
    root = createRoot(container);
    act(() =>
      root.render(
        <>
          <AnalysisOptions />
          <ShownMetrics />
        </>,
      ),
    );
  });

  afterEach(() => {
    act(() => root.unmount());
    container.remove();
    localStorage.clear();
  });

  const presetSelect = () =>
    container.querySelector<HTMLSelectElement>('select[aria-label="Metric preset"]')!;
  const controlWindow = () =>
    container.querySelector<HTMLSelectElement>('select[aria-label="Control window"]')!;
  const choose = (select: HTMLSelectElement, value: string) =>
    act(() => {
      select.value = value;
      select.dispatchEvent(new Event('change', { bubbles: true }));
    });
  const click = (element: HTMLElement | null) => act(() => element?.click());
  const metricBox = (label: string) =>
    container.querySelector<HTMLInputElement>(`input[aria-label="Show ${label}"]`);
  const graphBox = (label: string) =>
    container.querySelector<HTMLInputElement>(`input[aria-label="Show ${label} graph"]`);
  const shown = () => container.querySelector('[data-testid="shown-metrics"]')!.textContent;

  it('fr_met_011_every_core_preset_has_a_label_and_an_option', () => {
    const ids = presets().map((preset) => preset.id);
    expect(ids).toEqual(['default', 'aiming', 'shot_release', 'scoring']);
    const options = [...presetSelect().options].map((option) => [option.value, option.textContent]);
    expect(options).toEqual([
      ['default', 'Default'],
      ['aiming', 'Aiming'],
      ['shot_release', 'Shot release'],
      ['scoring', 'Scoring'],
    ]);
    for (const id of ids) expect(presetLabel(id)).not.toBe(id);
    // With no stored preference, the selection is the default.
    expect(presetSelect().value).toBe('default');
    expect(keysOf('default')).toEqual(defaults().visible_metrics);
  });

  it('fr_met_011_apply_a_preset', () => {
    choose(controlWindow(), '2000');
    click(graphBox('Speed'));
    const before = stored()!;
    choose(presetSelect(), 'shot_release');
    const after = stored()!;
    // The keys of the preset in registry order.
    expect(after.visible_metrics).toEqual(keysOf('shot_release'));
    expect(after.visible_metrics[0]).toBe('s2_mm_s');
    // The shown metrics change at once.
    expect(shown()).toBe(keysOf('shot_release').join(' '));
    // The graphs and the control window do not change.
    expect(after.visible_graphs).toEqual(before.visible_graphs);
    expect(after.control_ms).toBe(2000);
    expect(after.show_raw_metrics).toBe(before.show_raw_metrics);
    expect(presetSelect().value).toBe('shot_release');
    expect(metricBox('Release speed')?.checked).toBe(true);
    expect(metricBox('Aiming time')?.checked).toBe(false);
  });

  it('fr_met_011_custom_selection', () => {
    choose(presetSelect(), 'aiming');
    expect(presetSelect().value).toBe('aiming');
    click(metricBox('Aiming time'));
    expect(presetSelect().value).toBe('custom');
    const custom = [...presetSelect().options].find((option) => option.value === 'custom');
    expect(custom?.textContent).toBe('Custom');
    expect(stored()?.visible_metrics).toEqual(keysOf('aiming').filter((key) => key !== 'aiming_time_s'));
    // Select the metric again: the selection is the preset again, in any order.
    click(metricBox('Aiming time'));
    expect(presetSelect().value).toBe('aiming');
    expect([...presetSelect().options].some((option) => option.value === 'custom')).toBe(false);
  });

  it('fr_met_011_reset_to_default', () => {
    choose(controlWindow(), '3000');
    choose(presetSelect(), 'scoring');
    click(metricBox('Aiming time'));
    click(graphBox('Speed'));
    click(graphBox('Score vs time'));
    click(container.querySelector<HTMLInputElement>('input[type="checkbox"]:not([aria-label])'));
    expect(stored()).not.toEqual(defaults());
    click(
      [...container.querySelectorAll('button')].find((button) => button.textContent === 'Reset to default') ??
        null,
    );
    expect(stored()).toEqual(defaults());
    expect(presetSelect().value).toBe('default');
    expect(controlWindow().value).toBe(String(defaults().control_ms));
    expect(graphBox('Speed')?.checked).toBe(false);
    expect(graphBox('Score vs time')?.checked).toBe(true);
    expect(shown()).toBe(defaults().visible_metrics.join(' '));
  });
});
