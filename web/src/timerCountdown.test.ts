import { describe, expect, it } from 'vitest';
import { advanceTimer, countdownText } from './timerCountdown';
import type { TimerView } from './types';

const view: TimerView = {
  status: 'running',
  label: 'Match',
  elapsed_us: 0,
  remaining_us: 10_400_000,
  timer_running: true,
  active_us: 0,
  preview: false,
  sighter: false,
  shots_left: 5,
  window: { series_index: 1, cycle: 0, open: true, remaining_us: 2_000_000 },
};

describe('timer bar (FR-LIVE-005, docs/13 §5.1)', () => {
  it('fr_live_005_countdown_shows_tenths_under_10_s', () => {
    expect(countdownText(4_500_000_000)).toBe('75:00');
    expect(countdownText(61_900_000)).toBe('01:01');
    expect(countdownText(10_000_000)).toBe('00:10');
    expect(countdownText(9_999_999)).toBe('09.9');
    expect(countdownText(9_400_000)).toBe('09.4');
    expect(countdownText(450_000)).toBe('00.4');
    expect(countdownText(0)).toBe('00.0');
    expect(countdownText(-1)).toBe('00.0');
  });

  it('fr_live_005_countdown_advances_between_station_views', () => {
    const later = advanceTimer(view, 600);
    expect(later.remaining_us).toBe(9_800_000);
    expect(countdownText(later.remaining_us ?? 0)).toBe('09.8');
    expect(later.window).toEqual({ ...view.window, remaining_us: 1_400_000 });
    // The client never counts below 0 and does not change the window state.
    expect(advanceTimer(view, 60_000).window).toEqual({ ...view.window, remaining_us: 0 });
    expect(advanceTimer(view, 60_000).remaining_us).toBe(0);
    // A stopped timer (pause) does not move.
    const paused = { ...view, timer_running: false };
    expect(advanceTimer(paused, 600)).toBe(paused);
    expect(advanceTimer(view, -5)).toEqual(view);
  });
});
