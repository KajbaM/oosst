import { parseAccess, type Role } from './access';
import { requestJson } from './api';
import {
  clientId,
  isLoopbackHost,
  browser,
  routeToPairing,
  storeClientToken,
  storedClientName,
  storedClientToken,
} from './pairing';
import { ClockSamples, type ClockSample } from './clockSamples';
import { defaultAt } from './settingsSchema';
import type { WireEvent } from './types';
import { t } from './i18n';
import { watchWake } from './wake';
import { isSensorChannel, isSensorFrame, type LiveSensors } from './sensors/liveSensors';

/**
 * WebSocket client of the station protocol `oosst.v1` (docs/17 §3).
 *
 * Implements the client part of FR-NET-002 (handshake, per-channel seq
 * tracking, resume after reconnect, explicit gaps), FR-NET-005 (ping/pong
 * clock offset, `client.perf` at 1 Hz) and FR-DET-009 (`spike_delay`,
 * `aim.retract`). The client gives every live message to `onEvent` in the
 * legacy shape `{type, ch, seq, t_us, data}`: binary aim batches become
 * `aim` events. A server that sends no `welcome` (a test mock) is legacy
 * mode: all its messages go to `onEvent` unchanged.
 */

export const PROTOCOL = 'oosst.v1';
export const AIM_CODE = 0x01;
export const AIM_HEADER_BYTES = 28;
export const AIM_RECORD_BYTES = 20;
/** Reconnect delays (ms); the last value repeats. */
export const RECONNECT_BACKOFF_MS = [250, 500, 1000, 2000, 4000, 5000];
/** Clock sync: 4 pings at connect, then one every 5 s (docs/17 §3.8). */
const PING_BURST = 4;
const PING_BURST_SPACING_MS = 250;
const PING_INTERVAL_MS = 5000;
const PERF_INTERVAL_MS = 1000;
/**
 * A connection without a message for this time is dead: the station sends
 * `perf` each second and answers a ping every 5 s. After a loss of Wi-Fi or
 * a sleep of the tablet, the browser can keep such a socket open for
 * minutes. A socket that does not open in this time is dead too.
 */
const SILENCE_LIMIT_MS = 12_000;
/**
 * The same limit after the page is visible again (FR-NET-013). The client
 * sends a ping at the wake, so a live connection answers much earlier.
 */
const WAKE_LIMIT_MS = 3000;
/** Snapshot requests are at least this far apart. */
const SNAPSHOT_SPACING_MS = 500;
/** Samples older than this on arrival are replays, not live latency. */
const LIVE_LATENCY_LIMIT_MS = 2000;

export type ConnectionState = 'connecting' | 'connected' | 'reconnecting';

/** `welcome.data.station` (docs/17 §3.2, FR-PAR-019). */
export interface StationInfo {
  id: string | null;
  /** The lane name: `station.lane_name`, else the host name. */
  name: string;
  lane_number: number | null;
}

/** The station part of a `welcome`, or null when it has no name. */
export function parseStation(data: unknown): StationInfo | null {
  if (!isObject(data) || typeof data.name !== 'string' || !data.name.trim()) return null;
  return {
    id: typeof data.id === 'string' ? data.id : null,
    name: data.name,
    lane_number: typeof data.lane_number === 'number' ? data.lane_number : null,
  };
}

/** The lane label of the top bar and History, for example "Lane A · 3". */
export function laneLabel(lane: { name: string | null; number: number | null } | null | undefined): string {
  if (!lane) return '';
  return [lane.name, lane.number].filter((part) => part !== null && part !== '').join(' · ');
}

export interface StreamStatus {
  state: ConnectionState;
  /** The station of the last `welcome` (FR-PAR-019). */
  station: StationInfo | null;
  /** `welcome.data.role` and `permissions` (FR-NET-003); null before the welcome. */
  role: Role | null;
  permissions: readonly string[] | null;
  /** `oosst.v1` after a welcome, `legacy` for a server without handshake. */
  protocol: 'oosst.v1' | 'legacy' | null;
  epoch: string | null;
  rttMs: number | null;
  /** Station clock minus client clock (ms), from the best ping. */
  offsetMs: number | null;
  e2eP50Ms: number | null;
  e2eP95Ms: number | null;
  gaps: number;
  reconnects: number;
  aimFirstSeq: number | null;
  aimLastSeq: number | null;
  aimReceived: number;
}

export interface AimSample {
  t_us: number;
  x_mm: number;
  y_mm: number;
  flags: number;
  conf: number;
  methods: number;
}

export interface AimBatch {
  firstSeq: number;
  episodeId: string | null;
  records: AimSample[];
}

/** Decodes one binary `aim` batch (docs/17 §3.5.1); `null` if malformed. */
export function decodeAimBatch(buffer: ArrayBuffer): AimBatch | null {
  if (buffer.byteLength < AIM_HEADER_BYTES) return null;
  const view = new DataView(buffer);
  if (view.getUint8(0) !== AIM_CODE || view.getUint8(1) !== 1) return null;
  const count = view.getUint16(2, true);
  if (buffer.byteLength !== AIM_HEADER_BYTES + count * AIM_RECORD_BYTES) return null;
  const episode = new Uint8Array(buffer, 12, 16);
  const hex = Array.from(episode, (byte) => byte.toString(16).padStart(2, '0')).join('');
  const episodeId = /^0+$/.test(hex)
    ? null
    : `${hex.slice(0, 8)}-${hex.slice(8, 12)}-${hex.slice(12, 16)}-${hex.slice(16, 20)}-${hex.slice(20)}`;
  const records: AimSample[] = [];
  for (let index = 0; index < count; index += 1) {
    const at = AIM_HEADER_BYTES + index * AIM_RECORD_BYTES;
    records.push({
      t_us: Number(view.getBigInt64(at, true)),
      x_mm: view.getFloat32(at + 8, true),
      y_mm: view.getFloat32(at + 12, true),
      flags: view.getUint16(at + 16, true),
      conf: view.getUint8(at + 18),
      methods: view.getUint8(at + 19),
    });
  }
  return { firstSeq: Number(view.getBigUint64(4, true)), episodeId, records };
}

/** NTP-style offset and round trip (µs) from one ping/pong (docs/17 §3.8). */
export function clockSample(t0: number, t1: number, t2: number, t3: number): ClockSample {
  return { offset: (t1 - t0 + (t2 - t3)) / 2, rtt: t3 - t0 - (t2 - t1) };
}

/**
 * Client time (ms) of session time `tUs` (docs/17 §3.9): `t_us +
 * session_offset_us − offset`, where `offset` is the station clock minus
 * the client clock (µs).
 */
export function sessionToClientMs(tUs: number, sessionOffsetUs: number, offsetUs: number): number {
  return (tUs + sessionOffsetUs - offsetUs) / 1000;
}

/** Nearest-rank percentile of `values` (`p` in 0..100). */
export function percentile(values: number[], p: number): number | null {
  if (values.length === 0) return null;
  const sorted = [...values].sort((a, b) => a - b);
  const rank = Math.min(sorted.length - 1, Math.max(0, Math.ceil((p / 100) * sorted.length) - 1));
  return sorted[rank];
}

interface SocketLike {
  binaryType: BinaryType;
  readonly readyState: number;
  onopen: ((event: Event) => void) | null;
  onclose: ((event: CloseEvent) => void) | null;
  onerror: ((event: Event) => void) | null;
  onmessage: ((event: MessageEvent) => void) | null;
  send(data: string): void;
  close(): void;
}

export interface StreamOptions {
  url: string;
  onEvent: (event: WireEvent) => void;
  onStatus?: (status: StreamStatus) => void;
  /** Called after each clock sample, so signal cues can be scheduled again (FR-MOD-004). */
  onClock?: () => void;
  /** The store of the sensor values. Without it, the client gets no sensor frame (FR-SEN-009). */
  sensors?: LiveSensors;
  /** Per-client `display.spike_delay` (default from the settings schema). */
  spikeDelay?: boolean;
  clientName?: string;
  createSocket?: (url: string) => SocketLike;
  /** Client clock in ms (default `performance.now`). */
  now?: () => number;
}

interface Pending {
  resolve: (result: unknown) => void;
  reject: (error: Error) => void;
}

function isObject(value: unknown): value is Record<string, unknown> {
  return typeof value === 'object' && value !== null;
}

/** Default WebSocket URL of the station that served the page. */
export function stationSocketUrl(): string {
  const protocol = window.location.protocol === 'https:' ? 'wss:' : 'ws:';
  return `${protocol}//${window.location.host}/api/v1/ws`;
}

export class StationStream {
  private options: StreamOptions;
  private readonly now: () => number;
  private readonly id = clientId();
  private socket: SocketLike | null = null;
  private stopped = false;
  private attempt = 0;
  private greeted = false;
  /** The client token of the current socket (FR-NET-003). */
  private token: string | null = null;
  private resumeSent = false;
  private epoch: string | null = null;
  private readonly lastSeq = new Map<string, number>();
  /** The channels of the sensors that this client can get. */
  private sensorChannels: string[] = [];
  private readonly timers = new Set<number>();
  /** The planned next attempt to connect. */
  private reconnect: number | undefined;
  private unwatch: (() => void) | null = null;
  private perfInterval: number | undefined;
  private pingInterval: number | undefined;
  private readonly clock = new ClockSamples();
  private sessionOffsetUs: number | null = null;
  /** `session_id` of the last `state` message; undefined before the first one. */
  private sessionId: string | null | undefined = undefined;
  private latencies: number[] = [];
  private lastSnapshotRequest = -Infinity;
  private snapshotPlanned = false;
  /** Client time (ms) of the last message, or of the start of the connect. */
  private lastMessageMs = 0;
  private frames = 0;
  private droppedFrames = 0;
  private lastFrame: number | null = null;
  private renderFps = 0;
  /** The callback that waits for the next frame; 0 while no aim sample arrives. */
  private animation = 0;
  /** An aim sample arrived since the last `client.perf`. */
  private aimArrived = false;
  /** The commands that wait for their `ack` (docs/17 §3.7), by command id. */
  private readonly pending = new Map<string, Pending>();
  private commandCount = 0;
  private status: StreamStatus = {
    state: 'connecting',
    station: null,
    role: null,
    permissions: null,
    protocol: null,
    epoch: null,
    rttMs: null,
    offsetMs: null,
    e2eP50Ms: null,
    e2eP95Ms: null,
    gaps: 0,
    reconnects: 0,
    aimFirstSeq: null,
    aimLastSeq: null,
    aimReceived: 0,
  };

  constructor(options: StreamOptions) {
    this.options = options;
    this.now = options.now ?? (() => performance.now());
  }

  /**
   * Changes the spike delay of this client (FR-DET-009). The station reads
   * it from `hello`, so an open socket closes and the client connects
   * again with a resume: no message is lost.
   */
  setSpikeDelay(spikeDelay: boolean): void {
    if (spikeDelay === (this.options.spikeDelay ?? defaultAt<boolean>('display.spike_delay'))) return;
    this.options = { ...this.options, spikeDelay };
    this.socket?.close();
  }

  start(): void {
    this.stopped = false;
    if (this.options.sensors) this.options.sensors.onWanted = () => this.subscribeSensors();
    this.connect();
    this.perfInterval = window.setInterval(() => this.reportPerf(), PERF_INTERVAL_MS);
    this.unwatch = watchWake(
      () => this.wake(),
      // The browser draws no frames of a hidden page: they are not lost frames.
      () => (this.lastFrame = null),
    );
  }

  stop(): void {
    this.stopped = true;
    if (this.options.sensors) this.options.sensors.onWanted = null;
    this.unwatch?.();
    this.unwatch = null;
    for (const timer of this.timers) window.clearTimeout(timer);
    window.clearInterval(this.perfInterval);
    window.clearInterval(this.pingInterval);
    this.timers.clear();
    this.snapshotPlanned = false;
    this.stopFrames();
    this.socket?.close();
    this.socket = null;
    this.failPending();
  }

  /**
   * Sends the command `name` on the socket (docs/17 §3.7). The promise
   * gives the `ack` result, or an error with the rejection message. A
   * command fails when the socket is not open or closes before the ack.
   */
  command(name: string, args: Record<string, unknown> = {}): Promise<unknown> {
    if (!this.socket || this.socket.readyState !== 1)
      return Promise.reject(new Error(t('station.stationNotConnected')));
    this.commandCount += 1;
    const id = `c-${this.commandCount}`;
    return new Promise((resolve, reject) => {
      this.pending.set(id, { resolve, reject });
      this.send({ type: 'cmd', id, data: { name, args } });
    });
  }

  /** Gives the result or the error of an `ack` to its command. */
  private acknowledge(message: WireEvent & { id?: unknown }): void {
    const command = typeof message.id === 'string' ? this.pending.get(message.id) : undefined;
    if (!command || !isObject(message.data)) return;
    this.pending.delete(message.id as string);
    const data = message.data;
    if (data.ok === true) command.resolve(data.result);
    else {
      const error = isObject(data.error) ? data.error : {};
      command.reject(
        new Error(typeof error.message === 'string' ? error.message : t('station.stationCommandFailed')),
      );
    }
  }

  private failPending(): void {
    for (const command of this.pending.values())
      command.reject(new Error(t('station.connectionStationClosed')));
    this.pending.clear();
  }

  /**
   * Asks the station for a fresh snapshot (after a gap). A request soon
   * after another one goes out later: the first snapshot does not have the
   * messages that a second gap lost.
   */
  requestSnapshot(): void {
    if (this.snapshotPlanned) return;
    const now = this.now();
    const wait = this.lastSnapshotRequest + SNAPSHOT_SPACING_MS - now;
    if (wait > 0) {
      this.snapshotPlanned = true;
      this.after(wait, () => {
        this.snapshotPlanned = false;
        this.lastSnapshotRequest = -Infinity;
        this.requestSnapshot();
      });
      return;
    }
    this.lastSnapshotRequest = now;
    this.send({ type: 'snapshot.get' });
  }

  private after(ms: number, run: () => void): number {
    const timer = window.setTimeout(() => {
      this.timers.delete(timer);
      run();
    }, ms);
    this.timers.add(timer);
    return timer;
  }

  /** Changes the status; `notify` false defers the UI update to the 1 Hz tick. */
  private update(change: Partial<StreamStatus>, notify = true): void {
    this.status = { ...this.status, ...change };
    if (notify) this.options.onStatus?.(this.status);
  }

  private send(message: object): void {
    if (this.socket && this.socket.readyState === 1) this.socket.send(JSON.stringify(message));
  }

  private connect(): void {
    if (this.stopped) return;
    const socket = (this.options.createSocket ?? ((url: string) => new WebSocket(url)))(this.options.url);
    socket.binaryType = 'arraybuffer';
    this.socket = socket;
    this.greeted = false;
    this.lastMessageMs = this.now();
    let opened = false;
    socket.onopen = () => {
      opened = true;
      this.update({ state: 'connected' });
      this.resumeSent = this.epoch !== null && this.lastSeq.size > 0;
      const token = storedClientToken();
      this.token = token;
      const resume = this.resumeSent
        ? {
            epoch: this.epoch,
            from_seq: Object.fromEntries([...this.lastSeq].map(([ch, seq]) => [ch, seq + 1])),
          }
        : null;
      this.send({
        type: 'hello',
        data: {
          protocol: PROTOCOL,
          client_id: this.id,
          client_name: this.options.clientName ?? storedClientName(),
          // A paired client sends its token; a loopback client has none (docs/17 §3.2).
          ...(token ? { token } : {}),
          want: ['*'],
          spike_delay: this.options.spikeDelay ?? defaultAt<boolean>('display.spike_delay'),
          resume,
        },
      });
    };
    socket.onclose = () => {
      if (this.socket !== socket) return;
      this.socket = null;
      window.clearInterval(this.pingInterval);
      this.failPending();
      if (this.stopped) return;
      if (!opened) this.probeAccess();
      const delay = RECONNECT_BACKOFF_MS[Math.min(this.attempt, RECONNECT_BACKOFF_MS.length - 1)];
      this.attempt += 1;
      this.update({ state: 'reconnecting', reconnects: this.status.reconnects + 1 });
      this.reconnect = this.after(delay, () => this.connect());
    };
    socket.onerror = () => socket.close();
    socket.onmessage = (message: MessageEvent) => {
      if (this.socket !== socket) return;
      this.lastMessageMs = this.now();
      if (message.data instanceof ArrayBuffer) this.receiveBinary(message.data);
      else if (typeof message.data === 'string') this.receiveText(message.data);
    };
  }

  /**
   * The page is visible again or the network came back (FR-NET-013). A
   * client that waits for its next attempt connects at once. An open socket
   * must give a message soon, or it is dead.
   */
  private wake(): void {
    if (this.stopped) return;
    if (!this.socket) {
      window.clearTimeout(this.reconnect);
      if (this.reconnect !== undefined) this.timers.delete(this.reconnect);
      this.attempt = 0;
      this.connect();
      return;
    }
    // A connection that starts has its own time limit.
    if (this.socket.readyState !== 1) return;
    const socket = this.socket;
    const since = this.now();
    this.ping();
    this.after(WAKE_LIMIT_MS, () => {
      if (this.socket === socket && this.lastMessageMs < since) this.checkSilence(0);
    });
  }

  /**
   * Ends a dead connection and connects again (FR-NET-002). The close event
   * of a dead socket can take a minute, so the client does not wait for it.
   * An open socket without a `welcome` (legacy mode) has no such check.
   */
  private checkSilence(limitMs = SILENCE_LIMIT_MS): void {
    const socket = this.socket;
    if (!socket || (socket.readyState === 1 && !this.greeted)) return;
    if (this.now() - this.lastMessageMs <= limitMs) return;
    const closed = socket.onclose;
    socket.onopen = socket.onclose = socket.onerror = socket.onmessage = null;
    closed?.call(socket as WebSocket, new CloseEvent('close'));
    socket.close();
  }

  private receiveText(text: string): void {
    let parsed: unknown;
    try {
      parsed = JSON.parse(text);
    } catch {
      return;
    }
    if (!isObject(parsed) || typeof parsed.type !== 'string') return;
    const message = parsed as unknown as WireEvent & { id?: unknown };
    switch (message.type) {
      case 'welcome':
        return this.welcome(message.data);
      case 'pong':
        return this.pong(message.data);
      case 'ack':
        return this.acknowledge(message);
      case 'snapshot':
        if (isObject(message.data)) this.dispatchSnapshot(message.data.snapshot);
        return;
      case 'gap':
        return this.gap(message);
      case 'error':
        this.refused(message.data);
        break;
      default:
        break;
    }
    if (this.greeted && typeof message.ch === 'string' && typeof message.seq === 'number') {
      if (!this.accept(message.ch, message.seq)) return;
    }
    this.emit(message);
  }

  /**
   * The owner revoked this client (FR-NET-006), or the station refused its
   * token: the client forgets the token and goes to `/pair`. A new pairing
   * of this browser also revokes the old token, so this applies only when
   * the socket used the token that is still stored.
   */
  private refused(data: unknown): void {
    if (!isObject(data) || (data.code !== 'revoked' && data.code !== 'unauthorized')) return;
    if (storedClientToken() !== this.token) return;
    storeClientToken(null);
    routeToPairing(data.code);
  }

  /**
   * A browser hides the HTTP status of a refused upgrade. After a socket
   * closes before it opens, a remote client asks for its pairing: a 401
   * there sends it to `/pair` (`requestJson`). The answer for a valid token
   * sets the token cookie again, which the next upgrade needs (FR-NET-015).
   * A loopback client does not ask.
   */
  private probeAccess(): void {
    if (isLoopbackHost(browser.hostname())) return;
    requestJson(storedClientToken() ? '/api/v1/pairing/me' : '/api/v1/session').catch(() => {});
  }

  /** Passes a message to the app. A `station` message on the `state` channel changes the lane (FR-PAR-019). */
  private emit(message: WireEvent): void {
    if (message.type === 'state' && isObject(message.data)) this.observeSession(message.data.session_id);
    if (message.type === 'station') {
      const station = parseStation(message.data);
      if (station) this.update({ station });
    }
    this.options.onEvent(message);
  }

  /**
   * A new session starts its clock at 0, so the session offset of the old
   * session is not valid. The client forgets it and asks for a new clock
   * sample at once, so it can schedule the first cues (FR-MOD-004).
   */
  private observeSession(sessionId: unknown): void {
    const id = typeof sessionId === 'string' ? sessionId : null;
    const changed = this.sessionId !== undefined && id !== this.sessionId;
    this.sessionId = id;
    if (!changed || !this.greeted) return;
    this.sessionOffsetUs = null;
    this.pingBurst();
  }

  private pingBurst(): void {
    for (let index = 0; index < PING_BURST; index += 1)
      this.after(index * PING_BURST_SPACING_MS, () => this.ping());
  }

  private welcome(data: unknown): void {
    if (!isObject(data)) return;
    const epoch = typeof data.epoch === 'string' ? data.epoch : null;
    const resumed = this.resumeSent && epoch !== null && epoch === this.epoch;
    this.greeted = true;
    this.attempt = 0;
    if (!resumed) {
      this.lastSeq.clear();
      if (isObject(data.channels)) {
        for (const [ch, info] of Object.entries(data.channels)) {
          // A sensor value has no resume: only the newest one shows.
          if (isObject(info) && typeof info.last_seq === 'number' && !isSensorChannel(ch))
            this.lastSeq.set(ch, info.last_seq);
        }
      }
      if (epoch !== this.epoch) this.update({ aimFirstSeq: null, aimLastSeq: null, aimReceived: 0 });
      this.dispatchSnapshot(data.snapshot);
    }
    this.epoch = epoch;
    this.sensorChannels = Object.keys(isObject(data.binary_codes) ? data.binary_codes : {}).filter(
      isSensorChannel,
    );
    this.options.sensors?.welcome(data.binary_codes);
    if (!this.options.sensors?.wanted) this.subscribeSensors();
    this.update({ protocol: PROTOCOL, epoch, station: parseStation(data.station), ...parseAccess(data) });
    this.clock.clear();
    this.pingBurst();
    window.clearInterval(this.pingInterval);
    this.pingInterval = window.setInterval(() => this.ping(), PING_INTERVAL_MS);
  }

  /**
   * The station sends all channels to a new connection. The client gets the
   * sensor channels only while a view shows the values (FR-SEN-009).
   */
  private subscribeSensors(): void {
    if (!this.greeted) return;
    const type = this.options.sensors?.wanted ? 'subscribe' : 'unsubscribe';
    for (const ch of this.sensorChannels) this.send({ type, data: { ch } });
  }

  /** Replays the snapshot messages (latest `state`, `trace_settings`, …). */
  private dispatchSnapshot(snapshot: unknown): void {
    if (!isObject(snapshot) || !Array.isArray(snapshot.messages)) return;
    for (const message of snapshot.messages) {
      if (isObject(message) && typeof message.type === 'string') this.emit(message as unknown as WireEvent);
    }
  }

  /** Seq bookkeeping: drops duplicates, turns a jump into an explicit gap. */
  private accept(ch: string, seq: number): boolean {
    const last = this.lastSeq.get(ch);
    if (last !== undefined && seq <= last) return false;
    if (last !== undefined && seq > last + 1) {
      this.gap({ type: 'gap', ch, data: { from_seq: last + 1, to_seq: seq - 1, reason: 'client_detected' } });
    }
    this.lastSeq.set(ch, seq);
    return true;
  }

  private gap(message: WireEvent): void {
    const data = isObject(message.data) ? message.data : {};
    this.update({ gaps: this.status.gaps + 1 });
    // The live value of a sensor needs no earlier frame, and the trace has no gap.
    if (isSensorChannel(message.ch)) return;
    // A new station run: the welcome snapshot already reset the view.
    if (data.reason === 'epoch') return;
    if (typeof message.ch === 'string' && typeof data.to_seq === 'number') {
      this.lastSeq.set(message.ch, Math.max(this.lastSeq.get(message.ch) ?? 0, data.to_seq));
    }
    this.options.onEvent(message);
    this.requestSnapshot();
  }

  private receiveBinary(buffer: ArrayBuffer): void {
    if (isSensorFrame(buffer)) {
      this.options.sensors?.receive(buffer, this.now());
      return;
    }
    const batch = decodeAimBatch(buffer);
    if (!batch) return;
    const now = this.now();
    this.aimArrived = true;
    this.measureFrames();
    batch.records.forEach((record, index) => {
      const seq = batch.firstSeq + index;
      if (!this.accept('aim', seq)) return;
      this.update(
        {
          aimFirstSeq: this.status.aimFirstSeq ?? seq,
          aimLastSeq: seq,
          aimReceived: this.status.aimReceived + 1,
        },
        false,
      );
      this.observeLatency(record.t_us, now);
      const data: Record<string, unknown> = {
        x_mm: record.x_mm,
        y_mm: record.y_mm,
        flags: record.flags,
        conf: record.conf,
        methods: record.methods,
      };
      if (batch.episodeId) data.episode_id = batch.episodeId;
      this.options.onEvent({ type: 'aim', ch: 'aim', seq, t_us: record.t_us, data });
    });
  }

  /** Client time (ms) of session time `tUs`; null before the first clock sample (FR-MOD-004). */
  toClientMs(tUs: number): number | null {
    const best = this.clock.best();
    if (!best || this.sessionOffsetUs === null) return null;
    return sessionToClientMs(tUs, this.sessionOffsetUs, best.offset);
  }

  /** Station clock (µs) of client time `clientMs`; null before the first clock sample. */
  toStationUs(clientMs: number): number | null {
    const best = this.clock.best();
    return best ? clientMs * 1000 + best.offset : null;
  }

  private observeLatency(tUs: number, nowMs: number): void {
    const best = this.clock.best();
    if (!best || this.sessionOffsetUs === null) return;
    const latencyMs = nowMs - sessionToClientMs(tUs, this.sessionOffsetUs, best.offset);
    if (latencyMs >= 0 && latencyMs <= LIVE_LATENCY_LIMIT_MS) this.latencies.push(latencyMs);
  }

  private ping(): void {
    this.send({ type: 'ping', data: { t0: this.now() * 1000 } });
  }

  private pong(data: unknown): void {
    if (!isObject(data)) return;
    const { t0, t1, t2, session_offset_us: sessionOffset } = data;
    if (typeof t0 !== 'number' || typeof t1 !== 'number' || typeof t2 !== 'number') return;
    this.clock.add(clockSample(t0, t1, t2, this.now() * 1000));
    if (typeof sessionOffset === 'number') this.sessionOffsetUs = sessionOffset;
    const best = this.clock.best();
    if (best) this.update({ rttMs: best.rtt / 1000, offsetMs: best.offset / 1000 });
    this.options.onClock?.();
  }

  /**
   * Counts the frames of the browser while aim samples arrive. A callback in
   * each frame keeps the browser awake, so a page without a live trace has
   * no such callback (NFR-PERF-005).
   */
  private measureFrames(): void {
    if (this.animation || typeof window.requestAnimationFrame !== 'function') return;
    const frame = (time: number) => {
      if (this.stopped) return;
      if (this.lastFrame !== null) {
        const missed = Math.round((time - this.lastFrame) / (1000 / 60)) - 1;
        if (missed > 0) this.droppedFrames += missed;
      }
      this.lastFrame = time;
      this.frames += 1;
      this.animation = window.requestAnimationFrame(frame);
    };
    this.animation = window.requestAnimationFrame(frame);
  }

  private stopFrames(): void {
    if (this.animation && typeof window.cancelAnimationFrame === 'function')
      window.cancelAnimationFrame(this.animation);
    this.animation = 0;
    this.lastFrame = null;
  }

  /** 1 Hz `client.perf` (docs/17 §3.8) and the status for the UI. */
  private reportPerf(): void {
    this.checkSilence();
    const measured = this.animation !== 0;
    if (!this.aimArrived) this.stopFrames();
    this.aimArrived = false;
    this.renderFps = this.frames * (1000 / PERF_INTERVAL_MS);
    this.frames = 0;
    const p50 = percentile(this.latencies, 50);
    const p95 = percentile(this.latencies, 95);
    this.latencies = [];
    this.update({ e2eP50Ms: p50, e2eP95Ms: p95 });
    if (!this.greeted) return;
    const perf: Record<string, number> = {
      // Without a live trace, the client does not count frames.
      ...(measured ? { render_fps: this.renderFps } : {}),
      dropped_render_frames: this.droppedFrames,
      gaps: this.status.gaps,
      aim_received: this.status.aimReceived,
      reconnects: this.status.reconnects,
    };
    if (p50 !== null && p95 !== null) Object.assign(perf, { e2e_p50_ms: p50, e2e_p95_ms: p95 });
    if (this.status.rttMs !== null && this.status.offsetMs !== null) {
      Object.assign(perf, { rtt_ms: this.status.rttMs, offset_ms: this.status.offsetMs });
    }
    this.send({ type: 'client.perf', data: perf });
  }
}
