import { formatScore } from './score';
import { enumCodec, useViewSetting } from './viewSettings';

/**
 * Decimal or integer score display of this browser (FR-SCO-010, docs/13 §1,
 * shortcut D). Each score of the UI follows it, except the values that need
 * the tenths (docs/13 §1.3). `display.score_mode` is `null` in the schema:
 * the session's totals mode, which is decimal until sessions carry their own
 * mode.
 */
export const SCORE_MODES = ['decimal', 'integer'] as const;
export type ScoreMode = (typeof SCORE_MODES)[number];
const codec = enumCodec<ScoreMode>(SCORE_MODES);

export function useScoreMode() {
  return useViewSetting<ScoreMode>('live', 'score_mode', codec, 'decimal');
}

/**
 * A score or a total in tenths. In the integer mode the core gives ten times
 * the whole points (`score_mode` of `session_statistics_json`), so this
 * function removes no part of a value.
 */
export function formatTenths(tenths: number, mode: ScoreMode): string {
  return mode === 'integer' ? String(Math.round(tenths / 10)) : formatScore(tenths);
}

/** The score of a shot in tenths for a chart: whole points in the integer mode. */
export function shotTenths(shot: { score_tenths: number; score_int: number }, mode: ScoreMode): number {
  return mode === 'integer' ? shot.score_int * 10 : shot.score_tenths;
}

export function formatShotScore(shot: { score_tenths: number; score_int: number }, mode: ScoreMode): string {
  return mode === 'integer' ? String(shot.score_int) : formatScore(shot.score_tenths);
}

export function formatTotal(total: { total_tenths: number; total_int: number }, mode: ScoreMode): string {
  return mode === 'integer' ? String(total.total_int) : formatScore(total.total_tenths);
}
