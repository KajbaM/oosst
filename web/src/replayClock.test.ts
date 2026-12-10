import { describe, expect, it } from 'vitest';
import { playheadAt } from './replayClock';

describe('playheadAt (FR-REP-002)', () => {
  it('fr_rep_002_moves_the_playhead_with_the_elapsed_time_and_the_speed', () => {
    expect(playheadAt(1_500_000, 1000, 1100, 1)).toBe(1_600_000);
    expect(playheadAt(1_500_000, 1000, 1100, 0.1)).toBe(1_510_000);
  });

  it('fr_rep_002_frame_time_before_the_start_keeps_the_playhead_at_the_origin', () => {
    expect(playheadAt(1_500_000, 2000, 1426, 1)).toBe(1_500_000);
  });
});
