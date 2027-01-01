import { t } from './i18n';

/**
 * The non-shot episodes of a stored session for the History Episodes panel
 * (FR-REP-005, docs/13 §6.1): the rows of `GET /api/v1/sessions/{id}/episodes`.
 */
export interface EpisodeRow {
  id: string;
  number: number;
  t_start_us: number;
  t_end_us: number;
  shot_id: string | null;
  /** The target of the episode: after a target swap, the later face. */
  target_id: string;
  kind: string;
  stored: number | boolean;
  /** FR-MET-008 hold metrics; `null` for shot episodes and unstored ones. */
  metrics: {
    duration_s: number;
    /** C: the length of the windows `last` and `steadiest`. */
    control_ms: number;
    last: Record<string, number | boolean | null>;
    /** The C ms with the smallest hold radius; `null` for a short episode. */
    steadiest: Record<string, number | boolean | null> | null;
    whole: Record<string, number | boolean | null>;
  } | null;
}

/** The stored non-shot episodes with metrics, in time order. */
export function replayableEpisodes(rows: EpisodeRow[]): EpisodeRow[] {
  return rows
    .filter((row) => row.kind === 'non_shot' && Boolean(row.stored) && row.metrics !== null)
    .sort((a, b) => a.t_start_us - b.t_start_us);
}

/** The duration of an episode, for example "2.5 s". */
export function episodeDuration(seconds: number): string {
  return t('episodes.seconds', { value: seconds.toFixed(1) });
}
