import { describe, expect, it } from 'vitest';
import { shotFace } from './sessionFace';
import type { Target } from './types';

const target = (id: string) => ({ id, name: id, default_projectile_diameter_mm: 4.5 }) as unknown as Target;

describe('fr_mod_008 face of a stored shot', () => {
  const precision = target('precision');
  const faces = [
    { target_id: 'precision', projectile_mm: 5.6, target: precision },
    { target_id: 'rapid', projectile_mm: 5.6, target: target('rapid') },
  ];

  it('uses the face of the shot after a target swap, with its projectile', () => {
    const face = shotFace(precision, faces, { target_id: 'rapid' });
    expect(face.id).toBe('rapid');
    expect(face.default_projectile_diameter_mm).toBe(5.6);
  });

  it('uses the session target without a swap, without a shot and for the first face', () => {
    expect(shotFace(precision, undefined, { target_id: 'precision' })).toBe(precision);
    expect(shotFace(precision, faces, undefined)).toBe(precision);
    expect(shotFace(precision, faces, { target_id: 'precision' })).toBe(precision);
  });
});
