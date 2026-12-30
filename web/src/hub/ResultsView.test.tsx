import { act } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, beforeEach, describe, expect, it } from 'vitest';
import { boardRow, type BoardLane } from './boardModel';
import { emptyLane, type HubStation } from './hubModel';
import ResultsView from './ResultsView';

declare global {
  // React's act() environment flag for non-RTL tests.
  var IS_REACT_ACT_ENVIRONMENT: boolean;
}

const station = (lane: number): HubStation => ({
  station_id: `s-${lane}`,
  name: `Range ${lane}`,
  lane,
  address: '192.168.1.21',
  port: 8080,
  state: 'online',
  last_seen_unix_ms: 1,
  source: 'mdns',
  paired: true,
  collect: { failed: 0, conflicts: 0, error: null },
  clock_difference_ms: null,
});
const row = (lane: number, state?: Partial<BoardLane>) =>
  boardRow(station(lane), state && { ...emptyLane(), state: 'connected', ...state }, new Map());

describe('FR-HUB-027 results of the present sessions', () => {
  let container: HTMLDivElement;
  let root: Root;
  beforeEach(() => {
    globalThis.IS_REACT_ACT_ENVIRONMENT = true;
    localStorage.clear();
    container = document.createElement('div');
    root = createRoot(container);
  });
  afterEach(() => act(() => root.unmount()));

  // A station without a session has the simulator as its input.
  const idle = row(5, { sessionStatus: 'idle', simulated: true });

  it('leaves out a lane without a session', () => {
    const waiting = row(1, { sessionId: 'a', sessionStatus: 'created', presetName: 'Free training' });
    act(() => root.render(<ResultsView rows={[waiting, row(3), idle]} disciplines={new Map()} />));
    const texts = (selector: string) =>
      [...container.querySelectorAll(selector)].map((item) => item.textContent);
    expect(texts('caption')).toEqual(['Free training']);
    expect(container.querySelectorAll('tbody tr')).toHaveLength(1);
    expect(idle.simulated).toBe(false);
  });

  it('tells that no lane has a session', () => {
    act(() => root.render(<ResultsView rows={[idle]} disciplines={new Map()} />));
    expect(container.querySelector('table')).toBeNull();
    expect(container.textContent).toContain('No lane has a session.');
  });
});
