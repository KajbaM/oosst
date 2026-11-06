import { formatScore } from './score';
import { enumCodec, useViewSetting } from './viewSettings';

/**
 * Decimal or integer score display of this browser (docs/13 §1, shortcut D).
 * `display.score_mode` is `null` in the schema: the session's totals mode,
 * which is decimal until sessions carry their own mode.
 */
export type ScoreMode = 'decimal' | 'integer';
const codec = enumCodec<ScoreMode>(['decimal', 'integer']);

export function useScoreMode() {
  return useViewSetting<ScoreMode>('live', 'score_mode', codec, 'decimal');
}

export function formatShotScore(shot: { score_tenths: number; score_int: number }, mode: ScoreMode): string {
  return mode === 'integer' ? String(shot.score_int) : formatScore(shot.score_tenths);
}

export function formatTotal(total: { total_tenths: number; total_int: number }, mode: ScoreMode): string {
  return mode === 'integer' ? String(total.total_int) : formatScore(total.total_tenths);
}
