import { afterEach, describe, expect, it, vi } from 'vitest';
import {
  applyLaneEvent,
  deviceProblems,
  drawnShot,
  duplicateStations,
  emptyLane,
  equalLanes,
  hubClockDifference,
  laneTroubles,
  parseStations,
  relayUrl,
  stationUrl,
  tileHalfWidthMm,
  tileState,
  TRACE_SAMPLES,
  wallTime,
  type HubStation,
  type TileState,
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
  collect: { failed: 0, conflicts: 0, error: null },
  clock_difference_ms: null,
  ...overrides,
});

afterEach(() => vi.useRealTimers());

describe('FR-HUB-004 hub grid model', () => {
  it('FR-HUB-004 parses the station list sorted by lane and skips bad entries', () => {
    const stations = parseStations({
      stations: [
        { station_id: 's-2', name: 'Lane 2', lane: 2, state: 'offline', paired: false },
        {
          station_id: 's-1',
          name: 'Lane 1',
          lane: 1,
          state: 'online',
          paired: true,
          source: 'manual',
          collect: { failed: 2, conflicts: 1, error: 'no file' },
        },
        { name: 'no id', lane: 3 },
      ],
    });
    expect(stations.map((entry) => entry.station_id)).toEqual(['s-1', 's-2']);
    expect(stations[0]).toMatchObject({ state: 'online', paired: true, source: 'manual' });
    expect(stations[1]).toMatchObject({ state: 'offline', paired: false, source: 'mdns' });
    expect(stations[0].collect).toEqual({ failed: 2, conflicts: 1, error: 'no file' });
    expect(stations[1].collect).toEqual({ failed: 0, conflicts: 0, error: null });
    expect(parseStations(null)).toEqual([]);
  });

  it('FR-HUB-004 reads the clocks of the lanes and of the hub', () => {
    const answer = {
      time_unix_ms: 5_000,
      stations: [
        { station_id: 's-1', name: 'Lane 1', lane: 1, clock_difference_ms: -700 },
        { station_id: 's-2', name: 'Lane 2', lane: 2, clock_difference_ms: null },
      ],
    };
    expect(parseStations(answer).map((entry) => entry.clock_difference_ms)).toEqual([-700, null]);
    expect(hubClockDifference(answer, 4_900, 5_100)).toBe(0);
    expect(hubClockDifference(answer, 1_000, 1_100)).toBe(3_900);
    // An older hub sends no time.
    expect(hubClockDifference({ stations: [] }, 1_000, 1_100)).toBeNull();
  });

  it('FR-HUB-004 builds the relay URL of a station', () => {
    expect(relayUrl('s 1', { protocol: 'http:', host: 'hub:8080' })).toBe(
      'ws://hub:8080/api/v1/hub/stations/s%201/ws',
    );
    expect(relayUrl('s-1', { protocol: 'https:', host: 'hub' })).toBe('wss://hub/api/v1/hub/stations/s-1/ws');
  });

  it('FR-HUB-015 gives the address of the UI of a station', () => {
    const at = (address: string) => station({ address, port: 8081 });
    expect(stationUrl(at('192.168.1.21'), 'hub.local')).toBe('http://192.168.1.21:8081/');
    expect(stationUrl(at('fd00::1'), 'hub.local')).toBe('http://[fd00::1]:8081/');
    // A station on the computer of the hub, for a tablet.
    expect(stationUrl(at('127.0.0.1'), '192.168.1.5')).toBe('http://192.168.1.5:8081/');
    expect(stationUrl(at('::1'), '[fd00::5]')).toBe('http://[fd00::5]:8081/');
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
            { number: 1, x_mm: 0, y_mm: 0, score_tenths: 104, score_int: 10 },
            { number: 2, x_mm: 3, y_mm: -2, score_tenths: 97, score_int: 9 },
          ],
        },
      },
      20,
    );
    expect(lane).toMatchObject({
      sessionStatus: 'running',
      targetId: 'issf_10m_air_pistol',
      phase: 'Match',
      lastShot: { number: 2, score_tenths: 97, score_int: 9 },
      lastDataMs: 20,
    });
    lane = applyLaneEvent(
      lane,
      { type: 'shot', data: { number: 3, x_mm: 1, y_mm: 1, score_tenths: 106, score_int: 10 } },
      30,
    );
    expect(lane.lastShot).toEqual({ number: 3, x_mm: 1, y_mm: 1, score_tenths: 106, score_int: 10 });
    // An older shot does not replace the newest one.
    lane = applyLaneEvent(
      lane,
      { type: 'shot', data: { number: 2, x_mm: 0, y_mm: 0, score_tenths: 90, score_int: 9 } },
      40,
    );
    expect(lane.lastShot?.number).toBe(3);
    lane = applyLaneEvent(
      lane,
      { type: 'state', data: { status: 'running', timer: { kind: 'target_swap', label: 'target_swap' } } },
      45,
    );
    expect(lane.phase).toBe('Target change');
    lane = applyLaneEvent(lane, { type: 'state', data: { status: 'idle', target_id: '', timer: null } }, 50);
    expect(lane).toMatchObject({
      sessionStatus: 'idle',
      targetId: null,
      phase: null,
      lastShot: { number: 3 },
    });
  });

  it('FR-HUB-013 keeps the timer of the phase with the time when it arrived', () => {
    const view = (remaining_us: number, label = 'Match') => ({ label, remaining_us, timer_running: true });
    let lane = applyLaneEvent(
      emptyLane(),
      { type: 'state', data: { status: 'running', timer: view(60_000_000) } },
      10,
    );
    expect(lane.timer).toMatchObject({ view: { remaining_us: 60_000_000 }, receivedMs: 10 });
    lane = applyLaneEvent(lane, { type: 'timer', data: view(59_750_000) }, 260);
    expect(lane.timer).toMatchObject({ view: { remaining_us: 59_750_000 }, receivedMs: 260 });
    // Another message does not change the arrival time.
    lane = applyLaneEvent(lane, { type: 'aim', data: { x_mm: 0, y_mm: 0 } }, 300);
    expect(lane.timer.receivedMs).toBe(260);
    // The phase and its time come from the same message.
    lane = applyLaneEvent(lane, { type: 'timer', data: view(5_000_000, 'Final') }, 510);
    expect(lane).toMatchObject({ phase: 'Final', timer: { view: { remaining_us: 5_000_000 } } });
    lane = applyLaneEvent(lane, { type: 'state', data: { status: 'ended', timer: null } }, 600);
    expect(lane).toMatchObject({ phase: null, timer: { view: null } });
  });

  it('FR-HUB-024 tells that the camera or the microphone of a lane gives no data', () => {
    const perf = (devices?: unknown) => ({ type: 'perf', data: { cap_fps: 60, devices } });
    const none = { camera: null, microphone: null };
    let lane = applyLaneEvent(emptyLane(), perf({ camera: 'lost', microphone: 'ok' }), 10);
    expect(deviceProblems(lane, 'connected')).toEqual({ camera: 'lost', microphone: null });
    // The connection line tells the state of a lane without a connection.
    expect(deviceProblems(lane, 'lost')).toEqual(none);
    lane = applyLaneEvent(lane, perf({ camera: 'ok', microphone: 'missing' }), 20);
    expect(deviceProblems(lane, 'connected')).toEqual({ camera: null, microphone: 'missing' });
    // A session with the simulator does not use the devices.
    const session = (input_mode: string) => ({ type: 'state', data: { status: 'running', input_mode } });
    expect(deviceProblems(applyLaneEvent(lane, session('simulator'), 30), 'connected')).toEqual(none);
    lane = applyLaneEvent(lane, session('camera'), 30);
    expect(deviceProblems(lane, 'connected').microphone).toBe('missing');
    // A station of an older version does not send the states.
    expect(deviceProblems(applyLaneEvent(lane, perf(), 40), 'connected')).toEqual(none);
  });

  it('FR-HUB-025 lists the troubles of a lane that worked before', () => {
    const lane = (data: object, state: TileState) => ({
      ...applyLaneEvent(emptyLane(), { type: 'perf', data: { devices: data } }, 10),
      state,
    });
    const both = { camera: 'lost', microphone: 'missing' };
    expect(laneTroubles(lane(both, 'connected'))).toEqual(['cameraLost', 'microphoneMissing']);
    expect(laneTroubles(lane(both, 'lost'))).toEqual(['connectionLost']);
    // A lane that is off all day is not a trouble.
    expect(laneTroubles(lane({}, 'offline'))).toEqual([]);
    expect(laneTroubles(lane({ camera: 'ok', microphone: 'ok' }, 'connected'))).toEqual([]);
  });

  it('FR-HUB-004 breaks the trace at lost samples and clears it when the tracking ends', () => {
    const aim = (x_mm: number) => ({ type: 'aim', data: { x_mm, y_mm: 0 } });
    const after = (events: { type: string; data?: unknown }[], lane = emptyLane()) =>
      events.reduce((state, event) => applyLaneEvent(state, event, 1), lane);
    const lane = after([aim(1), { type: 'gap', data: { ch: 'aim' } }, aim(2), aim(3)]);
    expect(lane.trace).toEqual([
      { x_mm: 1, y_mm: 0 },
      { x_mm: 2, y_mm: 0, break: true },
      { x_mm: 3, y_mm: 0 },
    ]);
    expect(after([{ type: 'tracking_lost', data: {} }], lane).trace).toEqual([]);
  });

  it('FR-HUB-004 another session or target clears the trace, and the state gives the projectile', () => {
    const state = (session_id: string, target_id: string) => ({
      type: 'state',
      data: { status: 'running', session_id, target_id, projectile_mm: 5.6 },
    });
    const started = applyLaneEvent(emptyLane(), state('a', 't1'), 1);
    expect(started.projectileMm).toBe(5.6);
    const aimed = applyLaneEvent(started, { type: 'aim', data: { x_mm: 1, y_mm: 1 } }, 2);
    expect(applyLaneEvent(aimed, state('a', 't1'), 3).trace).toHaveLength(1);
    expect(applyLaneEvent(aimed, state('b', 't1'), 3).trace).toEqual([]);
    expect(applyLaneEvent(aimed, state('a', 't2'), 3).trace).toEqual([]);
  });

  it('FR-LIVE-010 FR-HUB-004 the state tells if the next shot is a sighter', () => {
    const state = (shot_kind: string) => ({ type: 'state', data: { status: 'running', shot_kind } });
    const sighters = applyLaneEvent(emptyLane(), state('sighter'), 1);
    expect(sighters.shotKind).toBe('sighter');
    expect(applyLaneEvent(sighters, { type: 'aim', data: { x_mm: 1, y_mm: 1 } }, 2).shotKind).toBe('sighter');
    expect(applyLaneEvent(sighters, state('match'), 3).shotKind).toBe('match');
  });

  it('FR-HUB-004 a deleted shot is not the last shot of the tile', () => {
    const shots = [
      { number: 1, x_mm: 0, y_mm: 0, score_tenths: 104, score_int: 10 },
      { number: 2, x_mm: 3, y_mm: -2, score_tenths: 97, score_int: 9, status: 'deleted' },
    ];
    const lane = applyLaneEvent(emptyLane(), { type: 'state', data: { status: 'running', shots } }, 1);
    expect(lane.lastShot).toMatchObject({ number: 1 });
  });

  it('FR-HUB-004 a shot of the former face is not drawn after a target swap', () => {
    const shots = [{ number: 1, x_mm: 0, y_mm: 0, score_tenths: 104, score_int: 10, target_id: 'precision' }];
    const lane = (target_id: string) =>
      applyLaneEvent(emptyLane(), { type: 'state', data: { status: 'running', target_id, shots } }, 1);
    expect(drawnShot(lane('precision'))).toMatchObject({ number: 1 });
    expect(drawnShot(lane('rapid'))).toBeNull();
    expect(lane('rapid').lastShot).toMatchObject({ score_tenths: 104, score_int: 10 });
  });

  it('FR-HUB-002 names the stations with a duplicate station id', () => {
    const duplicate_stations = [{ station_id: 'a', name: 'Lane 2', lane: 2, address: '192.168.1.22' }];
    expect(duplicateStations({ discovery: { duplicate_stations } })).toEqual(['Lane 2 (192.168.1.22)']);
    expect(duplicateStations({ discovery: {} })).toEqual([]);
    expect(duplicateStations(null)).toEqual([]);
  });

  it('FR-HUB-028 finds the lane numbers that more than one station has', () => {
    const stations = [
      station({ station_id: 'a', name: 'pi' }),
      station({ station_id: 'b', name: 'pi', address: '192.168.1.22' }),
      station({ station_id: 'c', lane: 2 }),
      station({ station_id: 'd', lane: 2, state: 'offline' }),
      station({ station_id: 'e', lane: 3 }),
    ];
    expect(equalLanes(stations)).toEqual([{ lane: 1, stations: ['pi (192.168.1.21)', 'pi (192.168.1.22)'] }]);
    expect(equalLanes(stations.slice(1))).toEqual([]);
  });

  it('FR-HUB-027 the tile frames the black area, and a shot outside of it', () => {
    const target = { black: { diameter_mm: 59.5 }, card: { width_mm: 170, height_mm: 170 } };
    const half = (x_mm: number, y_mm: number) => tileHalfWidthMm(target, { x_mm, y_mm }, 4.5);
    const black = tileHalfWidthMm(target, null, 4.5);
    expect(black).toBeGreaterThan(59.5 / 2);
    expect(black).toBeLessThan(170 / 2);
    // A shot in the black area does not change the view.
    expect(half(3, 4)).toBe(black);
    // The complete mark of a shot is in the tile, also on the edge of the card.
    for (const x of [50, 82]) expect(half(x, 0)).toBeGreaterThanOrEqual(x + 4.5 / 2);
    // A shot beside the card does not make the target small.
    expect(half(500, 0)).toBeLessThan(170 / 2 / 0.8);
  });

  it('FR-HUB-004 the time of data from the day before has its date', () => {
    vi.useFakeTimers({ now: new Date(2027, 0, 1, 0, 30) });
    const at = performance.now();
    expect(wallTime(at)).toBe(new Date(2027, 0, 1, 0, 30).toLocaleTimeString());
    expect(wallTime(at - 3_600_000)).toBe(new Date(2026, 11, 31, 23, 30).toLocaleString());
  });

  it('FR-HUB-004 tile state: not paired, offline, connecting, connected and lost', () => {
    expect(tileState(station({ paired: false }), 'connected')).toBe('not_paired');
    expect(tileState(station(), 'connected')).toBe('connected');
    expect(tileState(station(), 'reconnecting')).toBe('lost');
    expect(tileState(station({ state: 'offline' }), null)).toBe('offline');
    expect(tileState(station(), 'connecting')).toBe('connecting');
  });

  it('FR-HUB-025 a lane that gave no data since the start of the page has no lost connection', () => {
    // The relay refuses a lane that is off, and the stream tries again.
    expect(tileState(station({ state: 'offline' }), 'reconnecting', false)).toBe('offline');
    expect(tileState(station(), 'reconnecting', false)).toBe('connecting');
    expect(tileState(station({ state: 'offline' }), 'reconnecting', true)).toBe('lost');
  });
});
