import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { RETRY_MS } from '../useLoad';
import { stationMode } from './stationMode';

describe('NFR-USA-010 the page of a hub or of a station', () => {
  beforeEach(() => {
    vi.useFakeTimers();
  });
  afterEach(() => {
    vi.useRealTimers();
    vi.unstubAllGlobals();
  });

  it('nfr_usa_010_a_failed_read_of_the_mode_does_not_show_the_other_page', async () => {
    const answers = [
      () => Promise.reject(new TypeError('no connection')),
      () => Promise.resolve(new Response('starts', { status: 503 })),
      () => Promise.resolve(Response.json({ mode: 'hub' })),
    ];
    vi.stubGlobal(
      'fetch',
      vi.fn(() => answers.shift()!()),
    );
    const waiting = vi.fn();
    const shown = vi.fn();
    void stationMode(waiting).then(shown);
    await vi.advanceTimersByTimeAsync(RETRY_MS);
    expect(waiting).toHaveBeenCalledTimes(2);
    expect(shown).not.toHaveBeenCalled();
    await vi.advanceTimersByTimeAsync(RETRY_MS);
    expect(shown).toHaveBeenCalledExactlyOnceWith('hub');
  });

  it('a station without the field `mode` has the normal page', async () => {
    vi.stubGlobal(
      'fetch',
      vi.fn(() => Promise.resolve(Response.json({}))),
    );
    expect(await stationMode(vi.fn())).toBe('station');
  });
});
