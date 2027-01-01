import { describe, expect, it } from 'vitest';
import { groupScope, shotFace, shotsOnFace } from './sessionFace';
import type { Shot, Target } from './types';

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

  it('gives the shots on one face, and all shots without a swap', () => {
    const shots = ['precision', 'precision', 'rapid', undefined].map(
      (target_id, index) => ({ number: index + 1, target_id }) as Shot,
    );
    const numbers = (id: string, list?: typeof faces) =>
      shotsOnFace(shots, list, id).map((shot) => shot.number);
    expect(numbers('precision', faces)).toEqual([1, 2, 4]);
    expect(numbers('rapid', faces)).toEqual([3, 4]);
    expect(numbers('rapid')).toEqual([1, 2, 3, 4]);
  });

  it('fr_met_004 takes the group values from the target of the last shot', () => {
    const shots = ['precision', 'precision', 'rapid'].map(
      (target_id, index) => ({ number: index + 1, target_id }) as Shot,
    );
    expect(groupScope(shots, faces)).toEqual({ name: 'rapid', shots: [shots[2]] });
    expect(groupScope(shots.slice(0, 2), faces)).toEqual({ name: null, shots: shots.slice(0, 2) });
    expect(groupScope(shots, undefined)).toEqual({ name: null, shots });
    expect(groupScope([], faces)).toEqual({ name: null, shots: [] });
  });
});
