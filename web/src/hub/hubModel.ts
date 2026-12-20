import type { ConnectionState } from '../stream';
import type { SessionSummary, Snapshot, WireEvent } from '../types';

/**
 * The model of the hub grid (FR-HUB-004, `multi-station-hub` task 3.1):
 * the station list of `GET /api/v1/hub/stations` and the state of one lane
 * from the messages of its relay (`/api/v1/hub/stations/{id}/ws`). The
 * functions are pure, so the tests need no socket.
 */

/** One entry of `GET /api/v1/hub/stations` (docs/17 §4.9). */
export interface HubStation {
  station_id: string;
  name: string;
  lane: number;
  address: string;
  port: number;
  state: 'online' | 'offline';
  last_seen_unix_ms: number;
  source: 'mdns' | 'manual';
  paired: boolean;
}

/** The aim samples that a tile keeps for its trace. */
export const TRACE_SAMPLES = 150;

/** The last shot of a lane. */
export interface LaneShot {
  number: number;
  x_mm: number;
  y_mm: number;
  score_tenths: number;
}

/** The live state of one lane. */
export interface LaneState {
  trace: { x_mm: number; y_mm: number }[];
  lastShot: LaneShot | null;
  sessionStatus: Snapshot['status'] | null;
  /** The label of the timer phase, for example "Match". */
  phase: string | null;
  targetId: string | null;
  /** The client time (ms) of the last message from the station. */
  lastDataMs: number | null;
  /** The session values of the results board (FR-HUB-006). */
  summary: SessionSummary | null;
  shooterName: string | null;
  disciplineId: string | null;
  presetName: string | null;
}

/** The connection state of a tile. */
export type TileState = 'not_paired' | 'offline' | 'connecting' | 'connected' | 'lost';

function isObject(value: unknown): value is Record<string, unknown> {
  return typeof value === 'object' && value !== null;
}

function parseStation(value: unknown): HubStation | null {
  if (!isObject(value)) return null;
  const { station_id, name, lane, address, port, state, last_seen_unix_ms, source, paired } = value;
  if (typeof station_id !== 'string' || typeof name !== 'string' || typeof lane !== 'number') return null;
  return {
    station_id,
    name,
    lane,
    address: typeof address === 'string' ? address : '',
    port: typeof port === 'number' ? port : 0,
    state: state === 'online' ? 'online' : 'offline',
    last_seen_unix_ms: typeof last_seen_unix_ms === 'number' ? last_seen_unix_ms : 0,
    source: source === 'manual' ? 'manual' : 'mdns',
    paired: paired === true,
  };
}

/** The stations of a `GET /api/v1/hub/stations` answer, sorted by lane. */
export function parseStations(answer: unknown): HubStation[] {
  if (!isObject(answer) || !Array.isArray(answer.stations)) return [];
  return answer.stations
    .map(parseStation)
    .filter((station): station is HubStation => station !== null)
    .sort((a, b) => a.lane - b.lane || a.station_id.localeCompare(b.station_id));
}

/** The relay URL of `stationId` on the hub that served the page. */
export function relayUrl(stationId: string, location: { protocol: string; host: string }): string {
  const protocol = location.protocol === 'https:' ? 'wss:' : 'ws:';
  return `${protocol}//${location.host}/api/v1/hub/stations/${encodeURIComponent(stationId)}/ws`;
}

export function emptyLane(): LaneState {
  return {
    trace: [],
    lastShot: null,
    sessionStatus: null,
    phase: null,
    targetId: null,
    lastDataMs: null,
    summary: null,
    shooterName: null,
    disciplineId: null,
    presetName: null,
  };
}

function shotOf(value: unknown): LaneShot | null {
  if (!isObject(value)) return null;
  const { number, x_mm, y_mm, score_tenths } = value;
  if (
    typeof number !== 'number' ||
    typeof x_mm !== 'number' ||
    typeof y_mm !== 'number' ||
    typeof score_tenths !== 'number'
  )
    return null;
  return { number, x_mm, y_mm, score_tenths };
}

/**
 * The lane after `event` at client time `nowMs`. An `aim` sample goes into
 * the trace, a `shot` becomes the last shot, and a `state` gives the
 * session status, the phase, the target and the newest shot of the list.
 */
export function applyLaneEvent(lane: LaneState, event: WireEvent, nowMs: number): LaneState {
  const next: LaneState = { ...lane, lastDataMs: nowMs };
  if (event.type === 'aim' && isObject(event.data)) {
    const { x_mm, y_mm } = event.data;
    if (typeof x_mm === 'number' && typeof y_mm === 'number') {
      next.trace = [...lane.trace, { x_mm, y_mm }].slice(-TRACE_SAMPLES);
    }
  } else if (event.type === 'shot' || event.type === 'shot.created') {
    const shot = shotOf(event.data);
    if (shot && (lane.lastShot === null || shot.number >= lane.lastShot.number)) next.lastShot = shot;
  } else if (event.type === 'state' && isObject(event.data)) {
    const data = event.data;
    if (typeof data.status === 'string') next.sessionStatus = data.status as Snapshot['status'];
    next.targetId = typeof data.target_id === 'string' && data.target_id ? data.target_id : null;
    const timer = isObject(data.timer) ? data.timer : null;
    next.phase = timer && typeof timer.label === 'string' && timer.label ? timer.label : null;
    const text = (value: unknown) => (typeof value === 'string' && value ? value : null);
    next.summary = isObject(data.summary) ? (data.summary as unknown as SessionSummary) : null;
    next.shooterName = text(data.shooter_name);
    next.disciplineId = text(data.discipline_id);
    next.presetName = text(data.preset_name);
    if (Array.isArray(data.shots)) {
      const shots = data.shots.map(shotOf).filter((shot): shot is LaneShot => shot !== null);
      next.lastShot = shots.reduce<LaneShot | null>(
        (last, shot) => (last === null || shot.number > last.number ? shot : last),
        null,
      );
    }
  }
  return next;
}

/** The state of a tile from the station entry and the relay connection. */
export function tileState(station: HubStation, connection: ConnectionState | null): TileState {
  if (!station.paired) return 'not_paired';
  if (connection === 'connected') return 'connected';
  if (connection === 'reconnecting') return 'lost';
  if (station.state === 'offline') return 'offline';
  return 'connecting';
}
