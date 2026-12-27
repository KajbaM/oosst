import { session_highlights_json } from '../../pkg/oosst_wasm';
import type { MetricValues } from '../analysisPreferences';
import { t, type MessageKey } from '../i18n';
import type { ProgressEntry } from '../progressData';
import { formatScore } from '../score';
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
  | 'hold'
  | 'strong_finish'
  | 'shots';

export interface Highlight {
  kind: HighlightKind;
  value: number;
}

export interface Highlights {
  highlights: Highlight[];
  /** The record number of the best shot. */
  best_shot: number;
  best_tenths: number;
}

/** The highlights of a session, or `null` when it has no shot. */
export function sessionHighlights(
  sessionId: string,
  shots: Shot[],
  rows: { number: number; metrics: MetricValues }[],
  history: ProgressEntry[],
): Highlights | null {
  const answer = JSON.parse(
    session_highlights_json(JSON.stringify({ session_id: sessionId, shots, rows, history })),
  ) as { ok: true; result: Highlights | null } | { ok: false; message: string };
  if (!answer.ok) throw new Error(answer.message);
  return answer.result;
}

function valueText({ kind, value }: Highlight): string {
  switch (kind) {
    case 'best_average_ever':
    case 'average':
      return (value / 10).toFixed(2);
    case 'best_series_ever':
    case 'best_series':
    case 'perfect_shot':
    case 'best_shot':
      return formatScore(value);
    case 'strong_finish':
      return `+${formatScore(value)}`;
    case 'each_shot_at_least':
      return `${value}+`;
    case 'hold':
      return `${value.toFixed(0)} %`;
    default:
      return String(value);
  }
}

/** The number and the words of a highlight, for example "7" and "tens in a row". */
export function highlightText(highlight: Highlight): { value: string; label: string } {
  return {
    value: valueText(highlight),
    label: t(`share.highlight.${highlight.kind}` satisfies MessageKey),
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
