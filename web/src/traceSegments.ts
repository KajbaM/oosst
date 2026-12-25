import type { LiveTrace, PackedTrace } from '../pkg/oosst_wasm';
import type { DisplayPreferences } from './displayPreferences';
import type { Target, TraceRender, TraceSegment, TraceState } from './types';

/**
 * The trace segments as numbers (NFR-PERF-015). The core gives all segments
 * of a frame in one array (`SEGMENT_STRIDE` numbers for each segment), so a
 * long trace makes no JSON text and no objects for each frame.
 */

/** x, y, t of the start, x, y, t of the end, two colour indexes, interpolated. */
export const SEGMENT_STRIDE = 9;

export class TraceSegments {
  static readonly EMPTY = new TraceSegments(new Float64Array(0), []);

  constructor(
    /** `SEGMENT_STRIDE` numbers for each segment, in time order. */
    readonly numbers: Float64Array,
    /** The colours that the colour indexes point to. */
    readonly colors: readonly string[],
  ) {}

  /** The same data from segment objects, for example of a test. */
  static of(segments: readonly TraceSegment[]): TraceSegments {
    const colors: string[] = [];
    const index = (color: string) => {
      if (!colors.includes(color)) colors.push(color);
      return colors.indexOf(color);
    };
    const numbers = segments.flatMap(({ from, to, color, end_color = color, interpolated }) => [
      from.x_mm,
      from.y_mm,
      from.t_us,
      to.x_mm,
      to.y_mm,
      to.t_us,
      index(color),
      index(end_color),
      interpolated ? 1 : 0,
    ]);
    return new TraceSegments(Float64Array.from(numbers), colors);
  }

  get length(): number {
    return this.numbers.length / SEGMENT_STRIDE;
  }

  fromUs(index: number): number {
    return this.numbers[index * SEGMENT_STRIDE + 2];
  }

  toUs(index: number): number {
    return this.numbers[index * SEGMENT_STRIDE + 5];
  }

  color(index: number): string {
    return this.colors[this.numbers[index * SEGMENT_STRIDE + 6]];
  }

  endColor(index: number): string {
    return this.colors[this.numbers[index * SEGMENT_STRIDE + 7]];
  }

  interpolated(index: number): boolean {
    return this.numbers[index * SEGMENT_STRIDE + 8] === 1;
  }

  /** The end time of the newest segment, or null without a segment. */
  get endUs(): number | null {
    return this.length ? this.toUs(this.length - 1) : null;
  }

  /** The number of segments that bridge missing samples. */
  get interpolatedCount(): number {
    let count = 0;
    for (let index = 0; index < this.length; index += 1) if (this.interpolated(index)) count += 1;
    return count;
  }

  /** The start colours that a segment has, in the order of their first use. */
  get usedColors(): string[] {
    const used = new Set<string>();
    for (let index = 0; index < this.length; index += 1) used.add(this.color(index));
    return [...used];
  }

  /** The segments that start in `[fromUs, toUs]`. */
  startingIn(fromUs: number, toUs: number): TraceSegments {
    let first = 0;
    while (first < this.length && this.fromUs(first) < fromUs) first += 1;
    let end = first;
    while (end < this.length && this.fromUs(end) <= toUs) end += 1;
    return this.slice(first, end);
  }

  /** The newest segments, which end after `fromUs`. */
  endingAfter(fromUs: number): TraceSegments {
    let first = this.length;
    while (first > 0 && this.toUs(first - 1) > fromUs) first -= 1;
    return this.slice(first);
  }

  /** A view of a part of the segments, without a copy. */
  slice(first: number, end = this.length): TraceSegments {
    return new TraceSegments(
      this.numbers.subarray(first * SEGMENT_STRIDE, end * SEGMENT_STRIDE),
      this.colors,
    );
  }

  /** The same segments in one colour. */
  inColor(color: string): TraceSegments {
    return new TraceSegments(
      this.numbers,
      this.colors.map(() => color),
    );
  }

  /** The segment `index` of both traces has the same values. */
  same(index: number, other: TraceSegments): boolean {
    if (index >= this.length || index >= other.length) return false;
    const start = index * SEGMENT_STRIDE;
    for (let at = start; at < start + 6; at += 1) if (this.numbers[at] !== other.numbers[at]) return false;
    return (
      this.color(index) === other.color(index) &&
      this.endColor(index) === other.endColor(index) &&
      this.interpolated(index) === other.interpolated(index)
    );
  }
}

/** Reads a packed trace of the core and gives its memory back. */
export function unpackTrace(packed: PackedTrace): TraceRender {
  try {
    const { colors, ...state } = JSON.parse(packed.state_json()) as TraceState & { colors: string[] };
    return {
      ...state,
      segments: new TraceSegments(packed.segments(), colors),
      ghost_segments: new TraceSegments(packed.ghost_segments(), colors),
    };
  } finally {
    packed.free();
  }
}

/** The target and the display settings that each core trace has now. */
const styles = new WeakMap<LiveTrace, { target: Target; settings: DisplayPreferences }>();

/**
 * The trace with the display settings, up to the replay playhead `at` (µs),
 * or complete for null. The core reads the target and the settings again
 * only when one of them changes.
 */
export function styledTrace(
  trace: LiveTrace,
  target: Target,
  settings: DisplayPreferences,
  at: number | null,
  centerX: number,
  centerY: number,
): TraceRender {
  const style = styles.get(trace);
  if (style?.target !== target || style.settings !== settings) {
    trace.set_style_json(JSON.stringify(target), JSON.stringify(settings));
    styles.set(trace, { target, settings });
  }
  return unpackTrace(trace.render_styled(centerX, centerY, at ?? -1));
}
