import { act } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import { SessionList, type SessionListItem } from './HistoryLibrary';
import { statusText } from './sessionWords';

declare global {
  // React's act() environment flag for non-RTL tests.
  var IS_REACT_ACT_ENVIRONMENT: boolean;
}

// Each drawn row asks one time for the text of its status.
vi.mock('./sessionWords', () => ({ statusText: vi.fn((text: string) => text), inputText: String }));

let container: HTMLDivElement;
let root: Root;
beforeEach(() => {
  globalThis.IS_REACT_ACT_ENVIRONMENT = true;
  container = document.body.appendChild(document.createElement('div'));
  root = createRoot(container);
});
afterEach(() => {
  act(() => root.unmount());
  container.remove();
});

const session = (id: string) =>
  ({
    id,
    title: `Session ${id}`,
    target_id: 'issf_10m_air_pistol',
    input_mode: 'camera',
    status: 'ended',
    started_utc: '2026-12-30T10:00:00Z',
    analysis: { shots: 1, total_int: 10, total_tenths: 105 },
  }) as SessionListItem;

it('fr_rep_001_a_selection_draws_only_the_two_changed_rows', () => {
  const sessions = Array.from({ length: 50 }, (_, index) => session(String(index)));
  const names = new Map<string, string>();
  const open = vi.fn();
  const show = (selectedId: string | null, list = sessions) => {
    vi.mocked(statusText).mockClear();
    act(() =>
      root.render(
        <SessionList
          sessions={list}
          selectedId={selectedId}
          shooterNames={names}
          scoreMode="decimal"
          onOpen={open}
        />,
      ),
    );
    return vi.mocked(statusText).mock.calls.length;
  };
  expect(show('0')).toBe(50);
  expect(show('0')).toBe(0);
  expect(show('7')).toBe(2);
  // A search that hides one session draws no other row.
  expect(show('7', sessions.slice(1))).toBe(0);
  const pressed = [...container.querySelectorAll('[aria-pressed="true"]')];
  expect(pressed.map((row) => row.querySelector('strong')?.textContent)).toEqual(['Session 7']);
  act(() => container.querySelectorAll('button')[2].click());
  expect(open).toHaveBeenCalledWith('3');
});
