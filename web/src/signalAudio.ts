import type { CueHandle, NotPlayedReason } from './cueScheduler';

/**
 * Web Audio beeps (FR-MOD-004, docs/12 §3.3, ADR-015).
 *
 * A beep pattern is a list of tones. The player starts each tone on the
 * audio clock at the cue time. It maps the client clock to the audio clock
 * with `getOutputTimestamp()`, so the output latency is included.
 */

/** One tone of a beep pattern; `offsetMs` is from the cue time. */
export interface Tone {
  offsetMs: number;
  durationMs: number;
  frequencyHz: number;
}

const BEEP_HZ = 1000;
const SHORT_MS = 100;
const LONG_MS = 500;
const GAP_MS = 100;
/** Peak gain of a tone, and the ramp at each end so the tone does not click. */
const GAIN = 0.5;
const RAMP_S = 0.005;

const tones = (count: number, durationMs: number): Tone[] =>
  Array.from({ length: count }, (_, index) => ({
    offsetMs: index * (durationMs + GAP_MS),
    durationMs,
    frequencyHz: BEEP_HZ,
  }));

/**
 * The tones of a beep pattern id (docs/12 §3.3): `short` 100 ms at 1 kHz,
 * `long` 500 ms, `double` 2 × 100 ms with a 100 ms gap. `triple` is
 * 3 × 100 ms with 100 ms gaps (Q-MOD-13). Null for an unknown id.
 */
export function beepPattern(value: string): Tone[] | null {
  switch (value) {
    case 'short':
      return tones(1, SHORT_MS);
    case 'long':
      return tones(1, LONG_MS);
    case 'double':
      return tones(2, SHORT_MS);
    case 'triple':
      return tones(3, SHORT_MS);
    default:
      return null;
  }
}

/** The part of `AudioContext` that the player uses. */
export interface AudioContextLike {
  readonly state: AudioContextState;
  readonly currentTime: number;
  readonly destination: AudioNode;
  onstatechange: ((this: AudioContext, event: Event) => unknown) | null;
  createOscillator(): OscillatorNode;
  createGain(): GainNode;
  createConstantSource(): ConstantSourceNode;
  resume(): Promise<void>;
  getOutputTimestamp?(): AudioTimestamp;
}

/** `on`: beeps play. `off`: no user gesture yet. `unavailable`: no Web Audio. */
export type SoundState = 'on' | 'off' | 'unavailable';

/** The browser audio context, or null when the browser has no Web Audio. */
export function browserAudioContext(): AudioContextLike | null {
  if (typeof window === 'undefined' || typeof window.AudioContext !== 'function') return null;
  try {
    return new window.AudioContext();
  } catch {
    return null;
  }
}

export class BeepPlayer {
  private readonly createContext: () => AudioContextLike | null;
  private readonly now: () => number;
  private context: AudioContextLike | null | undefined;
  private readonly listeners = new Set<() => void>();

  constructor(createContext: () => AudioContextLike | null, now: () => number = () => performance.now()) {
    this.createContext = createContext;
    this.now = now;
  }

  soundState(): SoundState {
    const context = this.audio();
    if (!context) return 'unavailable';
    return context.state === 'running' ? 'on' : 'off';
  }

  /** Calls `listener` when the sound state changes. Returns the unsubscribe function. */
  subscribe(listener: () => void): () => void {
    this.listeners.add(listener);
    return () => this.listeners.delete(listener);
  }

  /** Turns the sound on. Call it from a user gesture (the autoplay rule of ADR-015). */
  async turnOn(): Promise<void> {
    const context = this.audio();
    if (!context || context.state === 'running') return;
    try {
      await context.resume();
    } catch {
      // The browser refused: the state stays `off`, and the button stays.
    }
    this.notify();
  }

  /** Starts the beep pattern `value` at client time `atMs`. */
  play(value: string, atMs: number): CueHandle | NotPlayedReason {
    const pattern = beepPattern(value);
    if (!pattern) return 'unknown_value';
    const context = this.audio();
    if (!context) return 'no_audio';
    if (context.state !== 'running') return 'sound_off';
    const startS = this.audioTime(context, atMs);
    const nodes = pattern.map((tone) => {
      const at = startS + tone.offsetMs / 1000;
      const end = at + tone.durationMs / 1000;
      const oscillator = context.createOscillator();
      const gain = context.createGain();
      oscillator.frequency.value = tone.frequencyHz;
      gain.gain.setValueAtTime(0, at);
      gain.gain.linearRampToValueAtTime(GAIN, at + RAMP_S);
      gain.gain.setValueAtTime(GAIN, end - RAMP_S);
      gain.gain.linearRampToValueAtTime(0, end);
      oscillator.connect(gain);
      gain.connect(context.destination);
      oscillator.start(at);
      oscillator.stop(end);
      return { oscillator, gain };
    });
    return {
      cancel: () => {
        for (const { oscillator, gain } of nodes) {
          try {
            oscillator.stop();
          } catch {
            // The tone did not start or already stopped.
          }
          oscillator.disconnect();
          gain.disconnect();
        }
      },
    };
  }

  /**
   * Calls `action` at client time `atMs` with an event of the audio clock.
   * A browser starts the timers of a page in the background up to 1 s late,
   * but not this event. Returns the function that cancels the call, or null
   * when the sound is not on.
   */
  callAt(atMs: number, action: () => void): (() => void) | null {
    const context = this.audio();
    if (context?.state !== 'running') return null;
    let cancel: () => void;
    // The audio clock moves in steps of one buffer, so the event can be some
    // milliseconds early. A second event then waits for the rest.
    const wait = () => {
      cancel = this.after(context, Math.max(0, atMs - this.now()), () =>
        this.now() < atMs ? wait() : action(),
      );
    };
    wait();
    return () => cancel();
  }

  /** Calls `action` after `waitMs` on the audio clock. Returns the function that cancels the call. */
  private after(context: AudioContextLike, waitMs: number, action: () => void): () => void {
    // A browser can ignore a source without a connection to the output.
    const source = context.createConstantSource();
    const silence = context.createGain();
    silence.gain.value = 0;
    source.connect(silence);
    silence.connect(context.destination);
    const end = () => {
      source.onended = null;
      source.disconnect();
      silence.disconnect();
    };
    source.onended = () => {
      end();
      action();
    };
    source.start();
    // Not `audioTime`: the output latency would make the event early.
    source.stop(context.currentTime + waitMs / 1000);
    return end;
  }

  /** The audio clock time (s) of client time `atMs`, not before the current audio time. */
  private audioTime(context: AudioContextLike, atMs: number): number {
    const stamp = context.getOutputTimestamp?.();
    const base =
      stamp && stamp.contextTime !== undefined && stamp.performanceTime
        ? { audioS: stamp.contextTime, clientMs: stamp.performanceTime }
        : { audioS: context.currentTime, clientMs: this.now() };
    return Math.max(context.currentTime, base.audioS + (atMs - base.clientMs) / 1000);
  }

  private audio(): AudioContextLike | null {
    if (this.context === undefined) {
      this.context = this.createContext();
      if (this.context) this.context.onstatechange = () => this.notify();
    }
    return this.context;
  }

  private notify(): void {
    for (const listener of this.listeners) listener();
  }
}
