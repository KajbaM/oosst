import { afterEach, describe, expect, it, vi } from 'vitest';
import { readTraces } from './traceRead';

afterEach(() => vi.unstubAllGlobals());

describe('FR-REP-004 traces of a long session', () => {
  it('reads more shots than one request can have, in the same order', async () => {
    const sizes: number[] = [];
    vi.stubGlobal(
      'fetch',
      vi.fn((path: string) => {
        const url = new URL(path, 'http://station');
        const numbers = (url.searchParams.get('shots') ?? '').split(',').map(Number);
        sizes.push(numbers.length);
        expect(url.searchParams.get('before_ms')).toBe('1000');
        expect(url.searchParams.get('after_ms')).toBe('500');
        return Promise.resolve(Response.json({ traces: numbers.map((number) => ({ number })) }));
      }),
    );
    const numbers = Array.from({ length: 250 }, (_, index) => index + 1);
    const traces = await readTraces('/api/v1/history/sessions/long', numbers, 1000, 500);
    expect(traces.map((trace) => trace.number)).toEqual(numbers);
    expect(Math.max(...sizes)).toBeLessThanOrEqual(200);
  });

  it('sends no request without shots', async () => {
    const fetched = vi.fn();
    vi.stubGlobal('fetch', fetched);
    expect(await readTraces('/api/v1/history/sessions/long', [], 1000, 500)).toEqual([]);
    expect(fetched).not.toHaveBeenCalled();
  });
});
