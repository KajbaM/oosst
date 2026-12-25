import { describe, expect, it } from 'vitest';
import { pushAim, retractAim, type AimSink, type RetractSink } from './liveAim';
import { drawSegments } from './targetRenderer';
import { TraceSegments } from './traceSegments';
import type { TraceSegment } from './types';

/** `INTERP_JOIN` (bit 12) plus `VALID` (bit 0), docs/08 §8.1. */
const JOINED = 0x1001;

function point(t_us: number, x_mm: number) {
  return { t_us, seq: t_us, x_mm, y_mm: 0, break_before: false };
}

describe('FR-DET-010 interpolated joins', () => {
  it('fr_det_010_join_is_dashed', () => {
    const pushed: number[][] = [];
    const sink: AimSink = { push_sample_flags: (...args) => pushed.push(args) };
    expect(
      pushAim(sink, { type: 'aim', seq: 7, t_us: 30_000, data: { x_mm: 1, y_mm: 2, flags: JOINED } }),
    ).toBe(true);
    expect(pushAim(sink, { type: 'aim', seq: 8, t_us: 40_000, data: { x_mm: 1, y_mm: 2 } })).toBe(true);
    expect(pushAim(sink, { type: 'aim', seq: 9, data: { x_mm: 1, y_mm: 2 } })).toBe(false);
    expect(pushed).toEqual([
      [1, 2, 30_000, 7, JOINED],
      [1, 2, 40_000, 8, 0],
    ]);

    // The core marks the flagged join as interpolated; the renderer dashes it.
    const dashes: number[][] = [];
    const strokes: number[][][] = [];
    let current: number[] = [];
    const context = {
      beginPath: () => undefined,
      moveTo: () => undefined,
      lineTo: () => undefined,
      setLineDash: (dash: number[]) => {
        current = dash;
        dashes.push(dash);
      },
      stroke: () => strokes.push([current]),
    } as unknown as CanvasRenderingContext2D;
    const segments: TraceSegment[] = [
      { from: point(0, 0), to: point(30_000, 1), color: '#29a34a', interpolated: true },
      { from: point(30_000, 1), to: point(40_000, 2), color: '#29a34a' },
    ];
    drawSegments(context, { centerX: 0, centerY: 0, scale: 1 }, TraceSegments.of(segments), {
      lineWidth: 2,
      fade: false,
      interpolated: 'dashed',
    });
    expect(strokes).toHaveLength(2);
    expect(strokes[0][0].length).toBeGreaterThan(0);
    expect(strokes[1][0]).toEqual([]);
    expect(dashes.at(-1)).toEqual([]);
  });
});

/** `PROVISIONAL` (bit 13) plus `VALID` (bit 0), docs/08 §8.1. */
const PROVISIONAL = 0x2001;

describe('FR-DET-009 provisional samples', () => {
  it('fr_det_009_retracted_sample_is_removed', () => {
    const points = new Map<number, number>();
    const trace: AimSink & RetractSink = {
      push_sample_flags: (x_mm, _y_mm, _t_us, seq) => void points.set(seq, x_mm),
      retract_sample: (seq) => points.delete(seq),
    };
    for (const seq of [1, 2, 3]) {
      const x_mm = seq === 2 ? 9 : seq;
      const data = { x_mm, y_mm: 0, flags: PROVISIONAL, provisional: true };
      expect(pushAim(trace, { type: 'aim', ch: 'aim', seq, t_us: seq * 10_000, data })).toBe(true);
    }
    const retract = {
      type: 'aim.retract',
      ch: 'aim.retract',
      seq: 1,
      t_us: 20_000,
      data: { seq: 2, t_us: 20_000 },
    };
    expect(retractAim(trace, retract)).toBe(true);
    expect([...points.entries()]).toEqual([
      [1, 1],
      [3, 3],
    ]);
    // A second retraction or a malformed one changes nothing.
    expect(retractAim(trace, retract)).toBe(false);
    expect(retractAim(trace, { type: 'aim.retract', data: { seq: '3' } })).toBe(false);
    expect(retractAim(trace, { type: 'aim', data: { seq: 3 } })).toBe(false);
    expect(points.size).toBe(2);
  });
});
