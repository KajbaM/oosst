import { act, createElement } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, beforeEach, describe, expect, it } from 'vitest';
import { LensCalculatorLink } from './CalibrationWizard';

declare global {
  // React's act() environment flag for non-RTL tests.
  var IS_REACT_ACT_ENVIRONMENT: boolean;
}

describe('FR-TOOL-004 lens calculator link of the scale-lock step', () => {
  let container: HTMLDivElement;
  let root: Root;

  beforeEach(() => {
    globalThis.IS_REACT_ACT_ENVIRONMENT = true;
    container = document.createElement('div');
    document.body.append(container);
    root = createRoot(container);
  });

  afterEach(() => {
    act(() => root.unmount());
    container.remove();
    window.history.replaceState(null, '', '/');
  });

  it('fr_tool_004 the link opens #tools/lens', () => {
    act(() => root.render(createElement(LensCalculatorLink)));
    const link = container.querySelector('a')!;
    expect(link.getAttribute('href')).toBe('#tools/lens');
    expect(link.textContent).toBe('Open the lens calculator');
    // jsdom does not follow a fragment link; the browser does, and App opens
    // the Tools view on `hashchange` (e2e/tools.spec.ts). The link must not
    // cancel the click.
    const click = new MouseEvent('click', { bubbles: true, cancelable: true });
    act(() => {
      link.dispatchEvent(click);
    });
    expect(click.defaultPrevented).toBe(false);
  });
});
