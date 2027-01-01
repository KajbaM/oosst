import { act } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import type { BoardLane } from './boardModel';
import { laneTroubles, type HubStation } from './hubModel';
import LaneTile from './LaneTile';

declare global {
  // React's act() environment flag for non-RTL tests.
  var IS_REACT_ACT_ENVIRONMENT: boolean;
}

/** The relay of the hub: it refuses a lane that is off. */
class Relay {
  static sockets: Relay[] = [];
  binaryType = 'blob';
  readyState = 0;
  onopen: ((event: Event) => void) | null = null;
  onclose: ((event: Event) => void) | null = null;
  onerror: ((event: Event) => void) | null = null;
  onmessage: ((event: MessageEvent) => void) | null = null;
  constructor() {
    Relay.sockets.push(this);
  }
  send(): void {}
  close(): void {
    this.readyState = 3;
    this.onclose?.(new Event('close'));
  }
}

const station: HubStation = {
  station_id: 'a',
  name: 'Lane A',
  lane: 1,
  address: '192.168.1.11',
  port: 8080,
  state: 'offline',
  last_seen_unix_ms: 0,
  source: 'manual',
  paired: true,
  collect: { failed: 0, conflicts: 0, error: null },
  clock_difference_ms: null,
};

let host: HTMLDivElement;
let root: Root;

beforeEach(() => {
  globalThis.IS_REACT_ACT_ENVIRONMENT = true;
  vi.useFakeTimers();
  Relay.sockets = [];
  vi.stubGlobal('WebSocket', Relay);
  vi.stubGlobal('fetch', () => Promise.resolve(new Response(null, { status: 200 })));
  vi.spyOn(HTMLCanvasElement.prototype, 'getContext').mockReturnValue(null);
  host = document.createElement('div');
  root = createRoot(host);
});

afterEach(() => {
  act(() => root.unmount());
  vi.useRealTimers();
  vi.unstubAllGlobals();
  vi.restoreAllMocks();
});

it('fr_hub_025_a_lane_that_is_off_is_offline_and_not_a_lost_connection', async () => {
  let lane: BoardLane | null = null;
  const nothing = () => undefined;
  const onLane = (_id: string, next: BoardLane) => {
    lane = next;
  };
  await act(async () =>
    root.render(
      <LaneTile
        station={station}
        onChanged={nothing}
        selected={false}
        onSelect={nothing}
        problem={undefined}
        onLane={onLane}
      />,
    ),
  );
  const state = () => host.querySelector('.hub-state')?.textContent;
  expect(state()).toBe('Offline');
  await act(async () => Relay.sockets[0].close());
  expect(state()).toBe('Offline');
  expect(laneTroubles(lane!)).toEqual([]);
});
