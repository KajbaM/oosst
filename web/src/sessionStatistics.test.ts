import { expect, it } from 'vitest';
import { seriesMark } from './sessionStatistics';

const marks = (count: number, best_series: number | null, worst_series: number | null) => {
  const series = Array.from({ length: count }, (_, index) => index + 1);
  return series.map((number) => seriesMark(number, { series, best_series, worst_series }));
};

it('fr_met_005: the best and the worst series have a mark only when they are not the same', () => {
  expect(marks(3, 3, 1)).toEqual(['worst', null, 'best']);
  // Equal totals, or only one complete series: the core gives the earliest series for both.
  expect(marks(3, 1, 1)).toEqual([null, null, null]);
  // One series that is not complete has no worst series.
  expect(marks(1, 1, null)).toEqual([null]);
});
