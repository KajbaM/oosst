import { act, createElement, StrictMode } from 'react';
import { createRoot } from 'react-dom/client';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { useLatest } from './useLatest';
import { useNow } from './useNow';

declare global {
  // React's act() environment flag for non-RTL tests.
  var IS_REACT_ACT_ENVIRONMENT: boolean;
}

const host = document.createElement('div');

function mount() {
  const root = createRoot(host);
  return {
    render: (element: React.ReactElement) => act(() => root.render(createElement(StrictMode, null, element))),
    unmount: () => act(() => root.unmount()),
  };
}

beforeEach(() => {
  globalThis.IS_REACT_ACT_ENVIRONMENT = true;
  vi.useFakeTimers({ now: 1_000_000 });
});
afterEach(() => vi.useRealTimers());

describe('render hooks', () => {
  it('FR-UI-001 useNow changes each second without another render, and stops its timer', () => {
    const Clock = () => createElement('p', null, String(useNow()));
    const view = mount();
    view.render(createElement(Clock));
    expect(host.textContent).toBe('1000000');
    act(() => vi.advanceTimersByTime(3_000));
    expect(host.textContent).toBe('1003000');
    view.unmount();
    expect(vi.getTimerCount()).toBe(0);
  });

  it('useLatest gives a callback the value of the last render', () => {
    const seen: number[] = [];
    let read = () => 0;
    const Reader = ({ value }: { value: number }) => {
      const latest = useLatest(value);
      read = () => latest.current;
      return null;
    };
    const view = mount();
    view.render(createElement(Reader, { value: 1 }));
    const first = read;
    seen.push(first());
    view.render(createElement(Reader, { value: 2 }));
    seen.push(first());
    expect(seen).toEqual([1, 2]);
    view.unmount();
  });
});
