import { metricDefinitions } from './analysisPreferences';
import { enumCodec, useViewSetting, type ViewCodec } from './viewSettings';

/**
 * The choices of the History charts that this browser keeps (FR-UI-002,
 * docs/13 §1.1): the value, the grouping, the chart and the tab.
 */
export function useChartChoice<T extends string>(
  key: string,
  values: readonly T[],
  fallback: T,
): [T, (value: T) => void] {
  return useViewSetting<T>('history', key, enumCodec(values), fallback);
}

/** One of `own`, or the key of a metric that the core has. */
export function valueCodec(own: readonly string[]): ViewCodec<string> {
  return {
    parse: (raw) =>
      own.includes(raw) || metricDefinitions().some((definition) => definition.key === raw) ? raw : undefined,
    serialize: (value) => value,
  };
}

/** The value of a chart: one of `own`, or a metric of the core. */
export function useChartValue(
  key: string,
  own: readonly string[],
  fallback: string,
): [string, (value: string) => void] {
  return useViewSetting('history', key, valueCodec(own), fallback);
}
