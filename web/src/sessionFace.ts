import type { Shot, Snapshot, Target } from './types';

/**
 * The target face that `shot` was shot on (docs/12 §3.4). A session with a
 * target swap has each face in `faces`, with its effective projectile
 * diameter. Without a swap, or without a shot, it is the session target.
 */
export function shotFace(
  sessionTarget: Target,
  faces: Snapshot['faces'],
  shot: Pick<Shot, 'target_id'> | undefined,
): Target {
  const face = faces?.find((item) => item.target_id === shot?.target_id);
  if (!face || face.target_id === sessionTarget.id) return sessionTarget;
  return { ...face.target, default_projectile_diameter_mm: face.projectile_mm };
}
