import { describe, expect, it } from 'vitest';
import { episodeDuration, replayableEpisodes, type EpisodeRow } from './episodeRows';

const row = (number: number, kind: string, stored: number, metrics: EpisodeRow['metrics']): EpisodeRow => ({
  id: `e${number}`,
  number,
  t_start_us: number * 1_000_000,
  t_end_us: number * 1_000_000 + 2_500_000,
  shot_id: kind === 'shot' ? 's1' : null,
  target_id: 'issf_10m_air_pistol',
  kind,
  stored,
  metrics,
});
const metrics = {
  duration_s: 2.5,
  control_ms: 1000,
  last: { hold_mr_mm: 1.2 },
  steadiest: null,
  whole: { hold_mr_mm: 1.5 },
};

describe('FR-REP-005 episode list', () => {
  it('fr_rep_005 lists only stored non-shot episodes with metrics, in time order', () => {
    const rows = [
      row(3, 'non_shot', 1, metrics),
      row(1, 'shot', 1, null),
      row(2, 'non_shot', 1, metrics),
      row(4, 'non_shot', 0, null),
    ];
    expect(replayableEpisodes(rows).map((episode) => episode.number)).toEqual([2, 3]);
  });

  it('fr_rep_005 formats the duration in seconds', () => {
    expect(episodeDuration(2.5)).toBe('2.5 s');
    expect(episodeDuration(12.04)).toBe('12.0 s');
  });
});
