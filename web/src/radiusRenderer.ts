/**
 * The radius stability graph of Settings → Detection (FR-DET-014,
 * docs/13 §7.3). It draws the smallest and largest disc radius of each time
 * bin, the median and the band of a stable radius. It has no React and no
 * network code.
 */

/** `GET /api/v1/devices/cameras/{id}/radius` (docs/17 §4). */
export interface RadiusHistory {
  window_ms: number;
  bin_ms: number;
  samples: number;
  median_px: number | null;
  spread: number | null;
  max_spread: number;
  /** `[age_ms, min_px, max_px]` of each bin with a sample, oldest first. */
  bins: [number, number, number][];
}

export interface RadiusColors {
  line: string;
  median: string;
  band: string;
}

/**
 * The radius range of the plot: the median ± 5 %, or more when a sample is
 * outside of it. `null` without a median.
 */
export function radiusRange(history: RadiusHistory): [number, number] | null {
  const median = history.median_px;
  if (median === null) return null;
  const reach = history.bins.reduce(
    (value, [, low, high]) => Math.max(value, median - low, high - median),
    median * 0.05,
  );
  return [median - reach * 1.05, median + reach * 1.05];
}

/** Draws the graph into a canvas context with the size in CSS px. */
export function drawRadius(
  context: CanvasRenderingContext2D,
  history: RadiusHistory,
  size: { width: number; height: number },
  colors: RadiusColors,
): void {
  const { width, height } = size;
  context.clearRect(0, 0, width, height);
  const range = radiusRange(history);
  if (!range || history.median_px === null) return;
  const y = (radius: number) => height - ((radius - range[0]) / (range[1] - range[0])) * height;
  const x = (age: number) => width - (age / history.window_ms) * width;
  // The middle half of a stable radius is in a band of `max_spread`.
  const half = (history.median_px * history.max_spread) / 2;
  context.fillStyle = colors.band;
  context.fillRect(
    0,
    y(history.median_px + half),
    width,
    y(history.median_px - half) - y(history.median_px + half),
  );
  context.fillStyle = colors.median;
  context.fillRect(0, y(history.median_px) - 0.5, width, 1);
  context.fillStyle = colors.line;
  const step = Math.max(1, (history.bin_ms / history.window_ms) * width);
  for (const [age, low, high] of history.bins) {
    const top = y(high);
    context.fillRect(x(age), top - 0.75, step, Math.max(1.5, y(low) - top + 1.5));
  }
}
