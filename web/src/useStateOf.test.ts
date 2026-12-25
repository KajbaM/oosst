import { act, createElement } from 'react';
import { createRoot } from 'react-dom/client';
import { describe, expect, it } from 'vitest';
import { useStateOf } from './useStateOf';

declare global {
  // React's act() environment flag for non-RTL tests.
  var IS_REACT_ACT_ENVIRONMENT: boolean;
}

describe('NFR-USA-009 useStateOf', () => {
  it('nfr_usa_009_a_state_of_the_former_subject_never_shows', () => {
    globalThis.IS_REACT_ACT_ENVIRONMENT = true;
    const root = createRoot(document.createElement('div'));
    const seen: string[] = [];
    let set: (value: string | ((old: string) => string)) => void = () => undefined;
    function Probe({ id }: { id: string }) {
      const [value, setValue] = useStateOf(id, 'empty');
      seen.push(`${id}:${value}`);
      set = setValue;
      return null;
    }
    const show = (id: string) => act(() => root.render(createElement(Probe, { id })));
    show('a');
    act(() => set('x'));
    act(() => set((old) => `${old}y`));
    expect(seen.at(-1)).toBe('a:xy');
    const late = set;
    show('b');
    expect(seen).not.toContain('b:xy');
    act(() => set('z'));
    act(() => late('late'));
    expect(seen.at(-1)).toBe('b:z');
  });
});
