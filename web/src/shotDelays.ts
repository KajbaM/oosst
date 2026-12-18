import type { FireKind } from './audioDetection';
import type { Shot, Snapshot } from './types';

/** The order of the History delay inputs: as on the Sound page (FR-SHOT-007). */
const ORDER: readonly FireKind[] = ['live', 'dry'];

/**
 * The fire kind of a stored shot (FR-SHOT-015): `dry` for the fire mode
 * `dry`, else `live`. The station reads a shot without a fire mode as
 * live, as the delay change does (FR-PAR-014).
 */
export function shotFireKind(shot: Pick<Shot, 'fire_mode'>): FireKind {
  return shot.fire_mode === 'dry' ? 'dry' : 'live';
}

/** The fire kinds of the shots of a session: one History delay input each (FR-PAR-014). */
export function sessionFireKinds(shots: readonly Pick<Shot, 'fire_mode'>[]): FireKind[] {
  const kinds = new Set(shots.map(shotFireKind));
  return ORDER.filter((kind) => kinds.has(kind));
}

/**
 * The stored shot delay of `kind`: `shot_delays_us`, else the one delay
 * `shot_delay_us` of an older session, else 0 (FR-PAR-014 "Older session
 * with one delay").
 */
export function storedShotDelay(
  snapshot: Pick<Snapshot, 'shot_delay_us' | 'shot_delays_us'>,
  kind: FireKind,
): number {
  return snapshot.shot_delays_us?.[kind] ?? snapshot.shot_delay_us ?? 0;
}
