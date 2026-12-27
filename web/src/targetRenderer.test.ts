import { describe, expect, it } from 'vitest';
import { drawSighterMark, drawTargetFace, LOGICAL_SIZE, SIGHTER_MARK } from './targetRenderer';
import type { Target } from './types';

/** A context that records the radius of each filled arc and its colour. */
function recorder() {
  const fills: { r: number; color: string }[] = [];
  let radius = 0;
  const context = {
    fillStyle: '',
    strokeStyle: '',
    lineWidth: 1,
    fillRect: () => undefined,
    beginPath: () => undefined,
    arc: (_x: number, _y: number, r: number) => {
      radius = r;
    },
    fill() {
      fills.push({ r: radius, color: String(this.fillStyle) });
    },
    stroke: () => undefined,
  };
  return { context: context as unknown as CanvasRenderingContext2D, fills };
}

const target = (dot: boolean): Target => ({
  id: 'custom_any',
  name: 'Custom',
  rings: [
    { score: 10, diameter_mm: 4 },
    { score: 9, diameter_mm: 10 },
  ],
  black: { diameter_mm: 20 },
  inner_ten: { reference_diameter_mm: 2 },
  card: { width_mm: 50, height_mm: 50 },
  default_projectile_diameter_mm: 4.5,
  white_center_dot: dot,
});

const options = { paper: 'paper', showRings: false, showInnerTen: false, showNumbers: false };

describe('FR-SCO-001 target face from the definition', () => {
  it('fr_sco_001_white_centre_dot_follows_the_definition_not_the_id', () => {
    const geometry = { centerX: 0, centerY: 0, scale: 1 };
    const withDot = recorder();
    drawTargetFace(withDot.context, target(true), geometry, options);
    expect(withDot.fills).toEqual([
      { r: 10, color: withDot.fills[0].color },
      { r: 2, color: 'paper' },
    ]);
    const without = recorder();
    drawTargetFace(without.context, target(false), geometry, options);
    expect(without.fills).toHaveLength(1);
  });
});

describe('FR-LIVE-010 sighter mark', () => {
  it('fr_live_010_inverts_a_triangle_in_the_top_right_corner', () => {
    const points: [number, number][] = [];
    const fills: { color: string; mode: string }[] = [];
    const context = {
      fillStyle: '',
      globalCompositeOperation: 'source-over',
      save: () => undefined,
      restore: () => undefined,
      beginPath: () => undefined,
      closePath: () => undefined,
      moveTo: (x: number, y: number) => points.push([x, y]),
      lineTo: (x: number, y: number) => points.push([x, y]),
      fill() {
        fills.push({ color: this.fillStyle, mode: this.globalCompositeOperation });
      },
    };
    drawSighterMark(context as unknown as CanvasRenderingContext2D);
    expect(points).toEqual([
      [LOGICAL_SIZE - SIGHTER_MARK, 0],
      [LOGICAL_SIZE, 0],
      [LOGICAL_SIZE, SIGHTER_MARK],
    ]);
    // White with `difference` gives the inverse colour of each pixel.
    expect(fills).toEqual([{ color: '#ffffff', mode: 'difference' }]);
  });
});
