import type { ConnectionState } from '../stream';
import { clockDifference } from '../stationClock';
import { t } from '../i18n';
import { isLoopbackHost } from '../pairing';
import { isTimerView, type ReceivedTimer } from '../timerCountdown';
import type { SessionSummary, Shot, ShotKind, Snapshot, Target, WireEvent } from '../types';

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
  collect: LaneCollect;
  /** The clock of the station minus the clock of the hub, or null. */
  clock_difference_ms: number | null;
}

/** The collection of the finished sessions of a station (FR-HUB-007). */
export interface LaneCollect {
  /** The sessions that wait for a new try. */
  failed: number;
  /** The sessions that changed on the hub and on the station. */
  conflicts: number;
  /** The last error, or null. */
  error: string | null;
}

/** The aim samples that a tile keeps for its trace. */
export const TRACE_SAMPLES = 150;

/** The last shot of a lane. */
export interface LaneShot {
  number: number;
  x_mm: number;
  y_mm: number;
  score_tenths: number;
  score_int: number;
  /** The target face of the shot (docs/12 §3.4). */
  target_id?: string;
}

/** A device of a lane that gives no data (FR-HUB-024). */
export type DeviceProblem = 'lost' | 'missing';

/** The problems of the devices of a lane, or null for a device without one. */
export interface LaneDevices {
  camera: DeviceProblem | null;
  microphone: DeviceProblem | null;
}

const NO_PROBLEM: LaneDevices = { camera: null, microphone: null };

/** The live state of one lane. */
export interface LaneState {
  /** `break` is true for the first sample after lost samples. */
  trace: { x_mm: number; y_mm: number; break?: boolean }[];
  /** The next aim sample starts a new part of the trace. */
  broken: boolean;
  /** The session of the values. Another session clears the trace. */
  sessionId: string | null;
  /** The effective projectile diameter of the session, mm (FR-SCO-006). */
  projectileMm: number | null;
  lastShot: LaneShot | null;
  /** The kind of the next shot, or null when the phase takes no shot (FR-LIVE-010). */
  shotKind: ShotKind | null;
  sessionStatus: Snapshot['status'] | null;
  /** The label of the timer phase, for example "Match". */
  phase: string | null;
  /** The timer of the phase and the client time when it arrived (FR-HUB-013). */
  timer: ReceivedTimer;
  targetId: string | null;
  /** The client time (ms) of the last message from the station. */
  lastDataMs: number | null;
  /** The session values of the results board (FR-HUB-006). */
  summary: SessionSummary | null;
  /** All shots of the session for the ranking (FR-HUB-009); `LaneFeed` keeps them. */
  shots: Shot[];
  shooterId: string | null;
  shooterName: string | null;
  disciplineId: string | null;
  presetName: string | null;
  devices: LaneDevices;
  /** The session uses the simulator and not the devices of the station. */
  simulated: boolean;
}

/** The connection state of a tile. */
export type TileState = 'not_paired' | 'offline' | 'connecting' | 'connected' | 'lost';

function isObject(value: unknown): value is Record<string, unknown> {
  return typeof value === 'object' && value !== null;
}

function parseCollect(value: unknown): LaneCollect {
  const { failed, conflicts, error } = isObject(value) ? value : {};
  return {
    failed: typeof failed === 'number' ? failed : 0,
    conflicts: typeof conflicts === 'number' ? conflicts : 0,
    error: typeof error === 'string' ? error : null,
  };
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
    collect: parseCollect(value.collect),
    clock_difference_ms: typeof value.clock_difference_ms === 'number' ? value.clock_difference_ms : null,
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

/**
 * The clock of the hub minus the clock of this browser, or null. The list
 * was requested at `sent_ms` and came at `received_ms`.
 */
export function hubClockDifference(answer: unknown, sent_ms: number, received_ms: number): number | null {
  const time = isObject(answer) ? answer.time_unix_ms : null;
  return typeof time === 'number' ? clockDifference(time, sent_ms, received_ms) : null;
}

/** The version of the hub, or null for an answer without a version. */
export function hubVersion(answer: unknown): string | null {
  const version = isObject(answer) ? answer.core_version : null;
  return typeof version === 'string' ? version : null;
}

/**
 * The stations that the list leaves out, because another online station has
 * the same station id (FR-HUB-002): the name and the address of each one.
 */
export function duplicateStations(answer: unknown): string[] {
  const discovery = isObject(answer) ? answer.discovery : null;
  const list = isObject(discovery) ? discovery.duplicate_stations : null;
  if (!Array.isArray(list)) return [];
  return list
    .filter(isObject)
    .map(({ name, address }) =>
      typeof address === 'string' ? `${String(name)} (${address})` : String(name),
    );
}

/**
 * The lane numbers that more than one online station has, with the name and
 * the address of each of these stations (FR-HUB-028). A station that is off
 * can be an old one, so it does not count.
 */
export function equalLanes(stations: HubStation[]): { lane: number; stations: string[] }[] {
  const byLane = new Map<number, string[]>();
  for (const station of stations) {
    if (station.state !== 'online') continue;
    const names = byLane.get(station.lane) ?? [];
    byLane.set(station.lane, [...names, `${station.name} (${station.address})`]);
  }
  return [...byLane]
    .filter(([, names]) => names.length > 1)
    .map(([lane, names]) => ({ lane, stations: names }));
}

/** The relay URL of `stationId` on the hub that served the page. */
export function relayUrl(stationId: string, location: { protocol: string; host: string }): string {
  const protocol = location.protocol === 'https:' ? 'wss:' : 'ws:';
  return `${protocol}//${location.host}/api/v1/hub/stations/${encodeURIComponent(stationId)}/ws`;
}

/**
 * The address of the UI of a station for this browser (FR-HUB-015). A
 * station on the computer of the hub has a loopback address there; another
 * device reaches it at the host of the hub.
 */
export function stationUrl(station: HubStation, hubHost: string): string {
  const host = isLoopbackHost(station.address) ? hubHost : station.address;
  return `http://${host.includes(':') && !host.startsWith('[') ? `[${host}]` : host}:${station.port}/`;
}

export function emptyLane(): LaneState {
  return {
    trace: [],
    broken: false,
    sessionId: null,
    projectileMm: null,
    lastShot: null,
    shotKind: null,
    sessionStatus: null,
    phase: null,
    timer: { view: null, receivedMs: 0 },
    targetId: null,
    lastDataMs: null,
    summary: null,
    shots: [],
    shooterId: null,
    shooterName: null,
    disciplineId: null,
    presetName: null,
    devices: NO_PROBLEM,
    simulated: false,
  };
}

/** The shot of a message. A deleted shot gives null, as in the Live view. */
function shotOf(value: unknown): LaneShot | null {
  if (!isObject(value) || value.status === 'deleted') return null;
  const { number, x_mm, y_mm, score_tenths, score_int } = value;
  if (
    typeof number !== 'number' ||
    typeof x_mm !== 'number' ||
    typeof y_mm !== 'number' ||
    typeof score_tenths !== 'number' ||
    typeof score_int !== 'number'
  )
    return null;
  const target_id = value.target_id;
  return {
    number,
    x_mm,
    y_mm,
    score_tenths,
    score_int,
    ...(typeof target_id === 'string' ? { target_id } : {}),
  };
}

/**
 * The shot that the tile draws: the last shot, when it is on the current
 * face. After a target swap, a shot of the former face is not drawn; the
 * tile still shows its score.
 */
export function drawnShot(lane: LaneState): LaneShot | null {
  const shot = lane.lastShot;
  return shot && (shot.target_id ?? lane.targetId) === lane.targetId ? shot : null;
}

/**
 * Half the width of the target in the tile, mm (FR-HUB-027). The black area
 * has the same size as with "Fit black" in the Live view. A shot outside of
 * it shows more of the card. The view does not follow the trace, because
 * many tiles that change their zoom all the time distract.
 */
export function tileHalfWidthMm(
  target: Pick<Target, 'black' | 'card'>,
  shot: Pick<LaneShot, 'x_mm' | 'y_mm'> | null,
  projectileMm: number,
): number {
  const card = Math.min(target.card.width_mm, target.card.height_mm) / 2 / 0.85;
  const black = target.black.diameter_mm / 2 / 0.65;
  const reach = shot ? Math.hypot(shot.x_mm, shot.y_mm) + projectileMm : 0;
  return Math.min(card, Math.max(black, reach));
}

/** The phase and its timer from the timer view of a message. */
function timerOf(value: unknown, nowMs: number): Pick<LaneState, 'phase' | 'timer'> {
  const { kind, label } = isObject(value) ? value : {};
  const name = typeof label === 'string' && label ? label : null;
  return {
    phase: kind === 'target_swap' ? t('timer.targetSwap') : name,
    timer: { view: isTimerView(value) ? value : null, receivedMs: nowMs },
  };
}

/** The device state of a `perf` message (docs/17 §3.8). */
function devicesOf(value: unknown): LaneDevices {
  const { camera, microphone } = isObject(value) ? value : {};
  const problem = (state: unknown) => (state === 'lost' || state === 'missing' ? state : null);
  return { camera: problem(camera), microphone: problem(microphone) };
}

/**
 * The device problems that the tile shows (FR-HUB-024). An old state must
 * not look current, and a simulated session does not use the devices.
 */
export function deviceProblems(lane: LaneState, state: TileState): LaneDevices {
  return state === 'connected' && !lane.simulated ? lane.devices : NO_PROBLEM;
}

/**
 * The lane after `event` at client time `nowMs`. An `aim` sample goes into
 * the trace, a `shot` becomes the last shot, and a `state` gives the
 * session status, the phase, the target and the newest shot of the list.
 * A `timer` comes 4 times per second with the phase and the time left.
 * A `perf` comes each second with the state of the devices.
 * A `gap` breaks the trace, and the end of the tracking clears it: the tile
 * draws no line across lost samples and no trace of a lowered gun (A6).
 */
export function applyLaneEvent(lane: LaneState, event: WireEvent, nowMs: number): LaneState {
  const next: LaneState = { ...lane, lastDataMs: nowMs };
  if (event.type === 'aim' && isObject(event.data)) {
    const { x_mm, y_mm } = event.data;
    if (typeof x_mm === 'number' && typeof y_mm === 'number') {
      const point = lane.broken && lane.trace.length ? { x_mm, y_mm, break: true } : { x_mm, y_mm };
      next.trace = [...lane.trace, point].slice(-TRACE_SAMPLES);
      next.broken = false;
    }
  } else if (event.type === 'gap') {
    next.broken = true;
  } else if (event.type === 'tracking_lost') {
    next.trace = [];
  } else if (event.type === 'shot' || event.type === 'shot.created') {
    const shot = shotOf(event.data);
    if (shot && (lane.lastShot === null || shot.number >= lane.lastShot.number)) next.lastShot = shot;
  } else if (event.type === 'perf' && isObject(event.data)) {
    next.devices = devicesOf(event.data.devices);
  } else if (event.type === 'timer') {
    Object.assign(next, timerOf(event.data, nowMs));
  } else if (event.type === 'state' && isObject(event.data)) {
    const data = event.data;
    if (typeof data.status === 'string') next.sessionStatus = data.status as Snapshot['status'];
    next.targetId = typeof data.target_id === 'string' && data.target_id ? data.target_id : null;
    Object.assign(next, timerOf(data.timer, nowMs));
    const text = (value: unknown) => (typeof value === 'string' && value ? value : null);
    next.sessionId = text(data.session_id);
    next.simulated = data.input_mode === 'simulator';
    next.shotKind = typeof data.shot_kind === 'string' ? (data.shot_kind as ShotKind) : null;
    next.projectileMm = typeof data.projectile_mm === 'number' ? data.projectile_mm : null;
    if (next.sessionId !== lane.sessionId || next.targetId !== lane.targetId) next.trace = [];
    next.summary = isObject(data.summary) ? (data.summary as unknown as SessionSummary) : null;
    next.shooterId = text(data.shooter_id);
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

/**
 * The state of a tile from the station entry and the relay connection. The
 * stream of a lane that is off also tries again. Without data from the lane
 * (`hadData`) no connection is lost (FR-HUB-025).
 */
export function tileState(
  station: HubStation,
  connection: ConnectionState | null,
  hadData = true,
): TileState {
  if (!station.paired) return 'not_paired';
  if (connection === 'connected') return 'connected';
  if (connection === 'reconnecting' && hadData) return 'lost';
  if (station.state === 'offline') return 'offline';
  return 'connecting';
}

/** With more lanes than this, the tiles are small (FR-HUB-025). */
export const MANY_LANES = 12;

/** The element id of the tile of a station. */
export const tileId = (stationId: string) => `hub-tile-${stationId}`;

/** Why a lane of the hub needs help (FR-HUB-025). */
export type LaneTrouble = 'connectionLost' | `${keyof LaneDevices}${Capitalize<DeviceProblem>}`;

/**
 * The troubles of a lane that worked since the start of the page: a lost
 * connection, or a device that gives no data. A lane that is off all day is
 * not a trouble.
 */
export function laneTroubles(lane: LaneState & { state: TileState }): LaneTrouble[] {
  if (lane.state === 'lost') return ['connectionLost'];
  const { camera, microphone } = deviceProblems(lane, lane.state);
  const troubles: LaneTrouble[] = [];
  if (camera) troubles.push(camera === 'lost' ? 'cameraLost' : 'cameraMissing');
  if (microphone) troubles.push(microphone === 'lost' ? 'microphoneLost' : 'microphoneMissing');
  return troubles;
}

/** The time of `ms` (client clock) as a wall-clock time, with the date when it was not today. */
export function wallTime(ms: number): string {
  const time = new Date(Date.now() - (performance.now() - ms));
  const today = time.toDateString() === new Date().toDateString();
  return today ? time.toLocaleTimeString() : time.toLocaleString();
}
