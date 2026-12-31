import { expect, it } from 'vitest';
import { axisNumbers, chartNumber, legendNumber } from './chartNumbers';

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
