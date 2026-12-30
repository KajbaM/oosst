import { act, createElement, StrictMode } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { t } from './i18n';
import { RETRY_MS, useLoad, type Loaded } from './useLoad';

declare global {
  // React's act() environment flag for non-RTL tests.
  var IS_REACT_ACT_ENVIRONMENT: boolean;
}

interface Request {
  url: string;
  aborted: () => boolean;
  answer: (value: unknown) => Promise<void>;
  refuse: (message: string) => Promise<void>;
}

let requests: Request[];
let root: Root;

/** The requests that the hook did not abort (StrictMode reads each path two times). */
const open = () => requests.filter((request) => !request.aborted());
const last = () => requests.at(-1)!;

beforeEach(() => {
  globalThis.IS_REACT_ACT_ENVIRONMENT = true;
  vi.useFakeTimers();
  requests = [];
  root = createRoot(document.createElement('div'));
  vi.stubGlobal(
    'fetch',
    (url: string, init?: RequestInit) =>
      new Promise<Response>((done, fail) => {
        const signal = init?.signal;
        signal?.addEventListener('abort', () => fail(new DOMException('aborted', 'AbortError')));
        const send = (response: Response) => act(async () => done(response));
        requests.push({
          url,
          aborted: () => signal?.aborted ?? false,
          answer: (value) => send(Response.json(value)),
          refuse: (message) => send(Response.json({ error: { message } }, { status: 500 })),
        });
      }),
  );
});

afterEach(() => {
  act(() => root.unmount());
  vi.useRealTimers();
  vi.unstubAllGlobals();
});

type Options = Parameters<typeof useLoad<string>>[1];

/** Shows the hook. `seen` has the result of each render, so a test finds one wrong render. */
function mount() {
  const seen: Loaded<string>[] = [];
  function Probe({ path, options }: { path: string | null; options?: Options }) {
    seen.push(useLoad<string>(path, options));
    return null;
  }
  return {
    seen,
    now: () => seen.at(-1)!,
    show: (path: string | null, options?: Options) =>
      act(() => root.render(createElement(StrictMode, null, createElement(Probe, { path, options })))),
  };
}

describe('NFR-USA-009 useLoad', () => {
  it('nfr_usa_009_a_read_loads_and_then_shows_its_data', async () => {
    const view = mount();
    view.show('/a');
    expect(view.now()).toMatchObject({ data: null, error: null, loading: true });
    expect(open().map((request) => request.url)).toEqual(['/a']);
    await last().answer('A');
    expect(view.now()).toMatchObject({ data: 'A', error: null, loading: false });
  });

  it('nfr_usa_009_a_failed_read_ends_loading_and_the_next_good_answer_removes_the_error', async () => {
    const view = mount();
    view.show('/a');
    await last().refuse('no disk');
    expect(view.now()).toMatchObject({ data: null, error: 'no disk', loading: false });
    act(() => void view.now().reload());
    expect(view.now().error).toBe('no disk');
    await last().answer('A');
    expect(view.now()).toMatchObject({ data: 'A', error: null });
  });

  it('nfr_usa_010_a_failed_read_starts_again_until_a_good_answer', async () => {
    const view = mount();
    // A poll that ends with the data does not end with an error.
    view.show('/a', { pollMs: () => null });
    await last().refuse('no disk');
    const failed = requests.length;
    act(() => void vi.advanceTimersByTime(RETRY_MS));
    expect(requests.length).toBe(failed + 1);
    expect(view.now().error).toBe('no disk');
    await last().answer('A');
    expect(view.now()).toMatchObject({ data: 'A', error: null });
    act(() => void vi.advanceTimersByTime(10 * RETRY_MS));
    expect(requests.length).toBe(failed + 1);
  });

  it('nfr_usa_010_a_change_of_a_part_after_a_failed_read_reads_the_data_again', async () => {
    const view = mount();
    view.show('/a', { subject: 's', revision: 1 });
    await last().answer('A');
    view.show('/a', { subject: 's', revision: 2 });
    await last().refuse('no disk');
    const failed = requests.length;
    act(() => view.now().replace((shown) => `${shown}+`));
    expect(view.now().data).toBe('A+');
    expect(requests.length).toBe(failed + 1);
    await last().answer('B');
    expect(view.now()).toMatchObject({ data: 'B', error: null });
  });

  it('nfr_usa_009_no_render_shows_the_data_of_the_former_path', async () => {
    const view = mount();
    view.show('/a');
    await last().answer('A');
    const former = view.seen.length;
    view.show('/b');
    await last().answer('B');
    expect(view.seen.slice(former).map((state) => state.data)).not.toContain('A');
    expect(view.now().data).toBe('B');
  });

  it('nfr_usa_009_a_new_path_aborts_the_former_read', async () => {
    const view = mount();
    view.show('/a');
    const former = last();
    view.show('/b');
    expect(former.aborted()).toBe(true);
    expect(open().map((request) => request.url)).toEqual(['/b']);
    await last().answer('B');
    await former.answer('A');
    expect(view.now().data).toBe('B');
  });

  it('nfr_usa_009_a_new_path_of_the_same_subject_and_a_new_revision_keep_the_data', async () => {
    const view = mount();
    view.show('/s?ms=1', { subject: 's' });
    await last().answer('1');
    view.show('/s?ms=2', { subject: 's' });
    expect(view.now()).toMatchObject({ data: '1', loading: false });
    await last().refuse('busy');
    expect(view.now()).toMatchObject({ data: '1', error: 'busy' });
    view.show('/s?ms=2', { subject: 's', revision: 1 });
    expect(view.now().data).toBe('1');
    await last().answer('2');
    expect(view.now()).toMatchObject({ data: '2', error: null });
  });

  it('nfr_usa_009_a_null_path_reads_nothing', async () => {
    const view = mount();
    view.show(null);
    expect(requests).toHaveLength(0);
    expect(view.now()).toMatchObject({ data: null, error: null, loading: false });
    await act(() => view.now().reload());
    view.now().replace('x');
    view.show('/a');
    await last().answer('A');
    view.show(null);
    expect(view.now()).toMatchObject({ data: null, loading: false });
  });

  it('nfr_usa_009_a_poll_waits_for_the_answer_and_ends_with_the_view', async () => {
    const view = mount();
    view.show('/a', { pollMs: 1000 });
    const first = requests.length;
    act(() => void vi.advanceTimersByTime(5000));
    expect(requests).toHaveLength(first);
    await last().refuse('busy');
    act(() => void vi.advanceTimersByTime(1000));
    expect(requests).toHaveLength(first + 1);
    await last().answer('A');
    view.show(null);
    act(() => void vi.advanceTimersByTime(5000));
    expect(requests).toHaveLength(first + 1);
    expect(vi.getTimerCount()).toBe(0);
  });

  it('nfr_usa_009_a_read_without_an_answer_ends_after_30_s', async () => {
    const view = mount();
    view.show('/a', { pollMs: 1000 });
    await last().answer('A');
    act(() => void vi.advanceTimersByTime(1000));
    const hung = last();
    const count = requests.length;
    await act(() => vi.advanceTimersByTimeAsync(29_999));
    expect(view.now().error).toBeNull();
    await act(() => vi.advanceTimersByTimeAsync(1));
    expect(hung.aborted()).toBe(true);
    expect(view.now()).toMatchObject({ data: 'A', error: t('station.noAnswer') });
    act(() => void vi.advanceTimersByTime(1000));
    expect(requests).toHaveLength(count + 1);
    await last().answer('B');
    expect(view.now()).toMatchObject({ data: 'B', error: null });
  });

  it('nfr_usa_009_the_data_can_end_the_poll', async () => {
    const view = mount();
    view.show('/a', { pollMs: (data) => (data === 'running' ? 1000 : null) });
    await last().answer('running');
    act(() => void vi.advanceTimersByTime(1000));
    await last().refuse('busy');
    expect(vi.getTimerCount()).toBe(1);
    act(() => void vi.advanceTimersByTime(1000));
    await last().answer('ended');
    expect(vi.getTimerCount()).toBe(0);
  });

  it('nfr_usa_009_the_answer_of_a_command_wins_over_a_running_read', async () => {
    const view = mount();
    view.show('/a', { pollMs: 1000 });
    await last().answer('old');
    act(() => void vi.advanceTimersByTime(1000));
    const poll = last();
    act(() => view.now().replace('new'));
    expect(poll.aborted()).toBe(true);
    await poll.answer('old');
    expect(view.now().data).toBe('new');
    // The next poll follows the command.
    expect(vi.getTimerCount()).toBe(1);
  });

  it('nfr_usa_009_a_change_of_a_part_starts_a_running_read_again', async () => {
    const view = mount();
    const read = (path: string, signal: AbortSignal, shown: string | null) =>
      fetch(path, { signal }).then(async (answer) => `${shown ?? ''}${(await answer.json()) as string}`);
    view.show('/a', { read });
    // Without data there is no part to change, but the running read can be older than the command.
    const first = last();
    act(() => view.now().replace((shown) => `${shown}!`));
    expect(first.aborted()).toBe(true);
    await last().answer('A');
    act(() => view.now().replace((shown) => `${shown}!`));
    expect(view.now().data).toBe('A!');
    expect(open()).toHaveLength(1);
    act(() => void view.now().reload());
    const second = last();
    act(() => view.now().replace((shown) => `${shown}?`));
    expect(second.aborted()).toBe(true);
    await last().answer('B');
    expect(view.now().data).toBe('A!?B');
  });

  it('nfr_usa_009_pending_ends_with_the_answer_for_the_new_revision', async () => {
    const view = mount();
    view.show('/a', { revision: 0 });
    expect(view.now().pending).toBe(true);
    await last().answer('A');
    expect(view.now().pending).toBe(false);
    view.show('/a', { revision: 1 });
    expect(view.now()).toMatchObject({ data: 'A', loading: false, pending: true });
    await last().refuse('busy');
    expect(view.now()).toMatchObject({ data: 'A', error: 'busy', pending: false });
  });

  it('nfr_usa_009_a_late_command_of_the_former_subject_does_not_count', async () => {
    const view = mount();
    view.show('/a');
    await last().answer('A');
    const { replace } = view.now();
    view.show('/b');
    await last().answer('B');
    act(() => replace('late'));
    expect(view.now().data).toBe('B');
  });

  it('nfr_usa_009_a_read_of_two_routes_gives_one_answer', async () => {
    const view = mount();
    const read = async (path: string, signal: AbortSignal) => {
      const answers = await Promise.all([`${path}/1`, `${path}/2`].map((url) => fetch(url, { signal })));
      return (await Promise.all(answers.map((answer) => answer.json() as Promise<string>))).join('+');
    };
    view.show('/a', { read });
    expect(open().map((request) => request.url)).toEqual(['/a/1', '/a/2']);
    const [first, second] = open();
    await first.answer('A');
    expect(view.now().loading).toBe(true);
    await second.answer('B');
    expect(view.now().data).toBe('A+B');
  });
});
