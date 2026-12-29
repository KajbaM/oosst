import { act } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import WallDisplay from './WallDisplay';

declare global {
  // React's act() environment flag for non-RTL tests.
  var IS_REACT_ACT_ENVIRONMENT: boolean;
}

describe('FR-HUB-016 wall display', () => {
  let container: HTMLDivElement;
  let root: Root;
  beforeEach(() => {
    globalThis.IS_REACT_ACT_ENVIRONMENT = true;
    vi.useFakeTimers({ now: new Date(2026, 11, 29, 14, 5, 58) });
    container = document.createElement('div');
    document.body.append(container);
    root = createRoot(container);
  });
  afterEach(() => {
    act(() => root.unmount());
    container.remove();
    vi.useRealTimers();
  });

  it('shows the title and a clock that runs, and closes with Escape', () => {
    const close = vi.fn();
    act(() =>
      root.render(
        <WallDisplay title="Results, today" onClose={close}>
          list
        </WallDisplay>,
      ),
    );
    const clock = () => container.querySelector('time')?.textContent;
    const before = clock();
    expect(container.textContent).toContain('Results, today');
    act(() => vi.advanceTimersByTime(3_000));
    expect(clock()).not.toBe(before);
    act(() => void window.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape' })));
    expect(close).toHaveBeenCalledTimes(1);
  });
});
