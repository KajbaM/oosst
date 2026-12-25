/**
 * Client cue scheduler (FR-MOD-004, docs/12 §3.3, ADR-015).
 *
 * The station sends `signal.cue` on the `timer` channel before the cue
 * time. The client converts the session time `t_us` to its own clock with
 * the ping/pong offset (docs/17 §3.9) and starts the output at that time.
 * When a new clock sample moves the cue time by more than
 * `RESCHEDULE_MS`, the client schedules the cue again. The client counts
 * each cue that it cannot play, with a reason (A10).
 */

export type SignalType = 'voice' | 'beep' | 'light';

/** `signal.cue` data (docs/17 §3.9). */
export interface SignalCue {
  signal_type: SignalType;
  value: string;
  t_us: number;
}

/** Why a cue was not played. */
export type NotPlayedReason =
  /** The client got no clock sample in the 10 s after the cue. */
  | 'no_clock'
  /** The cue came more than `LATE_LIMIT_MS` after its time, for example in a replay. */
  | 'late'
  /** The browser has no Web Audio. */
  | 'no_audio'
  /** The sound is not on: the page had no user gesture yet. */
  | 'sound_off'
  /** The browser has no speech synthesis: the client shows the voice text only. */
  | 'no_voice'
  /** The speech synthesis of the browser could not speak the voice text. */
  | 'voice_failed'
  /** The cue value is not known. */
  | 'unknown_value';

export interface CueClock {
  /** Client time (ms) of session time `tUs`; null before the first clock sample. */
  toClientMs(tUs: number): number | null;
  /** Station clock (µs) of client time `clientMs`; null before the first clock sample. */
  toStationUs(clientMs: number): number | null;
}

/** What a client does with a cue: play a sound, show it only, or nothing (the signal choice). */
export type CueOutputKind = 'sound' | 'visual' | 'none';

export interface CueHandle {
  cancel(): void;
  output?: CueOutputKind;
}

export interface CueOutput {
  /** Starts the output of `cue` at client time `atMs`, or tells why it cannot. */
  start(cue: SignalCue, atMs: number): CueHandle | NotPlayedReason;
}

/** One scheduled cue. `stationUs` is `atMs` on the station clock. */
export interface ScheduledCue {
  key: string;
  cue: SignalCue;
  atMs: number;
  stationUs: number | null;
  output?: CueOutputKind;
}

export interface NotPlayedCount {
  total: number;
  reasons: Partial<Record<NotPlayedReason, number>>;
}

/** A clock change larger than this (ms) before the cue time schedules the cue again (design decision 1). */
export const RESCHEDULE_MS = 2;
/** A cue that comes later than this (ms) after its time is not played. */
export const LATE_LIMIT_MS = 500;
/** Scheduled cues that the client keeps for the UI and for tests. */
const KEEP_SCHEDULED = 16;
/** A scheduled cue is forgotten this long (ms) after its time. */
const FORGET_AFTER_MS = 10_000;

interface Pending extends ScheduledCue {
  handle: CueHandle | null;
}

export function parseCue(data: unknown): SignalCue | null {
  if (typeof data !== 'object' || data === null) return null;
  const { signal_type: type, value, t_us: tUs } = data as Record<string, unknown>;
  if (type !== 'voice' && type !== 'beep' && type !== 'light') return null;
  if (typeof value !== 'string' || typeof tUs !== 'number') return null;
  return { signal_type: type, value, t_us: tUs };
}

/** The key of a cue: its session time, type and value. */
export const cueKey = (cue: SignalCue) => `${cue.t_us}|${cue.signal_type}|${cue.value}`;

export class CueScheduler {
  private readonly clock: CueClock;
  private readonly output: CueOutput;
  private readonly now: () => number;
  private readonly onChange: () => void;
  private readonly pending = new Map<string, Pending>();
  private readonly seen = new Map<string, number>();
  /** Cues that came before the first clock sample. */
  private readonly waiting = new Map<string, SignalCue>();
  private history: ScheduledCue[] = [];
  private count: NotPlayedCount = { total: 0, reasons: {} };

  constructor(options: { clock: CueClock; output: CueOutput; now?: () => number; onChange?: () => void }) {
    this.clock = options.clock;
    this.output = options.output;
    this.now = options.now ?? (() => performance.now());
    this.onChange = options.onChange ?? (() => undefined);
  }

  /**
   * Schedules one `signal.cue`. A second copy of a cue (a replay) is
   * ignored. Without a clock sample, the cue waits for the next sample.
   */
  receive(cue: SignalCue): void {
    const now = this.now();
    this.forget(now);
    const key = cueKey(cue);
    if (this.seen.has(key)) return;
    const atMs = this.clock.toClientMs(cue.t_us);
    this.seen.set(key, atMs ?? now);
    if (atMs === null) {
      this.waiting.set(key, cue);
      return;
    }
    this.schedule(key, cue, atMs, now);
  }

  /**
   * A new clock sample: schedule each waiting cue, and schedule again each
   * cue whose time moved by more than `RESCHEDULE_MS`.
   */
  clockChanged(): void {
    const now = this.now();
    this.forget(now);
    for (const [key, cue] of this.waiting) {
      const atMs = this.clock.toClientMs(cue.t_us);
      if (atMs === null) continue;
      this.waiting.delete(key);
      this.schedule(key, cue, atMs, now);
    }
    let changed = false;
    for (const entry of this.pending.values()) {
      if (now >= entry.atMs) continue;
      const atMs = this.clock.toClientMs(entry.cue.t_us);
      if (atMs === null || Math.abs(atMs - entry.atMs) <= RESCHEDULE_MS) continue;
      entry.atMs = atMs;
      entry.stationUs = this.clock.toStationUs(atMs);
      this.seen.set(entry.key, atMs);
      this.restart(entry);
      changed = true;
    }
    if (changed) this.onChange();
  }

  /** Starts each cue that is not due yet again, for example after a change of the signal choice. */
  outputChanged(): void {
    const now = this.now();
    let changed = false;
    for (const entry of this.pending.values()) {
      if (now >= entry.atMs) continue;
      this.restart(entry);
      changed = true;
    }
    if (changed) this.onChange();
  }

  /** Counts one cue that the output could not play at its time (A10). */
  countNotPlayed(reason: NotPlayedReason): void {
    this.count = {
      total: this.count.total + 1,
      reasons: { ...this.count.reasons, [reason]: (this.count.reasons[reason] ?? 0) + 1 },
    };
    this.onChange();
  }

  /** The last scheduled cues, oldest first. */
  scheduled(): readonly ScheduledCue[] {
    return this.history;
  }

  notPlayed(): NotPlayedCount {
    return this.count;
  }

  /**
   * Cancels each cue that is not due yet and forgets all cues. The next
   * session can have a cue with the same session time, type and value.
   */
  stop(): void {
    const now = this.now();
    for (const entry of this.pending.values()) if (now < entry.atMs) entry.handle?.cancel();
    this.pending.clear();
    this.waiting.clear();
    this.seen.clear();
  }

  private schedule(key: string, cue: SignalCue, atMs: number, now: number): void {
    this.seen.set(key, atMs);
    if (now - atMs > LATE_LIMIT_MS) return this.countNotPlayed('late');
    const entry: Pending = { key, cue, atMs, stationUs: this.clock.toStationUs(atMs), handle: null };
    if (!this.start(entry)) return;
    this.pending.set(key, entry);
    this.history = [...this.history, this.public(entry)].slice(-KEEP_SCHEDULED);
    this.onChange();
  }

  private start(entry: Pending): boolean {
    const result = this.output.start(entry.cue, entry.atMs);
    if (typeof result === 'string') {
      this.countNotPlayed(result);
      return false;
    }
    entry.handle = result;
    return true;
  }

  private restart(entry: Pending): void {
    entry.handle?.cancel();
    entry.handle = null;
    if (!this.start(entry)) this.pending.delete(entry.key);
    this.history = this.history.map((item) => (item.key === entry.key ? this.public(entry) : item));
  }

  /** Forgets the cues long after their time. A new session can reuse a session time. */
  private forget(now: number): void {
    for (const [key, atMs] of this.seen) {
      if (now - atMs <= FORGET_AFTER_MS) continue;
      this.seen.delete(key);
      this.pending.delete(key);
      if (this.waiting.delete(key)) this.countNotPlayed('no_clock');
    }
  }

  private public(entry: Pending): ScheduledCue {
    return {
      key: entry.key,
      cue: entry.cue,
      atMs: entry.atMs,
      stationUs: entry.stationUs,
      output: entry.handle?.output,
    };
  }
}
