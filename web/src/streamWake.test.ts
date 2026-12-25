import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { StationStream } from './stream';
import type { StreamStatus } from './stream';

class FakeSocket {
  binaryType: BinaryType = 'blob';
  readyState = 0;
  sent: { type: string; data: Record<string, unknown> }[] = [];
  onopen: ((event: Event) => void) | null = null;
  onclose: ((event: CloseEvent) => void) | null = null;
  onerror: ((event: Event) => void) | null = null;
  onmessage: ((event: MessageEvent) => void) | null = null;
  send(data: string) {
    this.sent.push(JSON.parse(data) as FakeSocket['sent'][number]);
  }
  close() {
    this.readyState = 3;
    this.onclose?.({} as CloseEvent);
  }
  open() {
    this.readyState = 1;
    this.onopen?.({} as Event);
  }
  receive(data: unknown) {
    this.onmessage?.({ data: JSON.stringify(data) } as MessageEvent);
  }
  count(type: string) {
    return this.sent.filter((message) => message.type === type).length;
  }
}

function setup() {
  const sockets: FakeSocket[] = [];
  const statuses: StreamStatus[] = [];
  let now = 1000;
  const stream = new StationStream({
    url: 'ws://station/api/v1/ws',
    onEvent: () => undefined,
    onStatus: (status) => statuses.push(status),
    createSocket: () => {
      const socket = new FakeSocket();
      sockets.push(socket);
      return socket;
    },
    now: () => now,
  });
  stream.start();
  /** The time passes and the timers run. */
  const pass = (ms: number) => {
    now += ms;
    vi.advanceTimersByTime(ms);
  };
  return { stream, sockets, statuses, pass, now: () => now };
}

const welcome = {
  type: 'welcome',
  data: { protocol: 'oosst.v1', epoch: 'e1', channels: { aim: { last_seq: 4 } }, snapshot: { messages: [] } },
};
const perf = { type: 'perf', ch: 'perf', data: {} };

function visibility(state: DocumentVisibilityState) {
  Object.defineProperty(document, 'visibilityState', { value: state, configurable: true });
  document.dispatchEvent(new Event('visibilitychange'));
}

describe('FR-NET-013 wake of the client device', () => {
  beforeEach(() => vi.useFakeTimers());
  afterEach(() => {
    Reflect.deleteProperty(document, 'visibilityState');
    vi.useRealTimers();
  });

  it('fr_net_013_a_visible_page_connects_at_once', () => {
    const { stream, sockets, pass } = setup();
    // The station is away: the delay between the attempts increases to 5 s.
    for (const delay of [250, 500, 1000, 2000, 4000]) {
      sockets.at(-1)?.close();
      pass(delay);
    }
    sockets.at(-1)?.close();
    const before = sockets.length;
    visibility('hidden');
    expect(sockets).toHaveLength(before);
    visibility('visible');
    expect(sockets).toHaveLength(before + 1);
    // The planned attempt does not make a second socket.
    pass(5000);
    expect(sockets).toHaveLength(before + 1);
    // The delays start again at the shortest one.
    sockets.at(-1)?.close();
    pass(250);
    expect(sockets).toHaveLength(before + 2);
    stream.stop();
  });

  it('fr_net_013_the_network_comes_back', () => {
    const { stream, sockets } = setup();
    sockets[0].close();
    window.dispatchEvent(new Event('online'));
    expect(sockets).toHaveLength(2);
    stream.stop();
    window.dispatchEvent(new Event('online'));
    visibility('visible');
    expect(sockets).toHaveLength(2);
  });

  it('fr_net_013_a_dead_socket_ends_3_s_after_the_wake', () => {
    const { stream, sockets, statuses, pass } = setup();
    sockets[0].open();
    sockets[0].receive(welcome);
    pass(1000);
    const pings = sockets[0].count('ping');
    visibility('visible');
    expect(sockets[0].count('ping')).toBe(pings + 1);
    pass(2900);
    expect(statuses.at(-1)?.state).toBe('connected');
    pass(100);
    expect(statuses.at(-1)?.state).toBe('reconnecting');
    expect(sockets[0].readyState).toBe(3);
    pass(250);
    sockets[1].open();
    expect(sockets[1].sent[0]).toMatchObject({ data: { resume: { epoch: 'e1', from_seq: { aim: 5 } } } });
    stream.stop();
  });

  it('fr_net_013_a_wake_does_not_end_a_connection_that_starts', () => {
    const { stream, sockets, pass } = setup();
    sockets[0].close();
    visibility('visible');
    expect(sockets).toHaveLength(2);
    pass(10);
    // The network comes back some time after the page.
    window.dispatchEvent(new Event('online'));
    pass(4000);
    sockets[1].open();
    sockets[1].receive(welcome);
    expect(sockets).toHaveLength(2);
    expect(sockets[1].readyState).toBe(1);
    stream.stop();
  });

  it('fr_net_013_a_live_socket_stays_after_the_wake', () => {
    const { stream, sockets, pass } = setup();
    sockets[0].open();
    sockets[0].receive(welcome);
    pass(1000);
    visibility('visible');
    pass(1000);
    sockets[0].receive(perf);
    pass(3000);
    expect(sockets).toHaveLength(1);
    expect(sockets[0].readyState).toBe(1);
    stream.stop();
  });

  it('fr_net_005_a_sleep_of_the_device_replaces_the_clock_samples', () => {
    const { stream, sockets, statuses, now } = setup();
    sockets[0].open();
    sockets[0].receive(welcome);
    const pong = (offsetMs: number, rttMs: number) => {
      const t3 = now() * 1000;
      const middle = t3 - (rttMs * 1000) / 2 + offsetMs * 1000;
      sockets[0].receive({ type: 'pong', data: { t0: t3 - rttMs * 1000, t1: middle, t2: middle } });
    };
    pong(500, 2);
    pong(503, 9);
    // The best sample has the shortest round trip.
    expect(statuses.at(-1)?.offsetMs).toBeCloseTo(500);
    // The clock of the browser stopped for 20 s. The next round trip is slow.
    pong(20_500, 30);
    expect(statuses.at(-1)?.offsetMs).toBeCloseTo(20_500);
    expect(statuses.at(-1)?.rttMs).toBeCloseTo(30);
    stream.stop();
  });

  it('fr_net_005_a_hidden_page_drops_no_render_frames', () => {
    let frame: FrameRequestCallback = () => undefined;
    vi.stubGlobal('requestAnimationFrame', (run: FrameRequestCallback) => {
      frame = run;
      return 1;
    });
    const { stream, sockets, pass } = setup();
    sockets[0].open();
    sockets[0].receive(welcome);
    frame(1000);
    frame(1000 + 1000 / 60);
    visibility('hidden');
    visibility('visible');
    frame(61_000);
    frame(61_050);
    pass(1000);
    const report = sockets[0].sent.find((message) => message.type === 'client.perf');
    // Only the 50 ms step has lost frames.
    expect(report?.data.dropped_render_frames).toBe(2);
    stream.stop();
    vi.unstubAllGlobals();
  });
});
