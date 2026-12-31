import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import type { Shot, Snapshot } from '../types';
import { RETRY_MS } from '../useLoad';
import { LaneFeed } from './laneFeed';

const shot = (id: number): Shot => ({
  id,
  number: id + 1,
  t_us: id,
  x_mm: 0,
  y_mm: 0,
  score_int: 9,
  score_tenths: 90 + (id % 10),
  inner_ten: false,
});

/** The session of a lane with `count` shots; a state has only the last 20. */
const session = (count: number, state = true, id = 's1'): Snapshot => {
  const all = Array.from({ length: count }, (_, index) => shot(index));
  const offset = state ? Math.max(0, count - 20) : 0;
  return {
    session_id: id,
    status: 'running',
    title: '',
    target_id: 't',
    input_mode: 'camera',
    elapsed_us: 0,
    shots: all.slice(offset),
    shots_offset: offset,
    shots_revision: count,
  };
};

describe('FR-HUB-009 the shots of a lane', () => {
  let load = vi.fn<() => Promise<Snapshot>>();
  let changed = vi.fn();
  let feed: LaneFeed;
  const state = (value: Snapshot) => feed.accept({ type: 'state', data: value });
  const settle = () => vi.advanceTimersByTimeAsync(0);

  beforeEach(() => {
    vi.useFakeTimers();
    load = vi.fn(() => Promise.resolve(session(60, false)));
    changed = vi.fn();
    feed = new LaneFeed({ load, changed, now: () => 5 });
  });
  afterEach(() => {
    feed.stop();
    vi.useRealTimers();
  });

  it('fr_hub_009_reads_the_older_shots_and_adds_the_new_ones', async () => {
    state(session(60));
    expect(feed.state.shots).toHaveLength(0);
    changed.mockClear();
    await settle();
    expect(changed).toHaveBeenCalled();
    expect(feed.state.shots.map((item) => item.number)).toEqual(
      session(60, false).shots.map((s) => s.number),
    );
    feed.accept({ type: 'shot.created', data: { ...shot(60), index: 60, shots_revision: 61 } });
    state(session(61));
    expect(feed.state.shots).toHaveLength(61);
    expect(feed.state.lastShot?.number).toBe(61);
    expect(load).toHaveBeenCalledTimes(1);
  });

  it('fr_hub_009_reads_the_list_again_after_lost_messages', async () => {
    load.mockResolvedValueOnce(session(60, false)).mockResolvedValueOnce(session(63, false));
    state(session(60));
    await settle();
    feed.accept({ type: 'gap', ch: 'shot' });
    await settle();
    expect(feed.state.shots).toHaveLength(63);
  });

  it('fr_hub_009_tries_again_after_a_failed_read', async () => {
    load.mockRejectedValueOnce(new Error('offline'));
    state(session(60));
    await settle();
    expect(feed.state.shots).toHaveLength(0);
    await vi.advanceTimersByTimeAsync(RETRY_MS);
    expect(feed.state.shots).toHaveLength(60);
  });

  it('fr_hub_009_an_answer_for_the_former_session_does_not_count', async () => {
    let answer: (value: Snapshot) => void = () => undefined;
    load.mockReturnValueOnce(new Promise((resolve) => (answer = resolve)));
    state(session(60));
    state(session(2, true, 's2'));
    answer(session(60, false));
    await settle();
    expect(feed.state.sessionId).toBe('s2');
    expect(feed.state.shots).toHaveLength(2);
    // The list of the new session is still correct for the next shot.
    feed.accept({ type: 'shot.created', data: { ...shot(2), index: 2, shots_revision: 3 } });
    expect(feed.state.shots).toHaveLength(3);
  });

  it('fr_hub_009_no_change_after_the_stop', async () => {
    state(session(60));
    changed.mockClear();
    feed.stop();
    await settle();
    expect(changed).not.toHaveBeenCalled();
  });
});
