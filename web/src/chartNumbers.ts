import type uPlot from 'uplot';
import { fixed } from './decimalText';
import { t } from './i18n';

/**
 * A number of a chart with a decimal point and without a separator of the
 * thousands (docs/13 §1). uPlot takes the format of the browser: a browser
 * with Slovenian or German texts shows `1.000` for one thousand, next to the
 * values of the page, where the point is the decimal sign.
 */
export const chartNumber = (value: number): string => String(Number(value.toFixed(3)));

/** The labels of an axis with numbers. */
export const axisNumbers = (_plot: uPlot, values: (number | null)[]): string[] =>
  values.map((value) => (value === null ? '' : chartNumber(value)));

/** The value of a series in the legend. */
export const legendNumber = (_plot: uPlot, value: number | null): string =>
  value == null ? '--' : chartNumber(value);

/** The decimals that show a step without a round-off, for example 2 for 0.25. */
function stepDecimals(step: number): number {
  for (let digits = 0; digits < 4; digits += 1) {
    const scaled = step * 10 ** digits;
    if (Math.abs(scaled - Math.round(scaled)) < 1e-6) return digits;
  }
  return 4;
}

/**
 * The labels of an axis, all with the decimals of its step. With fewer
 * decimals, the ticks 0.25 and 0.75 would show as 0.3 and 0.8. `divisor` is
 * 10 for an axis in tenths, and `least` is the lowest number of decimals.
 */
export const stepNumbers =
  (divisor = 1, least = 0) =>
  (_plot: uPlot, values: (number | null)[], _axis: number, _space: number, step: number): string[] => {
    const digits = Math.max(least, stepDecimals(step / divisor));
    return values.map((value) => (value === null ? '' : fixed(value / divisor, digits)));
  };

/** A p-value with its sign, for example `= 0.012`. It is never zero, so a small one is `< 0.001`. */
export const pValueText = (value: number): string => (value < 0.001 ? '< 0.001' : `= ${value.toFixed(3)}`);

/** Why `correlation_json` gave no r for `n` shots (FR-MET-006): too few shots, or equal values. */
export const noCorrelationText = (n: number, min: number) =>
  n < min ? t('charts.needShots', { min, n }) : t('charts.equalValues');

/** The x range of a bar chart with half a step at each end, so that the first and the last bar are complete. */
export function barRange(x: number[]): [number, number] {
  const steps = x.slice(1).map((value, index) => value - x[index]);
  const half = Math.min(...steps.filter((step) => step > 0), Number.MAX_VALUE) / 2;
  const space = half < Number.MAX_VALUE / 4 ? half : 0.5;
  return [x[0] - space, x[x.length - 1] + space];
}

/**
 * The y range of a bar chart. The length of a bar shows its value, so the
 * axis starts at 0. Scores start at a full ring at least 0.5 below the
 * lowest bar: from 0, the scores 9.1 and 9.9 would look equal.
 */
export function barHeights(series: { values: (number | null)[] }[], scores: boolean): [number, number] {
  const values = series.flatMap((item) => item.values.filter((value) => value !== null));
  const low = scores && values.length ? Math.max(0, Math.floor(Math.min(...values) - 0.5)) : 0;
  const high = Math.max(...values, low);
  return [low, high > low ? high + (high - low) * 0.05 : low + 1];
}
