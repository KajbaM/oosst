import { expect, it } from 'vitest';
import {
  axisNumbers,
  chartNumber,
  legendNumber,
  noCorrelationText,
  pValueText,
  stepNumbers,
} from './chartNumbers';

it('fr_rep_006: a number of a chart has a point and no separator of the thousands', () => {
  expect([1000, 12345.6789, 0.1 + 0.2, -0.5, 0].map(chartNumber)).toEqual([
    '1000',
    '12345.679',
    '0.3',
    '-0.5',
    '0',
  ]);
  const plot = null as never;
  expect(axisNumbers(plot, [1000, null])).toEqual(['1000', '']);
  expect(legendNumber(plot, null)).toBe('--');
});

it('fr_rep_006: the labels of an axis show its ticks without a round-off', () => {
  const plot = null as never;
  const labels = (values: number[], step: number, divisor = 1, least = 0) =>
    stepNumbers(divisor, least)(plot, values, 0, 0, step);
  expect(labels([-0.5, -0.25, 0, 0.25, 0.5, 0.75], 0.25)).toEqual([
    '-0.50',
    '-0.25',
    '0.00',
    '0.25',
    '0.50',
    '0.75',
  ]);
  expect(labels([-0.1, -1e-17, 0.1, 0.2], 0.1)).toEqual(['-0.1', '0.0', '0.1', '0.2']);
  expect(labels([0, 1, 2], 1)).toEqual(['0', '1', '2']);
  expect(labels([0.01, 0.015, 0.02], 0.005)).toEqual(['0.010', '0.015', '0.020']);
  // A score axis is in tenths.
  expect(labels([95, 100], 5, 10, 1)).toEqual(['9.5', '10.0']);
  expect(labels([100, 102.5], 2.5, 10, 1)).toEqual(['10.00', '10.25']);
});

it('fr_rep_006: a small p-value does not show as zero', () => {
  expect([0.0124, 0.001, 0.0004, 0].map(pValueText)).toEqual(['= 0.012', '= 0.001', '< 0.001', '< 0.001']);
});

it('fr_rep_006: a missing correlation has its true reason', () => {
  expect(noCorrelationText(4, 5)).toBe('A correlation needs at least 5 shots (4 now).');
  const equal = 'All values of one axis are equal, so there is no correlation.';
  expect([noCorrelationText(5, 5), noCorrelationText(60, 5)]).toEqual([equal, equal]);
});
