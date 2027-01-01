import { act } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import { boardRow } from './boardModel';
import type { HubStation } from './hubModel';
import type { RankedGroup } from './ranking';
import ResultsImageDialog from './ResultsImageDialog';

// jsdom has no canvas.
vi.mock('./resultsImage', () => ({ drawResultsImage: () => true }));

declare global {
  // React's act() environment flag for non-RTL tests.
  var IS_REACT_ACT_ENVIRONMENT: boolean;
}

let container: HTMLDivElement;
let root: Root;

beforeEach(() => {
  globalThis.IS_REACT_ACT_ENVIRONMENT = true;
  vi.stubGlobal('fetch', async () => Response.json({ repository: null }));
  container = document.createElement('div');
  document.body.append(container);
  root = createRoot(container);
});

afterEach(() => {
  act(() => root.unmount());
  container.remove();
  vi.unstubAllGlobals();
});

const group = (discipline: string, shooter: string): RankedGroup => {
  const row = boardRow({ station_id: shooter, lane: 1 } as HubStation, undefined, new Map());
  const totals = { shots: 1, total_int: 10, total_tenths: 104, inner_tens: 1 } as typeof row.totals;
  return {
    discipline,
    rows: [{ row: { ...row, shooter, totals }, place: { id: row.id, rank: 1, decided_by: null } }],
  };
};

it('fr_hub_018_the_image_keeps_its_event_when_another_event_gets_a_result', async () => {
  const show = (...groups: RankedGroup[]) =>
    act(async () =>
      root.render(<ResultsImageDialog groups={groups} day="1" fileName="r.png" onClose={() => undefined} />),
    );
  const field = () => container.querySelector('select')!;
  const shown = () => [
    field().selectedOptions[0].textContent,
    container.querySelector('.share-texts')?.textContent,
  ];
  const [pistol, rifle, rapid] = [group('Pistol', 'P'), group('Rifle', 'R'), group('Rapid', 'F')];
  await show(pistol, rifle);
  // Lane 1 gets the first result of its event, so this event comes first.
  await show(rapid, pistol, rifle);
  expect(shown()).toEqual(['Pistol', expect.stringContaining('P')]);
  act(() => {
    field().value = [...field().options].find((option) => option.textContent === 'Rifle')!.value;
    field().dispatchEvent(new Event('change', { bubbles: true }));
  });
  expect(shown()).toEqual(['Rifle', expect.stringContaining('R')]);
  await show(pistol, rifle);
  expect(shown()).toEqual(['Rifle', expect.stringContaining('R')]);
});
