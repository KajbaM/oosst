// @vitest-environment jsdom
import { act } from 'react';
import { createRoot } from 'react-dom/client';
import { expect, it, vi } from 'vitest';
import type { CoachPanelProps } from './panels';
import SoundLogPanel from './SoundLogPanel';

it('fr_shot_009_the_panel_shows_the_snippets_that_were_not_stored', () => {
  vi.stubGlobal('IS_REACT_ACT_ENVIRONMENT', true);
  vi.stubGlobal(
    'IntersectionObserver',
    class {
      observe() {}
      disconnect() {}
    },
  );
  const container = document.createElement('div');
  const root = createRoot(container);
  const show = (capped: number, dropped: number) => {
    const context = { soundEvents: [], soundAccess: {}, soundSnippets: { capped, dropped } };
    act(() => root.render(<SoundLogPanel {...({ context } as unknown as CoachPanelProps)} />));
    return [...container.querySelectorAll('p')].slice(1).map((line) => line.textContent);
  };
  expect(show(0, 0)).toEqual([]);
  expect(show(3, 0)).toEqual([expect.stringMatching(/largest number of snippets: 3$/)]);
  expect(show(3, 2)).toEqual([
    expect.stringMatching(/largest number of snippets: 3$/),
    expect.stringMatching(/decision came too late: 2$/),
  ]);
  act(() => root.unmount());
  vi.unstubAllGlobals();
});
