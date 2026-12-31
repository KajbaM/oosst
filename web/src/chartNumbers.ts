import type uPlot from 'uplot';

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
