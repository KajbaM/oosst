import { act } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import RangeBar from './RangeBar';

declare global {
  // React's act() environment flag for non-RTL tests.
  var IS_REACT_ACT_ENVIRONMENT: boolean;
}

describe('FR-HUB-005 presets of the range bar', () => {
  let container: HTMLDivElement;
  let root: Root;

  beforeEach(() => {
    globalThis.IS_REACT_ACT_ENVIRONMENT = true;
    vi.useFakeTimers();
    container = document.createElement('div');
    root = createRoot(container);
  });

  afterEach(() => {
    act(() => root.unmount());
    vi.useRealTimers();
    vi.unstubAllGlobals();
  });

  it('fr_hub_005_the_range_bar_reads_the_presets_again_after_a_failed_read', async () => {
    let down = true;
    const read = vi.fn(() =>
      Promise.resolve(
        down
          ? Response.json({ message: 'not ready' }, { status: 503 })
          : Response.json([
              { id: 'timed', name: 'Timed', source: 'builtin', start: 'timer' },
              { id: 'free', name: 'Free training', source: 'builtin', start: 'manual' },
              { id: 'own', name: 'Own', source: 'user', start: 'manual' },
            ]),
      ),
    );
    vi.stubGlobal('fetch', read);
    const nothing = () => undefined;
    await act(async () => {
      root.render(
        <RangeBar selected={['a']} total={1} onSelectAll={nothing} onClear={nothing} onResult={nothing} />,
      );
      await vi.advanceTimersByTimeAsync(10);
    });
    const select = container.querySelector('select')!;
    expect(select.options).toHaveLength(0);
    expect(container.querySelector('[role="alert"]')?.textContent).toContain('not ready');
    down = false;
    await act(() => vi.advanceTimersByTimeAsync(6_000));
    // Only the built-in presets are on each station.
    expect([...select.options].map((option) => option.value)).toEqual(['timed', 'free']);
    expect(select.value).toBe('free');
    expect(container.querySelector('[role="alert"]')).toBeNull();
    // A good answer ends the reads.
    const reads = read.mock.calls.length;
    await act(() => vi.advanceTimersByTimeAsync(20_000));
    expect(read).toHaveBeenCalledTimes(reads);
  });

  it('fr_hub_005_end_asks_first', async () => {
    const commands: string[] = [];
    vi.stubGlobal(
      'fetch',
      vi.fn((path: string, init?: RequestInit) => {
        if (!path.endsWith('/range/command')) return Promise.resolve(Response.json([]));
        commands.push(String(init?.body));
        return Promise.resolve(Response.json({ name: 'session.end', applied: 2, lanes: [] }));
      }),
    );
    const nothing = () => undefined;
    const click = async (text: string) => {
      const button = [...container.querySelectorAll('button')].find((item) => item.textContent === text);
      expect(button, text).toBeDefined();
      await act(async () => {
        button!.click();
        await vi.advanceTimersByTimeAsync(10);
      });
    };
    await act(async () => {
      root.render(
        <RangeBar
          selected={['a', 'b']}
          total={2}
          onSelectAll={nothing}
          onClear={nothing}
          onResult={nothing}
        />,
      );
      await vi.advanceTimersByTimeAsync(10);
    });
    await click('End');
    await click('Cancel');
    expect(commands).toEqual([]);
    await click('End');
    await click('End the selected lanes (2)');
    expect(commands.map((body) => (JSON.parse(body) as { name: string }).name)).toEqual(['session.end']);
    expect(container.textContent).not.toContain('An ended session cannot continue');
  });
});
