import type { Target } from './types';

/**
 * The target face with the effective projectile diameter of a session
 * (FR-SCO-006), as `Target::with_projectile` in the core. The shot markers,
 * the correction preview and the zone colours read the diameter from the
 * target. Without a value, the face keeps its default.
 */
export function withProjectile(
  target: Target | null,
  projectileMm: number | null | undefined,
): Target | null {
  if (!target || projectileMm == null || projectileMm === target.default_projectile_diameter_mm)
    return target;
  return { ...target, default_projectile_diameter_mm: projectileMm };
}
