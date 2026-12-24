import { describe, expect, it } from 'vitest';
import { CLOCK_WARN_MS, clockBanner, clockDifference } from './stationClock';

const MIN = 60_000;
const DAY = 24 * 60 * MIN;

describe('station clock (FR-UI-004)', () => {
  it('fr_ui_004_an_answer_between_request_and_response_is_no_difference', () => {
    expect(clockDifference(1_000, 900, 1_100)).toBe(0);
    // The computer slept for an hour during the request.
    expect(clockDifference(1_000, 900, 900 + 60 * MIN)).toBe(0);
    expect(clockDifference(1_000 + 60 * MIN, 1_000, 1_000 + 60 * MIN)).toBe(0);
    expect(clockDifference(1_000, 5_000, 5_100)).toBe(-4_000);
    expect(clockDifference(9_000, 5_000, 5_100)).toBe(3_900);
  });

  it('fr_ui_004_a_small_difference_shows_no_banner', () => {
    expect(clockBanner(null)).toBeNull();
    expect(clockBanner(0)).toBeNull();
    expect(clockBanner(CLOCK_WARN_MS - 1)).toBeNull();
    expect(clockBanner(-CLOCK_WARN_MS + 1)).toBeNull();
  });

  it('fr_ui_004_the_banner_tells_the_direction_and_the_size', () => {
    const text = (ms: number) => clockBanner(ms)?.text;
    expect(clockBanner(-3 * DAY)).toMatchObject({ id: 'clock', tone: 'warn' });
    expect(text(-3 * DAY)).toContain('3 days behind');
    expect(text(5 * MIN)).toContain('5 min ahead');
    expect(text(-5 * 60 * MIN)).toContain('5 h behind');
  });

  it('fr_ui_004_a_hidden_banner_stays_hidden_at_the_next_poll', () => {
    // The difference of two polls changes by some milliseconds only.
    expect(clockBanner(-3 * DAY - 40)?.text).toBe(clockBanner(-3 * DAY + 40)?.text);
  });
});
