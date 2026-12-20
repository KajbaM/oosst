import { describe, expect, it } from 'vitest';
import {
  applyLaneEvent,
  emptyLane,
  parseStations,
  relayUrl,
  tileState,
  TRACE_SAMPLES,
  type HubStation,
} from './hubModel';

const station = (overrides: Partial<HubStation> = {}): HubStation => ({
  station_id: 's-1',
  name: 'Lane 1',
  lane: 1,
  address: '192.168.1.21',
  port: 8080,
  state: 'online',
  last_seen_unix_ms: 1,
  source: 'mdns',
  paired: true,
  ...overrides,
});

describe('FR-HUB-004 hub grid model', () => {
  it('FR-HUB-004 parses the station list sorted by lane and skips bad entries', () => {
    const stations = parseStations({
      stations: [
        { station_id: 's-2', name: 'Lane 2', lane: 2, state: 'offline', paired: false },
        { station_id: 's-1', name: 'Lane 1', lane: 1, state: 'online', paired: true, source: 'manual' },
        { name: 'no id', lane: 3 },
      ],
    });
    expect(stations.map((entry) => entry.station_id)).toEqual(['s-1', 's-2']);
    expect(stations[0]).toMatchObject({ state: 'online', paired: true, source: 'manual' });
    expect(stations[1]).toMatchObject({ state: 'offline', paired: false, source: 'mdns' });
    expect(parseStations(null)).toEqual([]);
  });

  it('FR-HUB-004 builds the relay URL of a station', () => {
    expect(relayUrl('s 1', { protocol: 'http:', host: 'hub:8080' })).toBe(
      'ws://hub:8080/api/v1/hub/stations/s%201/ws',
    );
    expect(relayUrl('s-1', { protocol: 'https:', host: 'hub' })).toBe('wss://hub/api/v1/hub/stations/s-1/ws');
  });

  it('FR-HUB-004 keeps the trace, the last shot, the phase and the time of the last data', () => {
    let lane = emptyLane();
    for (let index = 0; index < TRACE_SAMPLES + 5; index += 1)
      lane = applyLaneEvent(
        lane,
        { type: 'aim', seq: index, t_us: index, data: { x_mm: index, y_mm: 1 } },
        10,
      );
    expect(lane.trace).toHaveLength(TRACE_SAMPLES);
    expect(lane.trace.at(-1)).toEqual({ x_mm: TRACE_SAMPLES + 4, y_mm: 1 });
    lane = applyLaneEvent(
      lane,
      {
        type: 'state',
        data: {
          status: 'running',
          target_id: 'issf_10m_air_pistol',
          timer: { label: 'Match' },
          shots: [
            { number: 1, x_mm: 0, y_mm: 0, score_tenths: 104 },
            { number: 2, x_mm: 3, y_mm: -2, score_tenths: 97 },
          ],
        },
      },
      20,
    );
    expect(lane).toMatchObject({
      sessionStatus: 'running',
      targetId: 'issf_10m_air_pistol',
      phase: 'Match',
      lastShot: { number: 2, score_tenths: 97 },
      lastDataMs: 20,
    });
    lane = applyLaneEvent(
      lane,
      { type: 'shot', data: { number: 3, x_mm: 1, y_mm: 1, score_tenths: 106 } },
      30,
    );
    expect(lane.lastShot).toEqual({ number: 3, x_mm: 1, y_mm: 1, score_tenths: 106 });
    // An older shot does not replace the newest one.
    lane = applyLaneEvent(
      lane,
      { type: 'shot', data: { number: 2, x_mm: 0, y_mm: 0, score_tenths: 90 } },
      40,
    );
    expect(lane.lastShot?.number).toBe(3);
    lane = applyLaneEvent(lane, { type: 'state', data: { status: 'idle', target_id: '', timer: null } }, 50);
    expect(lane).toMatchObject({
      sessionStatus: 'idle',
      targetId: null,
      phase: null,
      lastShot: { number: 3 },
    });
  });

  it('FR-HUB-004 tile state: not paired, offline, connecting, connected and lost', () => {
    expect(tileState(station({ paired: false }), 'connected')).toBe('not_paired');
    expect(tileState(station(), 'connected')).toBe('connected');
    expect(tileState(station(), 'reconnecting')).toBe('lost');
    expect(tileState(station({ state: 'offline' }), null)).toBe('offline');
    expect(tileState(station(), 'connecting')).toBe('connecting');
  });
});
