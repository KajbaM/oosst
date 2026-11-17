import {
  CueScheduler,
  parseCue,
  type CueClock,
  type CueHandle,
  type CueOutput,
  type NotPlayedCount,
  type NotPlayedReason,
  type ScheduledCue,
  type SignalCue,
} from './cueScheduler';
import { BeepPlayer, browserAudioContext, type SoundState } from './signalAudio';

/**
 * Signal output of this client (FR-MOD-004, docs/12 §3.3, ADR-015): the
 * cue scheduler, the Web Audio beeps and the light frame. Light cues show
 * a frame on the live view at the cue time. Voice cues are not played yet:
 * the client counts them.
 */

/** The light colours of docs/12 §3.3. */
export type LightColour = 'green' | 'red';

/** How long (ms) the light frame shows after a light cue. */
export const LIGHT_FRAME_MS = 1000;

export interface LightFrame {
  colour: LightColour;
  /** The key of the cue that shows the frame. */
  key: string;
}

export interface SignalOutputState {
  light: LightFrame | null;
  sound: SoundState;
  notPlayed: NotPlayedCount;
  scheduled: readonly ScheduledCue[];
}

const isLightColour = (value: string): value is LightColour => value === 'green' || value === 'red';

export function createSignalOutput(options: { player?: BeepPlayer; now?: () => number } = {}) {
  const now = options.now ?? (() => performance.now());
  const player = options.player ?? new BeepPlayer(browserAudioContext, now);
  const listeners = new Set<() => void>();
  let clock: CueClock | null = null;
  let light: LightFrame | null = null;
  let lightTimer: number | undefined;
  let state: SignalOutputState;

  const delegatingClock: CueClock = {
    toClientMs: (tUs) => clock?.toClientMs(tUs) ?? null,
    toStationUs: (clientMs) => clock?.toStationUs(clientMs) ?? null,
  };

  const showLight = (frame: LightFrame) => {
    light = frame;
    window.clearTimeout(lightTimer);
    lightTimer = window.setTimeout(() => {
      light = null;
      changed();
    }, LIGHT_FRAME_MS);
    changed();
  };

  const output: CueOutput = {
    start(cue: SignalCue, atMs: number): CueHandle | NotPlayedReason {
      if (cue.signal_type === 'beep') return player.play(cue.value, atMs);
      if (cue.signal_type === 'voice') return 'no_voice';
      const colour = cue.value;
      if (!isLightColour(colour)) return 'unknown_value';
      const key = `${cue.t_us}|light|${colour}`;
      const timer = window.setTimeout(() => showLight({ colour, key }), Math.max(0, atMs - now()));
      return { cancel: () => window.clearTimeout(timer) };
    },
  };

  const scheduler = new CueScheduler({ clock: delegatingClock, output, now, onChange: () => changed() });

  const snapshot = (): SignalOutputState => ({
    light,
    sound: player.soundState(),
    notPlayed: scheduler.notPlayed(),
    scheduled: scheduler.scheduled(),
  });

  function changed() {
    state = snapshot();
    for (const listener of listeners) listener();
  }

  state = snapshot();
  player.subscribe(changed);

  return {
    /** The clock of the station stream (docs/17 §3.9). */
    attach(next: CueClock | null): void {
      clock = next;
      if (next) scheduler.clockChanged();
    },
    /** One `signal.cue` message; data that is not a cue is ignored. */
    receive(data: unknown): void {
      const cue = parseCue(data);
      if (cue) scheduler.receive(cue);
    },
    clockChanged(): void {
      scheduler.clockChanged();
    },
    /** Turns the sound on. Call it from a user gesture. */
    turnOnSound(): Promise<void> {
      return player.turnOn();
    },
    subscribe(listener: () => void): () => void {
      listeners.add(listener);
      return () => listeners.delete(listener);
    },
    get(): SignalOutputState {
      return state;
    },
  };
}

/** The signal output of this page. */
export const signalOutput = createSignalOutput();
