import { describe, expect, it } from 'vitest';
import { previewTransform } from './previewOrientation';

const upright = { rotate: 0, mirror_h: false, mirror_v: false, roll_deg: 0 };

describe('FR-CAL-002 preview orientation (docs/10 §3)', () => {
  it('leaves the raw image as it is for the default orientation', () => {
    expect(previewTransform(upright, 640, 480)).toBe('rotate(0deg) scale(1, 1)');
  });

  it('mirrors first, then rotates clockwise and turns by the roll', () => {
    expect(previewTransform({ ...upright, rotate: 180, mirror_h: true }, 640, 480)).toBe(
      'rotate(180deg) scale(-1, 1)',
    );
    expect(previewTransform({ ...upright, rotate: 0, mirror_v: true, roll_deg: -2.5 }, 640, 480)).toBe(
      'rotate(-2.5deg) scale(1, -1)',
    );
  });

  it('shrinks a quarter turn so that the turned image fits the frame', () => {
    expect(previewTransform({ ...upright, rotate: 90, roll_deg: 5 }, 640, 480)).toBe(
      'rotate(95deg) scale(0.75, 0.75)',
    );
    expect(previewTransform({ ...upright, rotate: 270 }, 480, 640)).toBe('rotate(270deg) scale(0.75, 0.75)');
  });
});
