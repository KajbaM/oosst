import { act } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import { CameraPanel } from './mediaPanels';
import type { CoachPanelContext } from './panels';

/** The camera preview panel of the Coach view (FR-COACH-002). */

declare global {
  // React's act() environment flag for non-RTL tests.
  var IS_REACT_ACT_ENVIRONMENT: boolean;
}

vi.mock('./visibility', () => ({ useOnScreen: () => true }));
vi.mock('../LiveGraphs', () => ({ default: () => null }));
vi.mock('../PreviewDebugOverlay', () => ({ default: () => null, DEBUG_VIEWS: [] }));

const REFUSED = 'The camera is not connected.';
let streams: ((response: Response) => void)[];
let container: HTMLDivElement;
let root: Root;

const settle = () => act(() => new Promise<void>((done) => setTimeout(done, 20)));
const show = (session_id: string, deviceId = 'cam') =>
  act(() =>
    root.render(
      <CameraPanel
        context={
          {
            snapshot: { session_id, input_mode: 'camera', status: 'running', target_id: 't' },
            camera: { deviceId, fps: 60, frameSize: null },
          } as unknown as CoachPanelContext
        }
      />,
    ),
  );
const picture = () => container.querySelector('img');
const alert = () => container.querySelector('[role="alert"]');
const refuse = async () => {
  streams.at(-1)!(new Response(REFUSED, { status: 503 }));
  await settle();
};

beforeEach(() => {
  globalThis.IS_REACT_ACT_ENVIRONMENT = true;
  streams = [];
  vi.stubGlobal('fetch', (url: string) =>
    url.includes('/preview')
      ? new Promise<Response>((answer) => streams.push(answer))
      : Promise.resolve(Response.json({ version: null })),
  );
  container = document.body.appendChild(document.createElement('div'));
  root = createRoot(container);
});
afterEach(() => {
  act(() => root.unmount());
  container.remove();
  vi.unstubAllGlobals();
});

it('fr_coach_002_a_stopped_preview_shows_the_reason_and_starts_again', async () => {
  show('a');
  await settle();
  await refuse();
  expect(picture()).toBeNull();
  expect(alert()?.textContent).toContain(REFUSED);
  act(() => alert()?.querySelector('button')?.click());
  expect(picture()).not.toBeNull();
  expect(streams).toHaveLength(2);
});

it('fr_coach_002_a_new_session_or_another_camera_starts_the_preview_again', async () => {
  show('a');
  await settle();
  await refuse();
  show('b');
  expect(picture()).not.toBeNull();
  await settle();
  await refuse();
  expect(alert()).not.toBeNull();
  show('b', 'other');
  expect(picture()).not.toBeNull();
});
