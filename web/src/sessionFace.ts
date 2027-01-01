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

/**
 * The shots on the face `targetId`, for a view that draws one face. A shot
 * on another face has the coordinates of that face, so the view leaves it
 * out. A session without a target swap has no `faces`: it gives all shots.
 */
export function shotsOnFace(shots: Shot[], faces: Snapshot['faces'], targetId: string): Shot[] {
  return faces?.length ? shots.filter((shot) => (shot.target_id ?? targetId) === targetId) : shots;
}

/**
 * The shots for the group values of a scope (FR-MET-004, docs/11 §4): the
 * shots on the face of the last shot. `name` is the name of this face when
 * the scope also has shots on another face, else null.
 */
export function groupScope(shots: Shot[], faces: Snapshot['faces']): { name: string | null; shots: Shot[] } {
  const last = faces?.find((face) => face.target_id === shots.at(-1)?.target_id);
  const members = last ? shotsOnFace(shots, faces, last.target_id) : shots;
  return { name: last && members.length < shots.length ? last.target.name : null, shots: members };
}

/**
 * The faces of a session with their shots, for a drawing of all `shots`:
 * one entry per face that has shots, the first face first. A session
 * without a target swap gives the session target with all shots.
 */
export function faceGroups(
  sessionTarget: Target,
  faces: Snapshot['faces'],
  shots: Shot[],
): { target: Target; shots: Shot[] }[] {
  const groups = (faces ?? []).map((face) => ({
    target: shotFace(sessionTarget, faces, { target_id: face.target_id }),
    shots: shotsOnFace(shots, faces, face.target_id),
  }));
  const used = groups.filter((group) => group.shots.length > 0);
  return used.length ? used : [{ target: sessionTarget, shots }];
}
