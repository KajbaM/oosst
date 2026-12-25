import { readFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { act } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, beforeAll, beforeEach, describe, expect, it, vi } from 'vitest';
import { initSync } from '../../pkg/oosst_wasm';
import type { Lane } from '../laneData';
import { sensorKinds } from './sensorKinds';
import { streamLanes, useSensorLanes, type LaneRange, type StoredStream } from './sensorLanes';

declare global {
  // React's act() environment flag for non-RTL tests.
  var IS_REACT_ACT_ENVIRONMENT: boolean;
}

/** One chunk of the chunks route (docs/16 §5.1, docs/17 §4.6), with its length before it. */
function chunk(
  t0Us: number,
  records: number,
  recordSize: number,
  write: (view: DataView, at: number, index: number) => void,
) {
  const bytes = new Uint8Array(4 + 32 + records * recordSize);
  const view = new DataView(bytes.buffer);
  view.setUint32(0, bytes.length - 4, true);
  bytes.set(new TextEncoder().encode('OSC1'), 4);
  view.setUint16(8, 1, true);
  view.setUint16(10, recordSize, true);
  view.setUint32(12, records, true);
  view.setBigInt64(20, BigInt(t0Us), true);
  for (let index = 0; index < records; index += 1) write(view, 36 + index * recordSize, index);
  return bytes;
}

const force: StoredStream = {
  id: 'f',
  kind: 'trigger.force.v1',
  rate_hz: 100,
  meta: {},
  source: { name: 'Shoe 1' },
  clock: { quality: 'fine' },
};
const heart: StoredStream = {
  id: 'h',
  kind: 'hr.bpm.v1',
  rate_hz: null,
  meta: {},
  source: { name: 'Strap' },
  clock: { quality: 'coarse' },
};
const forceChunk = chunk(0, 201, 4, (view, at, index) => view.setFloat32(at, index / 100, true));
const heartChunk = chunk(0, 3, 8, (view, at, index) => {
  view.setUint32(at, index * 1_000_000, true);
  view.setUint16(at + 4, 70 + index, true);
});
const range: LaneRange = { shotUs: 1_000_000, fromUs: 0, toUs: 2_000_000 };

beforeAll(() => {
  initSync({ module: readFileSync(resolve(import.meta.dirname, '../../pkg/oosst_wasm_bg.wasm')) });
});

describe('FR-SEN-010 sensor lanes', () => {
  it('fr_sen_010_the_time_0_of_each_lane_is_the_shot', () => {
    const [lane] = streamLanes(force, forceChunk, range, false);
    expect(lane).toMatchObject({ label: 'Trigger force', unit: 'N', empty: null });
    expect(lane.markers).toEqual([{ x: 0, label: 'Shot' }]);
    const at = lane.series[0].x.indexOf(0);
    expect(lane.series[0].y[at]).toBe(1);
    expect(lane.series[0].x[0]).toBe(-1);
  });

  it('fr_sen_010_a_coarse_clock_shows_in_the_lane', () => {
    const [lane] = streamLanes(heart, heartChunk, range, false);
    expect(lane).toMatchObject({ label: 'Heart rate – time not exact', unit: 'bpm' });
    expect(lane.series[0]).toMatchObject({ x: [-1, 0, 1], y: [70, 71, 72] });
  });

  it('fr_sen_010_two_devices_of_one_kind_have_their_names', () => {
    expect(streamLanes(force, forceChunk, range, true)[0].label).toBe('Trigger force (Shoe 1)');
  });

  it('fr_sen_010_each_unit_of_an_imu_has_a_lane', () => {
    const imu = {
      ...force,
      id: 'i',
      kind: 'imu.v1',
      meta: { acc_lsb_per_g: 8192, gyro_lsb_per_dps: 131 },
    };
    const data = chunk(0, 1, 12, (view, at) => view.setInt16(at + 4, 8192, true));
    const lanes = streamLanes(imu, data, range, false);
    expect(lanes.map((lane) => [lane.label, lane.unit, lane.series.length])).toEqual([
      ['Acceleration', 'g', 3],
      ['Angular rate', '°/s', 3],
    ]);
    expect(lanes[0].series[2].y).toEqual([1]);
  });

  it('fr_sen_010_data_that_does_not_decode_shows_the_reason', () => {
    const [lane] = streamLanes(force, forceChunk.slice(0, 50), range, false);
    expect(lane.series[0].x).toEqual([]);
    expect(lane.empty).toContain('Could not read this stream');
  });

  it('fr_sen_010_each_plotted_quantity_has_a_name', () => {
    for (const kind of sensorKinds())
      for (const lane of streamLanes({ ...force, kind: kind.id }, new Uint8Array(), range, false))
        expect(lane.label, kind.id).not.toBe(kind.id);
  });
});

describe('FR-SEN-010 the lanes of a session', () => {
  let container: HTMLDivElement;
  let root: Root;
  let shown: { lanes: Lane[]; error: string | null };
  let requests: string[];

  function Probe({ session, at }: { session: string; at: LaneRange | null }) {
    shown = useSensorLanes(session, at);
    return null;
  }
  const show = async (session: string, at: LaneRange | null) => {
    await act(async () => root.render(<Probe session={session} at={at} />));
    await act(async () => new Promise((done) => setTimeout(done, 5)));
  };

  beforeEach(() => {
    globalThis.IS_REACT_ACT_ENVIRONMENT = true;
    requests = [];
    container = document.createElement('div');
    root = createRoot(container);
    vi.stubGlobal('fetch', async (url: string) => {
      requests.push(url);
      if (url.includes('/f/chunks')) return new Response(forceChunk);
      if (url.includes('/h/chunks')) return new Response(heartChunk);
      if (url.includes('/broken/')) return Response.json({ error: { message: 'disk' } }, { status: 500 });
      const audio = { ...force, id: 'a', kind: 'audio.env.v1' };
      return Response.json(url.includes('/with/') ? [audio, force, heart] : [audio]);
    });
  });
  afterEach(() => {
    act(() => root.unmount());
    vi.unstubAllGlobals();
  });

  it('fr_sen_010_a_session_shows_a_lane_for_each_sensor_stream', async () => {
    await show('with', range);
    expect(shown.lanes.map((lane) => lane.label)).toEqual(['Trigger force', 'Heart rate – time not exact']);
    expect(shown.error).toBeNull();
    expect(requests).toContain('/api/v1/sessions/with/streams/f/chunks?t_from_us=0&t_to_us=2000000');
    // A new shot reads the chunks of its range, and not the list again.
    await show('with', { shotUs: 9_000_000, fromUs: 8_000_000, toUs: 9_500_000 });
    expect(requests.filter((url) => url.endsWith('/streams'))).toHaveLength(1);
    expect(requests).toContain('/api/v1/sessions/with/streams/h/chunks?t_from_us=8000000&t_to_us=9500000');
  });

  it('fr_sen_010_a_session_without_a_sensor_has_no_lane', async () => {
    await show('without', range);
    expect(shown).toEqual({ lanes: [], error: null });
    expect(requests).toHaveLength(1);
  });

  it('fr_sen_010_a_failed_read_shows_its_reason', async () => {
    await show('broken', range);
    expect(shown).toEqual({ lanes: [], error: 'disk' });
  });
});
