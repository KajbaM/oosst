import { readFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { afterEach, beforeAll, beforeEach, describe, expect, it, vi } from 'vitest';
import { initSync } from '../../pkg/oosst_wasm';
import { StationStream } from '../stream';
import type { WireEvent } from '../types';
import { decodeSensorFrame, isSensorFrame, LiveSensors } from './liveSensors';

/** A sensor frame as the station encodes it (docs/17 §3.5.4). */
function frame(code: number, source: number, mode: 0 | 1, rows: number[][]): ArrayBuffer {
  const size = 8 + (rows[0]?.length ?? 0) * 4;
  const view = new DataView(new ArrayBuffer(20 + rows.length * size));
  view.setUint8(0, code);
  view.setUint8(1, 1);
  view.setUint16(2, rows.length, true);
  view.setUint8(12, mode);
  view.setUint8(13, source);
  rows.forEach((row, index) => {
    const at = 20 + index * size;
    view.setBigInt64(at, BigInt(index), true);
    row.forEach((value, column) => view.setFloat32(at + 8 + column * 4, value, true));
  });
  return view.buffer;
}

const CODES = { aim: 1, 'sensor.trigger.force.v1': 0x10, 'sensor.hr.bpm.v1': 0x11 };

beforeAll(() => {
  initSync({ module: readFileSync(resolve(import.meta.dirname, '../../pkg/oosst_wasm_bg.wasm')) });
});

describe('FR-SEN-009 the values of a live sensor frame', () => {
  it('fr_sen_009_the_newest_sample_is_the_value', () => {
    const rows = [
      [1, 2],
      [3, 4],
    ];
    expect(decodeSensorFrame(frame(0x10, 2, 0, rows))).toEqual({ code: 0x10, source: 2, values: [3, 4] });
  });

  it('fr_sen_009_a_reduced_view_shows_the_larger_magnitude', () => {
    // The smallest values of two channels, then the largest values.
    expect(decodeSensorFrame(frame(0x10, 0, 1, [[-5, 1, 2, 8]]))?.values).toEqual([-5, 8]);
  });

  it('fr_sen_009_refuses_a_damaged_frame', () => {
    const good = frame(0x10, 0, 0, [[1]]);
    expect(decodeSensorFrame(good.slice(0, 20))).toBeNull();
    expect(decodeSensorFrame(good.slice(0, 31))).toBeNull();
    const version = good.slice(0);
    new DataView(version).setUint8(1, 2);
    expect(decodeSensorFrame(version)).toBeNull();
    expect([isSensorFrame(good), isSensorFrame(new ArrayBuffer(0))]).toEqual([true, false]);
  });

  it('fr_sen_009_keeps_values_only_while_a_view_shows_them', () => {
    const store = new LiveSensors();
    store.welcome(CODES);
    store.receive(frame(0x10, 1, 0, [[2.5]]), 10);
    expect(store.reading(1, 'trigger.force.v1')).toBeNull();
    const end = store.show();
    store.receive(frame(0x10, 1, 0, [[2.5]]), 20);
    // An unknown code changes nothing.
    store.receive(frame(0x1f, 1, 0, [[9]]), 30);
    expect(store.reading(1, 'trigger.force.v1')).toMatchObject({ values: [2.5], receivedMs: 20 });
    expect([store.offers('hr.bpm.v1'), store.offers('ecg.v1')]).toEqual([true, false]);
    end();
    expect(store.reading(1, 'trigger.force.v1')).toBeNull();
  });
});

describe('FR-SEN-009 the sensor channels of a connection', () => {
  beforeEach(() => void vi.useFakeTimers());
  afterEach(() => void vi.useRealTimers());

  function connect() {
    const sent: { type: string; data: { ch?: string } }[] = [];
    const events: WireEvent[] = [];
    const sensors = new LiveSensors();
    const sockets: Pick<WebSocket, 'onopen' | 'onmessage' | 'onclose'>[] = [];
    const stream = new StationStream({
      url: 'ws://station/api/v1/ws',
      sensors,
      onEvent: (event) => events.push(event),
      createSocket: () => {
        const socket = {
          binaryType: 'blob' as BinaryType,
          readyState: 1,
          onopen: null,
          onclose: null,
          onerror: null,
          onmessage: null,
          send: (text: string) => void sent.push(JSON.parse(text) as (typeof sent)[number]),
          close: () => undefined,
        };
        sockets.push(socket);
        return socket;
      },
    });
    stream.start();
    const receive = (data: unknown) =>
      sockets.at(-1)?.onmessage?.call(
        {} as WebSocket,
        {
          data: data instanceof ArrayBuffer ? data : JSON.stringify(data),
        } as MessageEvent,
      );
    const open = () => {
      sockets.at(-1)?.onopen?.call({} as WebSocket, {} as Event);
      receive({
        type: 'welcome',
        data: {
          protocol: 'oosst.v1',
          epoch: 'e1',
          binary_codes: CODES,
          channels: { aim: { last_seq: 0 }, 'sensor.hr.bpm.v1': { last_seq: 5 } },
          snapshot: { messages: [] },
        },
      });
    };
    const changes = () =>
      sent.splice(0).flatMap(({ type, data }) => (/subscribe/.test(type) ? [`${type} ${data.ch}`] : []));
    return { stream, sensors, events, sent, open, receive, changes };
  }

  it('fr_sen_009_gets_the_channels_only_while_a_view_shows_them', () => {
    const { stream, sensors, open, changes } = connect();
    open();
    expect(changes()).toEqual(['unsubscribe sensor.trigger.force.v1', 'unsubscribe sensor.hr.bpm.v1']);
    const first = sensors.show();
    const second = sensors.show();
    expect(changes()).toEqual(['subscribe sensor.trigger.force.v1', 'subscribe sensor.hr.bpm.v1']);
    first();
    expect(changes()).toEqual([]);
    second();
    expect(changes()).toEqual(['unsubscribe sensor.trigger.force.v1', 'unsubscribe sensor.hr.bpm.v1']);
    // A new connection of a page that shows the values keeps the channels.
    sensors.show();
    changes();
    open();
    expect(changes()).toEqual([]);
    stream.stop();
  });

  it('fr_sen_009_a_gap_of_a_sensor_counts_and_does_not_change_the_trace', () => {
    const { stream, sensors, events, sent, open, receive } = connect();
    open();
    sensors.show();
    const [before, sentBefore] = [events.length, sent.length];
    receive({ type: 'gap', ch: 'sensor.hr.bpm.v1', data: { from_seq: 6, to_seq: 9, reason: 'overflow' } });
    expect([events.length, sent.length]).toEqual([before, sentBefore]);
    receive(frame(0x11, 0, 0, [[72]]));
    expect(sensors.reading(0, 'hr.bpm.v1')?.values).toEqual([72]);
    expect(events.length).toBe(before);
    stream.stop();
  });
});
