import { act } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import RangeBar from './RangeBar';
import type { RangeLane } from './rangeModel';

declare global {
  // React's act() environment flag for non-RTL tests.
  var IS_REACT_ACT_ENVIRONMENT: boolean;
}

const lane = (stationId: string, shooterName: string | null = null, inProgress = false): RangeLane => ({
  stationId,
  lane: 1,
  name: stationId,
  sessionId: 'last',
  shooterName,
  inProgress,
});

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
    const read = vi.fn((path: string) => {
      if (path.endsWith('/shooters')) return Promise.resolve(Response.json({ shooters: [] }));
      return Promise.resolve(
        down
          ? Response.json({ message: 'not ready' }, { status: 503 })
          : Response.json([
              { id: 'timed', name: 'Timed', source: 'builtin', start: 'timer' },
              { id: 'free', name: 'Free training', source: 'builtin', start: 'manual' },
              { id: 'own', name: 'Own', source: 'user', start: 'manual' },
            ]),
      );
    });
    vi.stubGlobal('fetch', read);
    const nothing = () => undefined;
    await act(async () => {
      root.render(
        <RangeBar
          selected={[lane('a')]}
          total={1}
          onSelectAll={nothing}
          onClear={nothing}
          onResult={nothing}
        />,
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
          selected={[lane('a'), lane('b')]}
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

  it('fr_hub_005_the_question_of_end_goes_with_the_selection', async () => {
    vi.stubGlobal(
      'fetch',
      vi.fn(() => Promise.resolve(Response.json([]))),
    );
    const nothing = () => undefined;
    const show = (selected: RangeLane[]) =>
      act(async () => {
        root.render(
          <RangeBar
            selected={selected}
            total={2}
            onSelectAll={nothing}
            onClear={nothing}
            onResult={nothing}
          />,
        );
        await vi.advanceTimersByTimeAsync(10);
      });
    const question = 'An ended session cannot continue';
    await show([lane('a')]);
    const end = [...container.querySelectorAll('button')].find((item) => item.textContent === 'End')!;
    act(() => end.click());
    expect(container.textContent).toContain(question);
    await show([]);
    await show([lane('b')]);
    expect(container.textContent).not.toContain(question);
  });

  it('fr_hub_021_a_silent_lane_locks_the_commands_for_1_s_only', async () => {
    const answers: { name: string; resolve: (response: Response) => void }[] = [];
    vi.stubGlobal(
      'fetch',
      vi.fn((path: string, init?: RequestInit) => {
        if (!path.endsWith('/range/command')) return Promise.resolve(Response.json([]));
        const { name } = JSON.parse(String(init?.body)) as { name: string };
        return new Promise<Response>((resolve) => answers.push({ name, resolve }));
      }),
    );
    const nothing = () => undefined;
    const results: string[] = [];
    const wait = (ms: number) => act(() => vi.advanceTimersByTimeAsync(ms));
    const button = (text: string) =>
      [...container.querySelectorAll('button')].find((item) => item.textContent === text)!;
    const status = () => container.querySelector('[role="status"]')?.textContent;
    const answer = async (index: number, applied: number) => {
      const { name, resolve } = answers[index];
      resolve(Response.json({ name, applied, spread_us: null, lanes: [] }));
      await wait(10);
    };
    act(() =>
      root.render(
        <RangeBar
          selected={[lane('a'), lane('b')]}
          total={2}
          onSelectAll={nothing}
          onClear={nothing}
          onResult={(result) => results.push(result.name)}
        />,
      ),
    );
    act(() => button('Start').click());
    await wait(900);
    expect(button('Pause').disabled).toBe(true);
    await wait(200);
    expect(button('Pause').disabled).toBe(false);
    expect(status()).toMatch(/^Start: a lane did not answer yet/);
    act(() => button('Pause').click());
    // The late answer of the first command changes nothing.
    await answer(0, 1);
    expect(results).toEqual([]);
    expect(button('Pause').disabled).toBe(true);
    await answer(1, 1);
    expect(answers.map(({ name }) => name)).toEqual(['session.start', 'session.pause']);
    expect(results).toEqual(['session.pause']);
    expect(status()).toMatch(/^Pause: applied on 1/);
    expect(button('Pause').disabled).toBe(false);
  });

  it('fr_hub_020_the_setup_is_open_only_while_the_lanes_can_get_a_session', async () => {
    vi.stubGlobal(
      'fetch',
      vi.fn(() => Promise.resolve(Response.json([]))),
    );
    document.body.append(container);
    const nothing = () => undefined;
    const setup = async (selected: RangeLane[]) => {
      await act(async () => {
        root.render(
          <RangeBar
            selected={selected}
            total={2}
            onSelectAll={nothing}
            onClear={nothing}
            onResult={nothing}
          />,
        );
        await vi.advanceTimersByTimeAsync(10);
      });
      return container.querySelector<HTMLDetailsElement>('details.hub-range-setup')!;
    };
    const toggle = (details: HTMLDetailsElement) =>
      act(() => {
        details.open = !details.open;
        details.dispatchEvent(new Event('toggle'));
      });
    expect((await setup([])).open).toBe(false);
    expect((await setup([lane('a'), lane('b')])).open).toBe(true);
    // One lane of the selection runs a session.
    const running = [lane('a'), lane('b', null, true)];
    expect((await setup(running)).open).toBe(false);
    // The choice of the user stays until the lanes change.
    toggle(await setup(running));
    expect((await setup(running)).open).toBe(true);
    expect((await setup([lane('a'), lane('b')])).open).toBe(true);
    container.remove();
  });

  it('fr_hub_008_a_new_session_gets_the_name_of_each_lane', async () => {
    const bodies: unknown[] = [];
    vi.stubGlobal(
      'fetch',
      vi.fn((path: string, init?: RequestInit) => {
        if (path.endsWith('/shooters')) {
          return Promise.resolve(Response.json({ shooters: [{ id: '1', name: 'Ana' }] }));
        }
        if (path.endsWith('/presets')) {
          return Promise.resolve(
            Response.json([{ id: 'free', name: 'Free', source: 'builtin', start: 'manual' }]),
          );
        }
        bodies.push(JSON.parse(String(init?.body)));
        return Promise.resolve(Response.json({ name: 'session.new', applied: 2, lanes: [] }));
      }),
    );
    const nothing = () => undefined;
    await act(async () => {
      root.render(
        <RangeBar
          selected={[lane('a', 'Ana'), lane('b')]}
          total={2}
          onSelectAll={nothing}
          onClear={nothing}
          onResult={nothing}
        />,
      );
      await vi.advanceTimersByTimeAsync(10);
    });
    const fields = [...container.querySelectorAll<HTMLInputElement>('.hub-range-shooters input')];
    // The shooter of the last session of the lane is in the field.
    expect(fields.map((field) => field.value)).toEqual(['Ana', '']);
    expect([...container.querySelectorAll('datalist option')].map((o) => o.getAttribute('value'))).toEqual([
      'Ana',
    ]);
    await act(async () => {
      Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value')!.set!.call(fields[1], 'Bor');
      fields[1].dispatchEvent(new Event('input', { bubbles: true }));
      await vi.advanceTimersByTimeAsync(10);
    });
    await act(async () => {
      [...container.querySelectorAll('button')].find((item) => item.textContent === 'New session')!.click();
      await vi.advanceTimersByTimeAsync(10);
    });
    expect(bodies).toEqual([
      {
        station_ids: ['a', 'b'],
        name: 'session.new',
        args: { title: 'Free', preset: 'free', input_mode: 'camera' },
        shooters: { a: 'Ana', b: 'Bor' },
      },
    ]);
  });

  it('fr_hub_017_a_pasted_list_fills_the_lanes', async () => {
    vi.stubGlobal(
      'fetch',
      vi.fn(() => Promise.resolve(Response.json([]))),
    );
    const nothing = () => undefined;
    await act(async () => {
      root.render(
        <RangeBar
          selected={[lane('a', 'Ana'), lane('b')]}
          total={2}
          onSelectAll={nothing}
          onClear={nothing}
          onResult={nothing}
        />,
      );
      await vi.advanceTimersByTimeAsync(10);
    });
    const fields = () => [...container.querySelectorAll<HTMLInputElement>('.hub-range-shooters input')];
    const paste = (text: string) => {
      const event = new Event('paste', { bubbles: true, cancelable: true });
      Object.assign(event, { clipboardData: { getData: () => text } });
      act(() => void fields()[0].dispatchEvent(event));
      return event.defaultPrevented;
    };
    expect(paste('Eva\nFran\nGal')).toBe(true);
    expect(fields().map((field) => field.value)).toEqual(['Eva', 'Fran']);
    expect(container.querySelector('[role="alert"]')?.textContent).toBe('No selected lane for: Gal');
    // One name: the browser does the paste.
    expect(paste('Ana')).toBe(false);
    expect(container.querySelector('[role="alert"]')).toBeNull();
  });
});
