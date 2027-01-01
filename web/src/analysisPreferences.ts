import { useEffect, useState } from 'react';
import {
  analysis_settings_json,
  metric_definitions_json,
  metric_presets_json,
  shot_table_columns_json,
} from '../pkg/oosst_wasm';
import { readRaw, writeRaw } from './viewSettings';
import { fixed } from './decimalText';
export interface AnalysisPreferences {
  control_ms: number;
  visible_metrics: string[];
  visible_graphs: string[];
  show_raw_metrics: boolean;
}
export interface MetricDefinition {
  key: string;
  label: string;
  unit: string;
  /** Short column header from the metric registry (conventional name). */
  short?: string;
  /** Number of decimals from the metric registry. */
  decimals?: number;
  /** Id of the analyzer of the metric (docs/18 §5). */
  analyzer?: string;
}
/** A metric selection preset of the core (FR-MET-011): keys in registry order. */
export interface MetricPreset {
  id: string;
  keys: string[];
}
export type MetricValues = Record<string, number | boolean | null>;
export interface MetricCollection {
  control_ms: number;
  definitions: MetricDefinition[];
  rows: { number: number; metrics: MetricValues }[];
}
export interface TimelinePoint {
  t_us: number;
  relative_s: number;
  x_mm: number;
  y_mm: number;
  distance_mm: number;
  speed_mm_s: number | null;
  speed_smooth_mm_s: number | null;
  score_tenths: number;
  break_before: boolean;
}
export interface ShiftPoint {
  offset_ms: number;
  score_tenths: number | null;
}
// `oosst.v1.view.analysis.preferences` (viewSettings.ts, FR-UI-002).
const read = (): AnalysisPreferences => {
  try {
    return JSON.parse(
      analysis_settings_json(readRaw('analysis', 'preferences') ?? ''),
    ) as AnalysisPreferences;
  } catch {
    return defaultAnalysisPreferences();
  }
};
export const metricDefinitions = () => JSON.parse(metric_definitions_json()) as MetricDefinition[];
/**
 * The classic column set of the shot table (docs/11 §2, docs/13 §5.3): the
 * default of every browser. The core defines it (A3).
 */
export const classicColumns = () => JSON.parse(shot_table_columns_json()) as string[];
/** The default selection and the presets of the core (FR-MET-011, docs/11 §2.6). */
export const metricPresets = () => JSON.parse(metric_presets_json()) as MetricPreset[];
/** The core defaults of the "Metrics and graphs" panel (A3). */
export const defaultAnalysisPreferences = () => JSON.parse(analysis_settings_json('')) as AnalysisPreferences;
/** The id of the selection that is not a preset. */
export const CUSTOM_PRESET = 'custom';
/** The preset with the same metrics as `selection` (in any order), else `CUSTOM_PRESET`. */
export function presetOf(selection: readonly string[], presets: readonly MetricPreset[]): string {
  const same = (keys: readonly string[]) =>
    new Set(keys).size === new Set(selection).size && keys.every((key) => selection.includes(key));
  return presets.find((preset) => same(preset.keys))?.id ?? CUSTOM_PRESET;
}
export function useAnalysisPreferences() {
  const [settings, setSettings] = useState(read);
  useEffect(() => {
    const update = () => setSettings(read());
    window.addEventListener('oosst-analysis-preferences', update);
    window.addEventListener('storage', update);
    return () => {
      window.removeEventListener('oosst-analysis-preferences', update);
      window.removeEventListener('storage', update);
    };
  }, []);
  const update = (patch: Partial<AnalysisPreferences>) => {
    const next = JSON.parse(
      analysis_settings_json(JSON.stringify({ ...settings, ...patch })),
    ) as AnalysisPreferences;
    writeRaw('analysis', 'preferences', JSON.stringify(next));
    setSettings(next);
    window.dispatchEvent(new Event('oosst-analysis-preferences'));
  };
  return [settings, update] as const;
}
/** The registry unit of a score in integer tenths (A16). It shows as a score, for example `10.3`. */
const SCORE_TENTHS = '0.1 ring';
/** The unit of a metric as the page shows it. A score has no unit. */
export const shownUnit = (unit: string) => (unit === SCORE_TENTHS ? '' : unit);

/** A metric value as the number that the page shows: a score in tenths as a score. */
export const shownValue = (value: number, unit: string) => (unit === SCORE_TENTHS ? value / 10 : value);

/** The name of a metric with its unit, for the axis of a chart; `null` for a key that is no metric. */
export function metricTitle(key: string): string | null {
  const metric = metricDefinitions().find((definition) => definition.key === key);
  return metric ? `${metric.label}${metric.unit && ` (${metric.unit})`}` : null;
}

export function formatMetric(value: unknown, unit: string) {
  const text = formatMetricValue(value, unit);
  const shown = shownUnit(unit);
  return shown && text !== '--' ? `${text} ${shown}` : text;
}
/** A metric value without its unit (the unit is shown in the column header). */
export function formatMetricValue(value: unknown, unit: string) {
  if (typeof value !== 'number' || !Number.isFinite(value)) return '--';
  return fixed(shownValue(value, unit), unit === SCORE_TENTHS || unit === '%' ? 1 : 2);
}
