import { session_highlights_json } from '../../pkg/oosst_wasm';
import type { MetricValues } from '../analysisPreferences';
import { t, tCount, type MessageKey } from '../i18n';
import type { ProgressEntry } from '../progressData';
import { formatTenths, type ScoreMode } from '../scoreMode';
import type { Shot, Snapshot } from '../types';

/**
 * The words of the session highlights (FR-REP-010). The core finds and
 * sorts them (`oosst_core::highlights`, A2); this module only formats them.
 */

export type HighlightKind =
  | 'best_average_ever'
  | 'best_series_ever'
  | 'perfect_shot'
  | 'best_shot'
  | 'tens_in_a_row'
  | 'each_shot_at_least'
  | 'tens'
  | 'inner_tens'
  | 'best_series'
  | 'average'
  | 'total'
  | 'hold'
  | 'strong_finish'
  | 'shots';

export interface Highlight {
  kind: HighlightKind;
  value: number;
  /** A score in whole points, in tenths; `null` for a fact that is no score. */
  points: number | null;
  /** The core selects this fact for the image. */
  automatic: boolean;
}

/** The scores of the image: the tenths, the whole points, or both. */
export type ShareScores = ScoreMode | 'both';

export interface Highlights {
  /** All facts of the session, the strongest one first. */
  highlights: Highlight[];
  /** The record number of the best shot. */
  best_shot: number;
  best_tenths: number;
}

/**
 * The highlights of a session, or `null` when it has no shot. In the
 * integer mode they are the ones of integer scoring (FR-SCO-010).
 */
export function sessionHighlights(
  sessionId: string,
  shots: Shot[],
  rows: { number: number; metrics: MetricValues }[],
  history: ProgressEntry[],
  scoreMode: ScoreMode,
): Highlights | null {
  const answer = JSON.parse(
    session_highlights_json(
      JSON.stringify({ session_id: sessionId, shots, rows, history, score_mode: scoreMode }),
    ),
  ) as { ok: true; result: Highlights | null } | { ok: false; message: string };
  if (!answer.ok) throw new Error(answer.message);
  return answer.result;
}

function valueText(kind: HighlightKind, value: number, mode: ScoreMode): string {
  switch (kind) {
    case 'best_average_ever':
    case 'average':
      return (value / 10).toFixed(2);
    case 'best_series_ever':
    case 'best_series':
    case 'perfect_shot':
    case 'best_shot':
    case 'total':
      return formatTenths(value, mode);
    case 'strong_finish':
      return `+${(value / 10).toFixed(1)}`;
    case 'each_shot_at_least':
      return `${value}+`;
    case 'hold':
      return `${value.toFixed(0)} %`;
    default:
      return String(value);
  }
}

/** The words after the number. One ten is "1 ten" and not "1 tens" (NFR-I18N-001). */
function labelText(kind: HighlightKind, value: number): string {
  if (kind === 'tens' || kind === 'inner_tens' || kind === 'shots')
    return tCount(`share.highlight.${kind}`, value, {});
  return t(`share.highlight.${kind}` satisfies MessageKey);
}

/** The number and the words of a highlight, for example "7" and "tens in a row". */
export function highlightText(
  { kind, value, points }: Highlight,
  scores: ShareScores,
): { value: string; label: string } {
  const main = valueText(kind, value, scores === 'integer' ? 'integer' : 'decimal');
  return {
    value:
      scores === 'both' && points !== null
        ? t('share.bothValues', { decimal: main, integer: valueText(kind, points, 'integer') })
        : main,
    label: labelText(kind, value),
  };
}

/** How the shots were fired. An image of the simulator must not look like training. */
export function fireText(snapshot: Snapshot): string | null {
  if (snapshot.input_mode === 'simulator') return t('share.fire.simulator');
  switch (snapshot.fire_mode) {
    case 'dry':
      return t('share.fire.dry');
    case 'mixed':
      return t('share.fire.mixed');
    case 'air':
    case 'cartridge':
      return t('share.fire.live');
    default:
      return null;
  }
}
