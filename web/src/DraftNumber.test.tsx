import { act } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, beforeEach, describe, expect, it } from 'vitest';
import DraftNumber, { draftValue } from './DraftNumber';

declare global {
  // React's act() environment flag for non-RTL tests.
  var IS_REACT_ACT_ENVIRONMENT: boolean;
}

/** Types a text like a user: the native setter, then an `input` event. */
export function typeText(input: HTMLInputElement, text: string): void {
  const setter = Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value')?.set;
  act(() => {
    setter?.call(input, text);
    input.dispatchEvent(new Event('input', { bubbles: true }));
  });
}

describe('FR-SET-001 number field with a draft text', () => {
  let container: HTMLDivElement;
  let root: Root;
  let commits: number[] = [];

  beforeEach(() => {
    globalThis.IS_REACT_ACT_ENVIRONMENT = true;
    commits = [];
    container = document.createElement('div');
    document.body.append(container);
    root = createRoot(container);
  });

  afterEach(() => {
    act(() => root.unmount());
    container.remove();
  });

  function show(live: boolean): HTMLInputElement {
    act(() => {
      root.render(
        <DraftNumber value={5} min={-200} max={200} live={live} onCommit={(value) => commits.push(value)} />,
      );
    });
    const input = container.querySelector('input');
    if (!input) throw new Error('no input');
    act(() => input.focus());
    return input;
  }

  it('fr_set_001_only_a_number_in_the_range_is_a_value', () => {
    expect(draftValue('-12.5', -200, 200)).toBe(-12.5);
    expect(draftValue('', -200, 200)).toBeNull();
    expect(draftValue('-', -200, 200)).toBeNull();
    expect(draftValue('201', -200, 200)).toBeNull();
  });

  it('fr_set_001_a_cleared_field_stays_empty_and_applies_at_blur', () => {
    const input = show(false);
    typeText(input, '');
    expect(input.value).toBe('');
    typeText(input, '-1');
    typeText(input, '-12');
    expect(input.value).toBe('-12');
    expect(commits).toEqual([]);
    act(() => input.blur());
    expect(commits).toEqual([-12]);
  });

  it('fr_set_001_a_value_outside_the_range_returns_to_the_value_in_use', () => {
    const input = show(false);
    typeText(input, '999');
    expect(input.getAttribute('aria-invalid')).toBe('true');
    act(() => input.blur());
    expect(commits).toEqual([]);
    expect(input.value).toBe('5');
  });

  it('fr_set_001_a_live_field_applies_each_complete_value', () => {
    const input = show(true);
    typeText(input, '');
    typeText(input, '1');
    typeText(input, '15');
    expect(commits).toEqual([1, 15]);
  });
});
