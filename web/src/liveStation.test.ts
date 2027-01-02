import { readFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { afterEach, beforeAll, beforeEach, expect, it, vi } from 'vitest';
import { initSync } from '../pkg/oosst_wasm';
import { startLiveStation, type LiveStation, type LiveStationHandlers } from './liveStation';
import type { Shot, Snapshot, WireEvent } from './types';

/** The messages and the reads of the live page (FR-NET-010). */

let message: (event: WireEvent) => void;
let status: (next: { epoch: string | null }) => void;
vi.mock('./stream', () => ({
  stationSocketUrl: () => 'ws://station',
  StationStream: class {
    constructor(options: { onEvent: typeof message; onStatus: typeof status }) {
      message = options.onEvent;
      status = options.onStatus;
    }
    start() {}
    stop() {}
  },
}));
vi.mock('./cueOutput', () => ({ signalOutput: { attach() {}, sessionChanged() {}, clockChanged() {} } }));

const shots = (count: number) =>
  Array.from(
    { length: count },
    (_, id) => ({ id, number: id + 1, t_us: id, x_mm: 0, y_mm: 0, score_tenths: 100 }) as unknown as Shot,
  );
const session = (session_id: string, status: string, change: Partial<Snapshot> = {}) =>
  ({
    session_id,
    status,
    target_id: 'issf_10m_air_pistol',
    elapsed_us: 0,
    now_us: 0,
    timer: null,
    shots: [],
    ...change,
  }) as unknown as Snapshot;
const state = (snapshot: Snapshot) =>
  message({ type: 'state', ch: 'state', data: snapshot } as unknown as WireEvent);
/** A `state` with 2 of 22 shots: the page reads the full list. */
const part = (id: string, status: string) =>
  session(id, status, { shots: shots(22).slice(20), shots_offset: 20, shots_revision: 22 });
const full = (id: string, status: string) =>
  session(id, status, { shots: shots(22), shots_offset: 0, shots_revision: 22 });

let station: LiveStation;
/** The reads of the session that wait for an answer. */
let reads: ((snapshot: Snapshot) => void)[];
let shown: Snapshot | undefined;
let historyChanges: number;

const settle = () => new Promise<void>((done) => setTimeout(done, 5));

beforeAll(() => {
  initSync({ module: readFileSync(resolve(import.meta.dirname, '../pkg/oosst_wasm_bg.wasm')) });
});

beforeEach(() => {
  reads = [];
  historyChanges = 0;
  vi.stubGlobal('fetch', (url: string) =>
    url === '/api/v1/session'
      ? new Promise<Response>((done) => reads.push((snapshot) => done(Response.json(snapshot))))
      : new Promise<Response>(() => undefined),
  );
  const none = () => undefined;
  const handlers = new Proxy({} as LiveStationHandlers, {
    get: (_, name) =>
      name === 'onSnapshot'
        ? (next: Snapshot) => (shown = next)
        : name === 'onShots'
          ? (list: Shot[]) => (shown = shown && { ...shown, shots: list })
          : name === 'onHistoryChange'
            ? () => (historyChanges += 1)
            : none,
  });
  station = startLiveStation({ current: handlers }, false);
});

afterEach(() => {
  station.stop();
  shown = undefined;
  vi.unstubAllGlobals();
});

it('fr_net_010_a_late_shot_list_does_not_bring_the_former_session_back', async () => {
  state(part('a', 'running'));
  expect(reads).toHaveLength(2); // the first read of the page, and the shot list
  state(session('b', 'created'));
  reads[1](full('a', 'running'));
  await settle();
  expect([shown?.session_id, shown?.status, shown?.shots.length]).toEqual(['b', 'created', 0]);
});

it('fr_net_010_a_late_shot_list_does_not_bring_the_former_status_back', async () => {
  state(part('a', 'running'));
  state(part('a', 'ended'));
  reads[1](full('a', 'running'));
  await settle();
  expect([shown?.status, shown?.shots.length]).toEqual(['ended', 22]);
});

it('fr_net_010_a_read_after_a_gap_shows_a_new_session', async () => {
  state(session('a', 'running'));
  message({ type: 'gap', ch: 'state' } as unknown as WireEvent);
  reads[1](full('b', 'running'));
  await settle();
  expect([shown?.session_id, shown?.shots.length]).toEqual(['b', 22]);
});

it('fr_hist_001_a_change_of_the_library_and_a_lost_message_reach_the_history_page', () => {
  message({ type: 'history.changed', ch: 'state', data: { revision: 1 } } as unknown as WireEvent);
  expect(historyChanges).toBe(1);
  // A gap of the trace has no message of the library.
  message({ type: 'gap', ch: 'aim' } as unknown as WireEvent);
  expect(historyChanges).toBe(1);
  message({ type: 'gap', ch: 'state' } as unknown as WireEvent);
  expect(historyChanges).toBe(2);
  // The first connection is no change. Another run of the station is one.
  for (const epoch of [null, 'run 1', 'run 1', null, 'run 1']) status({ epoch });
  expect(historyChanges).toBe(2);
  status({ epoch: 'run 2' });
  expect(historyChanges).toBe(3);
});

it('fr_net_010_a_late_answer_of_a_command_does_not_bring_the_former_status_back', () => {
  state(session('a', 'running', { now_us: 1000 }));
  // Pause and then Resume: the answer to Pause comes after the one to Resume.
  station.accept(session('a', 'running', { now_us: 3000 }));
  station.accept(session('a', 'paused', { now_us: 2000 }));
  expect(shown?.status).toBe('running');
  // A change of the shots after the end has the same time.
  state(session('a', 'ended', { now_us: 4000, shots: shots(1), shots_revision: 2 }));
  station.accept(session('a', 'ended', { now_us: 4000, shots: shots(2), shots_revision: 1 }));
  expect(shown?.shots).toHaveLength(1);
  station.accept(session('a', 'ended', { now_us: 4000, shots: shots(3), shots_revision: 3 }));
  expect(shown?.shots).toHaveLength(3);
});

it('fr_net_010_a_late_answer_of_a_command_does_not_bring_the_former_session_back', () => {
  state(session('a', 'running', { now_us: 9000 }));
  station.accept(session('b', 'created'));
  expect(shown?.session_id).toBe('b');
  station.accept(session('a', 'ended', { now_us: 9500 }));
  expect(shown?.session_id).toBe('b');
  // The stream gives the messages in the order of the station.
  state(session('a', 'running', { now_us: 9900 }));
  expect(shown?.session_id).toBe('a');
});
