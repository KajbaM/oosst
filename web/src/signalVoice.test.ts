import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { createSignalOutput } from './cueOutput';
import { t, type MessageKey } from './i18n';
import { BeepPlayer } from './signalAudio';
import { voiceText, type SpeechOutput } from './signalVoice';

/** The voice clip ids and texts of docs/12 §3.3. */
const DOCS_12_CLIPS: Record<string, string> = {
  load: 'Load',
  start: 'Start',
  stop: 'Stop',
  unload: 'Unload',
  ready: 'Ready',
  attention: 'Attention',
  preparation_begins: 'Preparation time begins',
  preparation_and_sighting_begins: 'Preparation and sighting time begins',
  sighting_begins: 'Sighting time begins',
  match_begins: 'Match begins',
  ten_minutes: 'Ten minutes remaining',
  five_minutes: 'Five minutes remaining',
  one_minute: 'One minute remaining',
  thirty_seconds: 'Thirty seconds',
  change_target: 'Change target',
  end_of_hold: 'End of hold',
};

/** A clock with session time = client time, and a client time that the test moves with the fake timers. */
function testClock() {
  const base = Date.now();
  return {
    now: () => Date.now() - base,
    clock: { toClientMs: (tUs: number) => tUs / 1000, toStationUs: (ms: number) => ms * 1000 },
  };
}

/** A speech output that records each text. */
function recordingSpeech() {
  const spoken: string[] = [];
  const speech: SpeechOutput = { speak: (text) => void spoken.push(text) };
  return { speech, spoken };
}

/** A beep player without Web Audio. */
const silentPlayer = () => new BeepPlayer(() => null);

beforeEach(() => vi.useFakeTimers());
afterEach(() => vi.useRealTimers());

describe('voice cues (FR-MOD-004, docs/12 §3.3)', () => {
  it('fr_mod_004_voice_text_comes_from_the_catalogue', () => {
    for (const [clip, text] of Object.entries(DOCS_12_CLIPS)) {
      expect(voiceText(clip), clip).toBe(t(`signals.voice.${clip}` as MessageKey));
      expect(voiceText(clip), clip).toBe(text);
    }
    expect(voiceText('no_such_clip')).toBeNull();

    // The client speaks the catalogue text at the cue time and shows it.
    const { now, clock } = testClock();
    const { speech, spoken } = recordingSpeech();
    const output = createSignalOutput({ player: silentPlayer(), speech, now });
    output.attach(clock);
    output.receive({ signal_type: 'voice', value: 'preparation_begins', t_us: 500_000 });
    vi.advanceTimersByTime(499);
    expect(spoken).toEqual([]);
    vi.advanceTimersByTime(1);
    expect(spoken).toEqual(['Preparation time begins']);
    expect(output.get().label?.text).toBe('Preparation time begins');
    expect(output.get().notPlayed.total).toBe(0);
    // A clip id that is not in the catalogue is counted.
    output.receive({ signal_type: 'voice', value: 'no_such_clip', t_us: 1_000_000 });
    expect(output.get().notPlayed).toEqual({ total: 1, reasons: { unknown_value: 1 } });
  });

  it('fr_mod_004_voice_without_speech_synthesis_is_counted', () => {
    const { now, clock } = testClock();
    const output = createSignalOutput({ player: silentPlayer(), speech: null, now });
    output.attach(clock);
    output.receive({ signal_type: 'voice', value: 'load', t_us: 500_000 });
    // The cue is counted at its time, not when it comes.
    expect(output.get().notPlayed.total).toBe(0);
    vi.advanceTimersByTime(500);
    expect(output.get().label?.text).toBe('Load');
    expect(output.get().notPlayed).toEqual({ total: 1, reasons: { no_voice: 1 } });
  });

  it('fr_mod_004_visual_and_mute_choices_change_the_output', () => {
    const { now, clock } = testClock();
    const { speech, spoken } = recordingSpeech();
    const output = createSignalOutput({ player: silentPlayer(), speech, now });
    output.attach(clock);
    // Visual only: the light frame and the label, no speech, nothing counted.
    output.setChoice('visual');
    output.receive({ signal_type: 'voice', value: 'attention', t_us: 500_000 });
    output.receive({ signal_type: 'light', value: 'green', t_us: 600_000 });
    output.receive({ signal_type: 'beep', value: 'short', t_us: 600_000 });
    vi.advanceTimersByTime(500);
    expect(output.get().label?.text).toBe('Attention');
    vi.advanceTimersByTime(100);
    expect(output.get().light?.colour).toBe('green');
    expect(output.get().label?.text).toBe(t('signals.light.green'));
    expect(spoken).toEqual([]);
    expect(output.get().notPlayed.total).toBe(0);
    expect(output.get().scheduled.map((entry) => entry.output)).toEqual(['visual', 'visual', 'none']);
    // Mute: nothing shows and nothing is counted.
    vi.advanceTimersByTime(3000);
    output.setChoice('mute');
    output.receive({ signal_type: 'voice', value: 'stop', t_us: 4_000_000 });
    output.receive({ signal_type: 'light', value: 'red', t_us: 4_000_000 });
    vi.advanceTimersByTime(400);
    expect(output.get().light).toBeNull();
    expect(output.get().label).toBeNull();
    expect(spoken).toEqual([]);
    expect(output.get().notPlayed.total).toBe(0);
    // A change of the choice applies to the cues that are not due yet.
    output.receive({ signal_type: 'voice', value: 'start', t_us: 5_000_000 });
    output.setChoice('play');
    vi.advanceTimersByTime(1000);
    expect(spoken).toEqual(['Start']);
  });
});
