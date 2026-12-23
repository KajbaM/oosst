import { describe, expect, it } from 'vitest';
import apTarget from '../../data/targets/issf_10m_air_pistol.json';
import { withProjectile } from './targetFace';
import type { Target } from './types';

const face = apTarget as unknown as Target;

describe('fr_sco_006 the face with the effective projectile', () => {
  it('takes the projectile of the session', () => {
    expect(withProjectile(face, 5.6)).toEqual({ ...face, default_projectile_diameter_mm: 5.6 });
    expect(face.default_projectile_diameter_mm).toBe(4.5);
  });

  it('keeps the face without a different value', () => {
    expect(withProjectile(face, null)).toBe(face);
    expect(withProjectile(face, undefined)).toBe(face);
    expect(withProjectile(face, 4.5)).toBe(face);
    expect(withProjectile(null, 5.6)).toBeNull();
  });
});
