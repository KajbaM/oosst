import type { FireKind } from './audioDetection';
import type { Shot } from './types';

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
 * The shot delay of `kind` that the open session used (FR-PAR-014). The
 * station gives it: its own delays, else the settings of the session.
 */
export function storedShotDelay(
  detail: { shot_delays_us?: Readonly<Record<FireKind, number>> },
  kind: FireKind,
): number {
  return detail.shot_delays_us?.[kind] ?? 0;
}
