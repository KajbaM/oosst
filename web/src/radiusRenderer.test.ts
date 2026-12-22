import { describe, expect, it } from 'vitest';
import { drawRadius, radiusRange, type RadiusHistory } from './radiusRenderer';

const history = (bins: RadiusHistory['bins'], median: number | null = 50): RadiusHistory => ({
  window_ms: 10_000,
  bin_ms: 20,
  samples: bins.length,
  median_px: median,
  spread: 0.004,
  max_spread: 0.02,
  bins,
});

describe('FR-DET-014 radius stability graph', () => {
  it('fr_det_014_range_is_5_percent_or_the_largest_deviation', () => {
    const [low, high] = radiusRange(history([[20, 49.9, 50.1]]))!;
    expect([low, high]).toEqual([50 - 2.5 * 1.05, 50 + 2.5 * 1.05]);
    // One frame with a wrong radius stays inside the plot.
    expect(radiusRange(history([[20, 50, 60]]))![1]).toBeCloseTo(60.5);
    expect(radiusRange(history([], null))).toBeNull();
  });

  it('fr_det_014_newest_bin_is_at_the_right_edge_and_the_median_in_the_middle', () => {
    const rects: [string, number, number, number, number][] = [];
    const context = {
      fillStyle: '',
      clearRect: () => rects.splice(0),
      fillRect(...rect: [number, number, number, number]) {
        rects.push([this.fillStyle, ...rect]);
      },
    };
    const colors = { line: 'line', median: 'median', band: 'band' };
    const draw = (value: RadiusHistory) =>
      drawRadius(context as unknown as CanvasRenderingContext2D, value, { width: 500, height: 100 }, colors);
    draw(
      history([
        [10_000, 50, 50],
        [20, 50, 50],
      ]),
    );
    expect(rects.map(([color]) => color)).toEqual(['band', 'median', 'line', 'line']);
    const [band, median, oldest, newest] = rects;
    expect(median[2]).toBeCloseTo(49.5);
    // The band is 2 % of the median high: 1 px of the 5.25 px range.
    expect(band[4]).toBeCloseTo(100 / 5.25);
    expect(oldest[1]).toBe(0);
    expect(newest[1]).toBeCloseTo(499);
    draw(history([], null));
    expect(rects).toEqual([]);
  });
});
