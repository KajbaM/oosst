import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { createSignalOutput } from './cueOutput';
import { CueScheduler, type CueOutput, type SignalCue } from './cueScheduler';
import { BeepPlayer, beepPattern, type AudioContextLike } from './signalAudio';
import { StationStream, sessionToClientMs } from './stream';

class FakeSocket {
  binaryType: BinaryType = 'blob';
  readyState = 0;
  sent: Record<string, unknown>[] = [];
  onopen: ((event: Event) => void) | null = null;
  onclose: ((event: CloseEvent) => void) | null = null;
  onerror: ((event: Event) => void) | null = null;
  onmessage: ((event: MessageEvent) => void) | null = null;
  send(data: string) {
    this.sent.push(JSON.parse(data) as Record<string, unknown>);
  }
  close() {
    this.readyState = 3;
  }
  receive(data: unknown) {
    this.onmessage?.({ data: JSON.stringify(data) } as MessageEvent);
  }
}

/** A stream with one fake socket; `now` is the client clock in ms. */
function connectedStream(onClock: () => void) {
  const socket = new FakeSocket();
  let now = 1000;
  const stream = new StationStream({
    url: 'ws://station/api/v1/ws',
    onEvent: () => undefined,
    onClock,
    createSocket: () => socket,
    now: () => now,
  });
  stream.start();
  socket.readyState = 1;
  socket.onopen?.({} as Event);
  socket.receive({ type: 'welcome', data: { protocol: 'oosst.v1', epoch: 'e1', channels: {} } });
  vi.advanceTimersByTime(0);
  /** Answers a ping sent at `t0` (µs) with station times and a round trip of `rttUs`. */
  const pong = (t0: number, t1: number, rttUs: number, sessionOffsetUs: number) => {
    now = (t0 + rttUs) / 1000;
    socket.receive({ type: 'pong', data: { t0, t1, t2: t1, session_offset_us: sessionOffsetUs } });
  };
  return { stream, socket, pong, setNow: (ms: number) => (now = ms), now: () => now };
}

/** An output that records each start and cancel. */
function recordingOutput() {
  const starts: { cue: SignalCue; atMs: number }[] = [];
  let cancels = 0;
  const output: CueOutput = {
    start(cue, atMs) {
      starts.push({ cue, atMs });
      return { cancel: () => (cancels += 1) };
    },
  };
  return { output, starts, cancels: () => cancels };
}

const beep: SignalCue = { signal_type: 'beep', value: 'short', t_us: 2_000_000 };

beforeEach(() => vi.useFakeTimers());
afterEach(() => vi.useRealTimers());

describe('cue scheduler (FR-MOD-004, docs/12 §3.3)', () => {
  it('fr_mod_004_nfr_lat_006_cue_time_uses_the_clock_offset', () => {
    // docs/17 §3.9: client time = t_us + session_offset_us − offset.
    expect(sessionToClientMs(2_000_000, 500_000, 1_000_000)).toBe(1500);
    const { stream, pong, setNow } = connectedStream(() => undefined);
    expect(stream.toClientMs(beep.t_us)).toBeNull();
    // Ping at client 1000 ms, station receives at 2 000 000 µs, rtt 0:
    // offset = station − client = 1 000 000 µs.
    pong(1_000_000, 2_000_000, 0, 500_000);
    expect(stream.toClientMs(beep.t_us)).toBe(1500);
    expect(stream.toStationUs(1500)).toBe(2_500_000);
    setNow(1100);
    const { output, starts } = recordingOutput();
    const scheduler = new CueScheduler({ clock: stream, output, now: () => 1100 });
    scheduler.receive(beep);
    expect(starts).toEqual([{ cue: beep, atMs: 1500 }]);
    expect(scheduler.scheduled()).toMatchObject([{ cue: beep, atMs: 1500, stationUs: 2_500_000 }]);
    // A second copy of the cue (a replay) is not scheduled again.
    scheduler.receive({ ...beep });
    expect(starts).toHaveLength(1);
    stream.stop();
  });

  it('fr_mod_004_nfr_lat_006_cue_is_rescheduled_when_the_offset_changes', () => {
    let scheduler: CueScheduler | null = null;
    const { stream, pong, now } = connectedStream(() => scheduler?.clockChanged());
    pong(1_000_000, 2_000_000, 20_000, 500_000);
    const { output, starts, cancels } = recordingOutput();
    scheduler = new CueScheduler({ clock: stream, output, now });
    scheduler.receive(beep);
    const first = starts[0].atMs;
    // A better sample (smaller rtt) moves the cue by 1 ms: no change (≤ 2 ms).
    pong(1_010_000, 2_002_000, 2_000, 500_000);
    expect(starts).toHaveLength(1);
    expect(cancels()).toBe(0);
    // A new session offset moves the cue by 5 ms: the cue is scheduled again.
    pong(1_020_000, 2_012_000, 2_000, 505_000);
    expect(cancels()).toBe(1);
    expect(starts).toHaveLength(2);
    expect(starts[1].atMs - first).toBeCloseTo(4, 0);
    expect(scheduler.scheduled().at(-1)?.atMs).toBe(starts[1].atMs);
    // After the cue time, a clock change does not schedule the cue again.
    pong(starts[1].atMs * 1000 + 100_000, 3_000_000, 1_000, 600_000);
    expect(starts).toHaveLength(2);
    stream.stop();
  });

  it('fr_mod_004_new_session_asks_for_a_new_clock_sample', () => {
    const { stream, socket, pong } = connectedStream(() => undefined);
    const state = (seq: number, sessionId: string) =>
      socket.receive({ type: 'state', ch: 'state', seq, t_us: 0, data: { session_id: sessionId } });
    state(1, 's1');
    pong(1_000_000, 2_000_000, 0, 500_000);
    expect(stream.toClientMs(beep.t_us)).toBe(1500);
    const pings = () => socket.sent.filter((message) => message.type === 'ping').length;
    const before = pings();
    // A new session restarts the session clock: the old session offset is not valid.
    state(2, 's2');
    expect(stream.toClientMs(beep.t_us)).toBeNull();
    vi.advanceTimersByTime(0);
    expect(pings()).toBe(before + 1);
    pong(1_100_000, 2_100_000, 0, 1_600_000);
    expect(stream.toClientMs(beep.t_us)).toBe(2600);
    stream.stop();
  });

  it('counts the cues that it cannot play (A10)', () => {
    let clientMs = 1000;
    let synced = true;
    const clock = {
      toClientMs: (tUs: number) => (synced ? tUs / 1000 : null),
      toStationUs: (ms: number) => ms * 1000,
    };
    const { output: recording, starts } = recordingOutput();
    const output: CueOutput = {
      start: (cue, atMs) => (cue.signal_type === 'voice' ? 'no_voice' : recording.start(cue, atMs)),
    };
    const scheduler = new CueScheduler({ clock, output, now: () => clientMs });
    scheduler.receive({ signal_type: 'voice', value: 'ready', t_us: 1_100_000 });
    // A cue more than 500 ms late (for example a replay) is not played.
    scheduler.receive({ signal_type: 'light', value: 'green', t_us: 400_000 });
    // Without a clock sample (a new session), a cue waits for the next sample.
    synced = false;
    scheduler.receive({ signal_type: 'light', value: 'red', t_us: 1_200_000 });
    scheduler.receive({ signal_type: 'beep', value: 'long', t_us: 1_300_000 });
    expect(starts).toHaveLength(0);
    synced = true;
    scheduler.clockChanged();
    expect(starts.map((start) => start.atMs)).toEqual([1200, 1300]);
    // A cue that gets no clock sample in 10 s is counted.
    synced = false;
    scheduler.receive({ signal_type: 'beep', value: 'short', t_us: 2_000_000 });
    clientMs += 10_001;
    scheduler.clockChanged();
    expect(scheduler.notPlayed()).toEqual({ total: 3, reasons: { no_voice: 1, late: 1, no_clock: 1 } });
  });

  it('fr_mod_004_a_new_session_plays_a_cue_with_the_same_session_time', () => {
    let clientMs = 0;
    let offsetMs = 0;
    const clock = {
      toClientMs: (tUs: number) => tUs / 1000 + offsetMs,
      toStationUs: (ms: number) => ms * 1000,
    };
    const { output, starts, cancels } = recordingOutput();
    const scheduler = new CueScheduler({ clock, output, now: () => clientMs });
    scheduler.receive({ signal_type: 'beep', value: 'long', t_us: 1_000_000 });
    scheduler.receive({ signal_type: 'light', value: 'red', t_us: 5_000_000 });
    // After 3 s, a new session starts: the red light of the former session does not come.
    clientMs = offsetMs = 3_000;
    scheduler.stop();
    expect(cancels()).toBe(1);
    scheduler.clockChanged();
    scheduler.receive({ signal_type: 'beep', value: 'long', t_us: 1_000_000 });
    expect(starts.map((start) => start.atMs)).toEqual([1000, 5000, 4000]);
    expect(scheduler.notPlayed().total).toBe(0);
  });
});

/** A Web Audio context that records the scheduled tones. */
function fakeAudio(state: AudioContextState = 'running') {
  const tones: { frequency: number; start: number; stop: number }[] = [];
  /** The sources of `callAt`, and the times of their `stop`. */
  const sources: { onended: (() => void) | null }[] = [];
  const ends: number[] = [];
  const context = {
    state,
    currentTime: 10,
    destination: {},
    onstatechange: null,
    resume: vi.fn(async () => undefined),
    createOscillator() {
      const tone = { frequency: 0, start: Number.NaN, stop: Number.NaN };
      return {
        frequency: {
          set value(hz: number) {
            tone.frequency = hz;
          },
        },
        connect: () => undefined,
        disconnect: () => undefined,
        start: (at: number) => {
          tone.start = at;
          tones.push(tone);
        },
        stop: (at = 0) => {
          tone.stop = at;
        },
      };
    },
    createConstantSource() {
      const source = {
        onended: null as (() => void) | null,
        connect: () => undefined,
        disconnect: () => undefined,
        start: () => undefined,
        stop: (at: number) => void ends.push(at),
      };
      sources.push(source);
      return source;
    },
    createGain() {
      return {
        gain: { setValueAtTime: () => undefined, linearRampToValueAtTime: () => undefined },
        connect: () => undefined,
        disconnect: () => undefined,
      };
    },
  } as unknown as AudioContextLike;
  return { context, tones, sources, ends };
}

describe('a page in the background (FR-MOD-004)', () => {
  beforeEach(() => vi.useFakeTimers());
  afterEach(() => vi.useRealTimers());

  /** An output with sound, its spoken texts, and the client clock. */
  function voiceOutput() {
    const { context, sources, ends } = fakeAudio();
    const clock = { ms: 0 };
    const now = () => clock.ms;
    const spoken: string[] = [];
    const output = createSignalOutput({
      player: new BeepPlayer(() => context, now),
      speech: { speak: (text) => void spoken.push(text) },
      now,
    });
    output.attach({ toClientMs: (tUs) => tUs / 1000, toStationUs: (ms) => ms * 1000 });
    return { output, sources, ends, spoken, clock };
  }

  it('fr_mod_004_the_audio_clock_starts_a_voice_cue_when_the_timer_is_late', () => {
    const { output, sources, ends, spoken, clock } = voiceOutput();
    output.receive({ signal_type: 'voice', value: 'start', t_us: 500_000 });
    expect(ends).toEqual([10.5]);
    // The event is 8 ms early: the voice waits for its time.
    clock.ms = 492;
    sources[0].onended?.();
    expect(spoken).toEqual([]);
    expect(ends.map((end) => Math.round(end * 1000))).toEqual([10_500, 10_008]);
    clock.ms = 500;
    sources[1].onended?.();
    expect(spoken).toEqual(['Start']);
    // The late timer does not speak the cue again.
    vi.advanceTimersByTime(1500);
    expect(spoken).toEqual(['Start']);
  });

  it('fr_mod_004_the_timer_cancels_the_audio_clock', () => {
    const { output, sources, spoken } = voiceOutput();
    output.receive({ signal_type: 'voice', value: 'start', t_us: 500_000 });
    vi.advanceTimersByTime(500);
    expect(spoken).toEqual(['Start']);
    expect(sources[0].onended).toBeNull();
    // A cancelled cue is not spoken.
    output.receive({ signal_type: 'voice', value: 'stop', t_us: 900_000 });
    output.sessionChanged();
    vi.advanceTimersByTime(1500);
    expect(sources[1].onended).toBeNull();
    expect(spoken).toEqual(['Start']);
  });
});

describe('beeps (FR-MOD-004, docs/12 §3.3, Q-MOD-13)', () => {
  it('fr_mod_004_beep_patterns', () => {
    const tone = (offsetMs: number, durationMs: number) => ({ offsetMs, durationMs, frequencyHz: 1000 });
    expect(beepPattern('short')).toEqual([tone(0, 100)]);
    expect(beepPattern('long')).toEqual([tone(0, 500)]);
    expect(beepPattern('double')).toEqual([tone(0, 100), tone(200, 100)]);
    expect(beepPattern('triple')).toEqual([tone(0, 100), tone(200, 100), tone(400, 100)]);
    expect(beepPattern('siren')).toBeNull();

    // The player starts each tone on the audio clock at the cue time.
    const { context, tones } = fakeAudio();
    const player = new BeepPlayer(
      () => context,
      () => 5000,
    );
    expect(player.soundState()).toBe('on');
    const handle = player.play('double', 5250);
    expect(typeof handle).toBe('object');
    const us = (s: number) => Math.round(s * 1e6) / 1e6;
    expect(tones.map((t) => [t.frequency, us(t.start), us(t.stop)])).toEqual([
      [1000, 10.25, 10.35],
      [1000, 10.45, 10.55],
    ]);
    expect(player.play('siren', 5250)).toBe('unknown_value');

    // Before the first user gesture the sound is off: the beep is not played.
    const locked = new BeepPlayer(
      () => fakeAudio('suspended').context,
      () => 0,
    );
    expect(locked.soundState()).toBe('off');
    expect(locked.play('short', 100)).toBe('sound_off');
    expect(
      new BeepPlayer(
        () => null,
        () => 0,
      ).play('short', 100),
    ).toBe('no_audio');
  });
});
