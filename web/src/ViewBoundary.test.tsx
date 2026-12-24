import { act } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import ViewBoundary from './ViewBoundary';

declare global {
  // React's act() environment flag for non-RTL tests.
  var IS_REACT_ACT_ENVIRONMENT: boolean;
}

describe('NFR-REL-007 an error of one part', () => {
  let container: HTMLDivElement;
  let root: Root;
  let broken = true;
  const Part = () => {
    if (broken) throw new Error('no shots');
    return <p>part</p>;
  };

  beforeEach(() => {
    globalThis.IS_REACT_ACT_ENVIRONMENT = true;
    broken = true;
    // React reports each caught error on the console.
    vi.spyOn(console, 'error').mockImplementation(() => undefined);
    container = document.createElement('div');
    root = createRoot(container);
  });
  afterEach(() => {
    act(() => root.unmount());
    vi.restoreAllMocks();
  });

  const show = (key: string) =>
    act(() =>
      root.render(
        <>
          <h1>controls</h1>
          <ViewBoundary key={key}>
            <Part />
          </ViewBoundary>
        </>,
      ),
    );

  it('keeps the other parts and shows the error', () => {
    show('a');
    expect(container.querySelector('h1')?.textContent).toBe('controls');
    expect(container.querySelector('[role="alert"]')?.textContent).toContain('no shots');
  });

  it('draws the part again with the button and with another key', () => {
    show('a');
    broken = false;
    act(() => container.querySelector('button')!.click());
    expect(container.querySelector('p')?.textContent).toBe('part');
    broken = true;
    show('b');
    expect(container.querySelector('[role="alert"]')).not.toBeNull();
    broken = false;
    show('c');
    expect(container.querySelector('[role="alert"]')).toBeNull();
  });
});
