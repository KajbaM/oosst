import {
  CueScheduler,
  cueKey,
  parseCue,
  type CueClock,
  type CueHandle,
  type CueOutputKind,
  type CueOutput,
  type NotPlayedCount,
  type NotPlayedReason,
  type ScheduledCue,
  type SignalCue,
} from './cueScheduler';
import { t } from './i18n';
import { BeepPlayer, browserAudioContext, type SoundState } from './signalAudio';
import type { SignalChoice } from './signalChoice';
import { browserSpeech, voiceText, type SpeechOutput } from './signalVoice';

/**
 * Signal output of this client (FR-MOD-004, docs/12 §3.3, ADR-015): the
 * cue scheduler, the Web Audio beeps, the speech synthesis of voice cues,
 * the light frame and the label. The signal choice of this client selects
 * the output: `play` gives all outputs, `visual` gives only the light frame
 * and the label, and `mute` gives no output.
 */

/** The light colours of docs/12 §3.3. */
export type LightColour = 'green' | 'red';

/** How long (ms) the light frame shows after a light cue. */
export const LIGHT_FRAME_MS = 1000;

/** How long (ms) the label of a voice cue shows. */
export const VOICE_LABEL_MS = 2000;

export interface LightFrame {
  colour: LightColour;
  /** The key of the cue that shows the frame. */
  key: string;
}

/** The large text label of the last light or voice cue. */
export interface SignalLabel {
  text: string;
  /** The key of the cue that shows the label. */
  key: string;
}

export interface SignalOutputState {
  choice: SignalChoice;
  light: LightFrame | null;
  label: SignalLabel | null;
  sound: SoundState;
  notPlayed: NotPlayedCount;
  scheduled: readonly ScheduledCue[];
}

const isLightColour = (value: string): value is LightColour => value === 'green' || value === 'red';

export function createSignalOutput(
  options: {
    player?: BeepPlayer;
    /** The speech output; null when the browser has no speech synthesis. */
    speech?: SpeechOutput | null;
    now?: () => number;
  } = {},
) {
  const now = options.now ?? (() => performance.now());
  const player = options.player ?? new BeepPlayer(browserAudioContext, now);
  const speech = options.speech === undefined ? browserSpeech() : options.speech;
  const listeners = new Set<() => void>();
  let clock: CueClock | null = null;
  let choice: SignalChoice = 'play';
  let light: LightFrame | null = null;
  let lightTimer: number | undefined;
  let label: SignalLabel | null = null;
  let labelTimer: number | undefined;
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

  const showLabel = (next: SignalLabel, durationMs: number) => {
    label = next;
    window.clearTimeout(labelTimer);
    labelTimer = window.setTimeout(() => {
      label = null;
      changed();
    }, durationMs);
    changed();
  };

  /**
   * Calls `action` at client time `atMs`. The timer is exact on a visible
   * page. In the background it is late, and the audio clock calls first.
   */
  const at = (atMs: number, action: () => void, output: CueOutputKind): CueHandle => {
    const cancel = () => {
      window.clearTimeout(timer);
      cancelAudio?.();
    };
    const run = () => {
      cancel();
      action();
    };
    const timer = window.setTimeout(run, Math.max(0, atMs - now()));
    const cancelAudio = player.callAt(atMs, run);
    return { cancel, output };
  };

  const none: CueHandle = { cancel: () => undefined, output: 'none' };

  const output: CueOutput = {
    start(cue: SignalCue, atMs: number): CueHandle | NotPlayedReason {
      const key = cueKey(cue);
      if (cue.signal_type === 'beep') {
        if (choice !== 'play') return none;
        const handle = player.play(cue.value, atMs);
        return typeof handle === 'string' ? handle : { ...handle, output: 'sound' };
      }
      if (cue.signal_type === 'voice') {
        const text = voiceText(cue.value);
        if (text === null) return 'unknown_value';
        if (choice === 'mute') return none;
        const speak = choice === 'play' ? speech : null;
        return at(
          atMs,
          () => {
            showLabel({ text, key }, VOICE_LABEL_MS);
            if (speak) speak.speak(text, () => scheduler.countNotPlayed('voice_failed'));
            // Without speech synthesis the client shows the text and counts the cue as not spoken.
            else if (choice === 'play') scheduler.countNotPlayed('no_voice');
          },
          speak ? 'sound' : 'visual',
        );
      }
      const colour = cue.value;
      if (!isLightColour(colour)) return 'unknown_value';
      if (choice === 'mute') return none;
      return at(
        atMs,
        () => {
          showLight({ colour, key });
          showLabel({ text: t(`signals.light.${colour}`), key }, LIGHT_FRAME_MS);
        },
        'visual',
      );
    },
  };

  const scheduler = new CueScheduler({ clock: delegatingClock, output, now, onChange: () => changed() });

  const snapshot = (): SignalOutputState => ({
    choice,
    light,
    label,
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
    /** Another session: its cues have another session clock. */
    sessionChanged(): void {
      scheduler.stop();
    },
    /** The signal choice of this client. It applies to each cue that is not due yet. */
    setChoice(next: SignalChoice): void {
      if (next === choice) return;
      choice = next;
      scheduler.outputChanged();
      changed();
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
