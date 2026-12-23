import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import {
  AIM_HEADER_BYTES,
  AIM_RECORD_BYTES,
  StationStream,
  clockSample,
  decodeAimBatch,
  laneLabel,
  parseStation,
  percentile,
} from './stream';
import type { StreamStatus } from './stream';
import type { WireEvent } from './types';

class FakeSocket {
  binaryType: BinaryType = 'blob';
  readyState = 0;
  sent: Record<string, unknown>[] = [];
  onopen: ((event: Event) => void) | null = null;
  onclose: ((event: CloseEvent) => void) | null = null;
  onerror: ((event: Event) => void) | null = null;
  onmessage: ((event: MessageEvent) => void) | null = null;
  send(data: string) {
    this.sent.push(JSON.parse(data) as Record<string, unknown>);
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
    this.onmessage?.({ data: data instanceof ArrayBuffer ? data : JSON.stringify(data) } as MessageEvent);
  }
}

/** Builds a binary aim batch as the station encodes it (docs/17 §3.5.1). */
function aimBatch(firstSeq: number, samples: [number, number, number][]): ArrayBuffer {
  const buffer = new ArrayBuffer(AIM_HEADER_BYTES + samples.length * AIM_RECORD_BYTES);
  const view = new DataView(buffer);
  view.setUint8(0, 1);
  view.setUint8(1, 1);
  view.setUint16(2, samples.length, true);
  view.setBigUint64(4, BigInt(firstSeq), true);
  samples.forEach(([t, x, y], index) => {
    const at = AIM_HEADER_BYTES + index * AIM_RECORD_BYTES;
    view.setBigInt64(at, BigInt(t), true);
    view.setFloat32(at + 8, x, true);
    view.setFloat32(at + 12, y, true);
    view.setUint16(at + 16, 1, true);
    view.setUint8(at + 18, 255);
  });
  return buffer;
}

function setup() {
  const sockets: FakeSocket[] = [];
  const events: WireEvent[] = [];
  const statuses: StreamStatus[] = [];
  let now = 1000;
  const stream = new StationStream({
    url: 'ws://station/api/v1/ws',
    onEvent: (event) => events.push(event),
    onStatus: (status) => statuses.push(status),
    createSocket: () => {
      const socket = new FakeSocket();
      sockets.push(socket);
      return socket;
    },
    now: () => now,
  });
  stream.start();
  return { stream, sockets, events, statuses, advance: (ms: number) => (now += ms) };
}

const welcome = (epoch: string, aimLast = 0) => ({
  type: 'welcome',
  data: {
    protocol: 'oosst.v1',
    epoch,
    channels: { aim: { last_seq: aimLast, buffer_from_seq: 1 }, state: { last_seq: 3, buffer_from_seq: 1 } },
    snapshot: {
      session: { status: 'running' },
      messages: [{ type: 'state', ch: 'state', seq: 3, t_us: 5, data: { status: 'running' } }],
    },
  },
});

describe('station stream client (FR-NET-002)', () => {
  beforeEach(() => vi.useFakeTimers());
  afterEach(() => vi.useRealTimers());

  it('decodes the binary aim batch layout', () => {
    const batch = decodeAimBatch(aimBatch(41, [[1000, 1.5, -2.25]]));
    expect(batch).toEqual({
      firstSeq: 41,
      episodeId: null,
      records: [{ t_us: 1000, x_mm: 1.5, y_mm: -2.25, flags: 1, conf: 255, methods: 0 }],
    });
    expect(decodeAimBatch(new ArrayBuffer(10))).toBeNull();
  });

  it('passes bare events through for a server without handshake (legacy mode)', () => {
    const { sockets, events, statuses, stream } = setup();
    sockets[0].open();
    expect(statuses.at(-1)?.state).toBe('connected');
    expect(sockets[0].sent[0]).toMatchObject({ type: 'hello', data: { protocol: 'oosst.v1', want: ['*'] } });
    sockets[0].receive({ type: 'aim', seq: 5, t_us: 1, data: { x_mm: 0, y_mm: 0 } });
    sockets[0].receive({ type: 'aim', seq: 9, t_us: 2, data: { x_mm: 0, y_mm: 0 } });
    expect(events.map((event) => event.seq)).toEqual([5, 9]);
    stream.stop();
  });

  it('applies the welcome snapshot and turns binary batches into aim events', () => {
    const { sockets, events, stream } = setup();
    sockets[0].open();
    sockets[0].receive(welcome('e1', 10));
    expect(events[0]).toMatchObject({ type: 'state', data: { status: 'running' } });
    sockets[0].receive(
      aimBatch(11, [
        [100, 1, 2],
        [110, 3, 4],
      ]),
    );
    expect(events.slice(1)).toEqual([
      {
        type: 'aim',
        ch: 'aim',
        seq: 11,
        t_us: 100,
        data: { x_mm: 1, y_mm: 2, flags: 1, conf: 255, methods: 0 },
      },
      {
        type: 'aim',
        ch: 'aim',
        seq: 12,
        t_us: 110,
        data: { x_mm: 3, y_mm: 4, flags: 1, conf: 255, methods: 0 },
      },
    ]);
    // A duplicate seq is dropped.
    sockets[0].receive(aimBatch(12, [[110, 3, 4]]));
    expect(events).toHaveLength(3);
    stream.stop();
  });

  it('resumes from the last seq after a reconnect and keeps the view', () => {
    const { sockets, events, statuses, stream } = setup();
    sockets[0].open();
    sockets[0].receive(welcome('e1', 10));
    sockets[0].receive(aimBatch(11, [[100, 1, 2]]));
    sockets[0].receive({ type: 'shot', ch: 'shot', seq: 4, t_us: 100, data: {} });
    sockets[0].close();
    expect(statuses.at(-1)).toMatchObject({ state: 'reconnecting', reconnects: 1 });
    vi.advanceTimersByTime(250);
    expect(sockets).toHaveLength(2);
    sockets[1].open();
    expect(sockets[1].sent[0]).toMatchObject({
      type: 'hello',
      data: { resume: { epoch: 'e1', from_seq: { aim: 12, state: 4, shot: 5 } } },
    });
    const before = events.length;
    sockets[1].receive(welcome('e1', 20));
    // Resumed: the replay follows, the snapshot is not applied again.
    expect(events).toHaveLength(before);
    sockets[1].receive(aimBatch(12, [[110, 1, 2]]));
    expect(events.at(-1)?.seq).toBe(12);
    expect(statuses.at(-1)?.gaps).toBe(0);
    stream.stop();
  });

  it('fr_det_009_a_spike_delay_change_sends_hello_again_with_resume', () => {
    const { sockets, stream } = setup();
    sockets[0].open();
    expect(sockets[0].sent[0]).toMatchObject({ type: 'hello', data: { spike_delay: true } });
    sockets[0].receive(welcome('e1', 10));
    // The same value keeps the socket open.
    stream.setSpikeDelay(true);
    expect(sockets[0].readyState).toBe(1);
    stream.setSpikeDelay(false);
    expect(sockets[0].readyState).toBe(3);
    vi.advanceTimersByTime(250);
    sockets[1].open();
    expect(sockets[1].sent[0]).toMatchObject({
      type: 'hello',
      data: { spike_delay: false, resume: { epoch: 'e1' } },
    });
    stream.stop();
  });

  it('reports gaps explicitly and asks for a snapshot', () => {
    const { sockets, events, stream } = setup();
    sockets[0].open();
    sockets[0].receive(welcome('e1', 10));
    sockets[0].receive({ type: 'gap', ch: 'aim', data: { from_seq: 11, to_seq: 20, reason: 'expired' } });
    expect(events.at(-1)).toMatchObject({ type: 'gap', ch: 'aim' });
    expect(sockets[0].sent.at(-1)).toEqual({ type: 'snapshot.get' });
    sockets[0].receive(aimBatch(21, [[1, 0, 0]]));
    expect(events.at(-1)?.seq).toBe(21);
    // A jump without a gap message becomes a client-detected gap.
    sockets[0].receive(aimBatch(30, [[2, 0, 0]]));
    expect(events.at(-2)).toMatchObject({ type: 'gap', data: { from_seq: 22, to_seq: 29 } });
    stream.stop();
  });

  it('fr_net_002_a_silent_connection_connects_again_with_resume', () => {
    const { sockets, statuses, advance, stream } = setup();
    const seconds = (count: number, receive?: () => void) => {
      for (let second = 0; second < count; second += 1) {
        receive?.();
        advance(1000);
        vi.advanceTimersByTime(1000);
      }
    };
    sockets[0].open();
    sockets[0].receive(welcome('e1', 10));
    // The perf message of each second keeps the connection.
    seconds(30, () => sockets[0].receive({ type: 'perf', ch: 'perf', data: {} }));
    expect(sockets).toHaveLength(1);
    seconds(11);
    expect(statuses.at(-1)?.state).toBe('connected');
    seconds(1);
    expect(sockets[0].readyState).toBe(3);
    expect(statuses.at(-1)?.reconnects).toBe(1);
    seconds(1);
    expect(sockets).toHaveLength(2);
    // The second socket does not open: the network is still away.
    seconds(14);
    expect(sockets).toHaveLength(3);
    sockets[2].open();
    expect(sockets[2].sent[0]).toMatchObject({
      data: { resume: { epoch: 'e1', from_seq: { aim: 11, state: 4 } } },
    });
    expect(statuses.at(-1)?.state).toBe('connected');
    stream.stop();
  });

  it('asks for one more snapshot after a second gap', () => {
    const { sockets, advance, stream } = setup();
    sockets[0].open();
    sockets[0].receive(welcome('e1', 10));
    const requests = () => sockets[0].sent.filter((message) => message.type === 'snapshot.get').length;
    const gap = (from: number) =>
      sockets[0].receive({
        type: 'gap',
        ch: 'state',
        data: { from_seq: from, to_seq: from, reason: 'slow_client' },
      });
    gap(4);
    expect(requests()).toBe(1);
    advance(200);
    vi.advanceTimersByTime(200);
    gap(5);
    gap(6);
    expect(requests()).toBe(1);
    advance(300);
    vi.advanceTimersByTime(300);
    expect(requests()).toBe(2);
    stream.stop();
  });

  it('estimates the clock offset from the best ping and reports client.perf (FR-NET-005)', () => {
    expect(clockSample(1000, 6000, 6100, 1300)).toEqual({ offset: 4900, rtt: 200 });
    expect(percentile([5, 1, 3, 2, 4], 50)).toBe(3);
    expect(percentile([], 95)).toBeNull();
    const { sockets, statuses, stream, advance } = setup();
    sockets[0].open();
    sockets[0].receive(welcome('e1'));
    vi.advanceTimersByTime(0);
    const ping = sockets[0].sent.at(-1) as { type: string; data: { t0: number } };
    expect(ping.type).toBe('ping');
    advance(2);
    sockets[0].receive({
      type: 'pong',
      data: { t0: ping.data.t0, t1: 50_000, t2: 50_100, session_offset_us: 40_000 },
    });
    expect(statuses.at(-1)?.rttMs).toBeCloseTo(1.9);
    // Session t_us 10 000 = station 50 000 µs ≈ client 1001 ms; received at 1012 ms.
    advance(10);
    sockets[0].receive(aimBatch(1, [[10_000, 0, 0]]));
    vi.advanceTimersByTime(1000);
    const perf = sockets[0].sent.find((message) => message.type === 'client.perf') as {
      data: Record<string, number>;
    };
    expect(perf.data.aim_received).toBe(1);
    expect(perf.data.e2e_p50_ms).toBeCloseTo(11, 0);
    expect(perf.data.rtt_ms).toBeCloseTo(1.9);
    expect(statuses.at(-1)?.e2eP50Ms).toBeCloseTo(11, 0);
    stream.stop();
  });

  it('fr_coach_005_command_gets_its_ack', async () => {
    const { sockets, stream } = setup();
    await expect(stream.command('annotation.add', { text: 'late' })).rejects.toThrow('not connected');
    sockets[0].open();
    sockets[0].receive(welcome('e1'));
    const added = stream.command('annotation.add', { text: 'late' });
    const refused = stream.command('annotation.delete', { id: 'n-9' });
    const [first, second] = sockets[0].sent.filter((message) => message.type === 'cmd');
    expect(first).toEqual({
      type: 'cmd',
      id: 'c-1',
      data: { name: 'annotation.add', args: { text: 'late' } },
    });
    sockets[0].receive({ type: 'ack', id: second.id, data: { ok: false, error: { message: 'Not found' } } });
    sockets[0].receive({ type: 'ack', id: first.id, data: { ok: true, result: { id: 'n-1' } } });
    await expect(added).resolves.toEqual({ id: 'n-1' });
    await expect(refused).rejects.toThrow('Not found');
    // A command without an ack fails when the socket closes.
    const lost = stream.command('annotation.add', { text: 'trigger' });
    sockets[0].close();
    await expect(lost).rejects.toThrow('closed');
    stream.stop();
  });
});

describe('station lane (FR-PAR-019)', () => {
  it('fr_par_019_welcome_station_gives_the_lane_label', () => {
    const { sockets, statuses, stream } = setup();
    sockets[0].open();
    const greeting = welcome('e1');
    sockets[0].receive({
      ...greeting,
      data: { ...greeting.data, station: { id: 'id-1', name: 'Lane A', lane_number: 3 } },
    });
    const station = statuses.at(-1)?.station ?? null;
    expect(station).toEqual({ id: 'id-1', name: 'Lane A', lane_number: 3 });
    expect(laneLabel(station && { name: station.name, number: station.lane_number })).toBe('Lane A · 3');
    // A `station` message on the `state` channel changes the lane at once.
    sockets[0].receive({
      type: 'station',
      ch: 'state',
      seq: 4,
      t_us: 6,
      data: { id: 'id-1', name: 'Lane B', lane_number: 4 },
    });
    expect(statuses.at(-1)?.station).toEqual({ id: 'id-1', name: 'Lane B', lane_number: 4 });
    expect(parseStation({ id: null, name: ' ' })).toBeNull();
    expect(laneLabel({ name: 'range-pc', number: null })).toBe('range-pc');
    expect(laneLabel(null)).toBe('');
    stream.stop();
  });
});
