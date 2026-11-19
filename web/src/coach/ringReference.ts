import { ring_reference_json } from '../../pkg/oosst_wasm';

/** A reference line of the live distance graph (FR-COACH-004). */
export interface RingReference {
  score: number;
  /** The largest distance from the centre that still scores `score`, mm. */
  distance_mm: number;
}

/**
 * The 10-ring and 9-ring reference distances of `target` for the
 * projectile diameter. The core gives them with the scoring thresholds of
 * the shot score (gauging and projectile, FR-SCO-003), so the lines agree
 * with the score of a shot (A2). A target or a projectile that is not
 * valid gives no line.
 */
export function ringReferenceDistances(target: object | null, projectileMm: number): RingReference[] {
  if (!target) return [];
  try {
    return JSON.parse(ring_reference_json(JSON.stringify(target), projectileMm)) as RingReference[];
  } catch {
    return [];
  }
}
