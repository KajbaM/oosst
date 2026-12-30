import { useEffect, useImperativeHandle, useRef, type RefObject } from 'react';
import { REPLAY_SPEEDS, type LoopWindow } from './ReplayTransport';
import { playheadAt } from './replayClock';
import { defaultAt } from './settingsSchema';
import type { SceneTrace } from './targetScene';
import { useAutoReplay, useAutoReplayPause, useAutoReplaySpeed } from './targetSettings';
import { useLatest } from './useLatest';
import { useStateOf } from './useStateOf';
import { boolCodec, jsonCodec, numberCodec, useViewSetting } from './viewSettings';

/** Stops the replay at a time (µs), for a click in another view. */
export type SeekRef = RefObject<((at_us: number) => void) | null>;

const loopCodec = jsonCodec(
  (value): value is LoopWindow =>
    typeof value === 'object' &&
    value !== null &&
    typeof (value as LoopWindow).before_ms === 'number' &&
    typeof (value as LoopWindow).after_ms === 'number',
);
/**
 * The replay of a trace (FR-PAR-001, FR-REP-002, FR-REP-003): the playhead, Play, the
 * loop around the shot, and the automatic replay after a shot.
 */
export function useTraceReplay({
  trace,
  targetId,
  autoPlay,
  sampleTimes,
  seekRef,
  onPlayheadChange,
  onPlayingChange,
}: {
  trace: SceneTrace | null;
  targetId: string | undefined;
  /** Start the replay when the trace is loaded. */
  autoPlay: boolean;
  /** Sample times of the trace (µs) for the ±1 sample steps. */
  sampleTimes?: () => number[];
  seekRef?: SeekRef;
  onPlayheadChange?: (t_us: number | null) => void;
  onPlayingChange?: (playing: boolean) => void;
}) {
  const [autoReplay, setAutoReplay] = useAutoReplay();
  const [autoPauseMs] = useAutoReplayPause();
  const [autoSpeedPct] = useAutoReplaySpeed();
  const [speed, setSpeed] = useViewSetting('live', 'replay_speed', numberCodec(0.1, 4, REPLAY_SPEEDS), 1);
  const [loop, setLoop] = useViewSetting('live', 'replay_loop_on', boolCodec, false);
  const [loopWindow, setLoopWindow] = useViewSetting('live', 'replay_loop', loopCodec, {
    before_ms: defaultAt<number>('live.replay_loop.before_ms'),
    after_ms: defaultAt<number>('live.replay_loop.after_ms'),
  });
  const first = trace?.first_t_us ?? 0;
  const last = trace?.last_t_us ?? first;
  const shotUs = trace?.shot_t_us ?? null;
  const canReplay = Boolean(trace?.finished && trace.points > 1 && last > first);
  const bounded = (at: number) => Math.max(first, Math.min(last, at));
  const loopActive = loop && shotUs !== null;
  const loopStart = loopActive ? bounded(shotUs - loopWindow.before_ms * 1000) : first;
  const loopEnd = loopActive ? bounded(shotUs + loopWindow.after_ms * 1000) : last;
  // A replay belongs to one episode, so a new episode ends it at once
  // (E2E-16). History keeps a playing replay on the previous or next shot:
  // it starts with the trace of that shot (FR-REP-002).
  const episode = `${trace?.first_t_us} ${targetId}`;
  const resumes = autoPlay && canReplay;
  const [playhead, setPlayhead] = useStateOf<number | null>(episode, resumes ? loopStart : null);
  const [playing, setPlaying] = useStateOf(episode, resumes);
  // Auto-replay plays at `live.auto_replay.speed_pct`; manual replay at `speed`.
  const [autoPlaying, setAutoPlaying] = useStateOf(episode, false);
  const autoReplayTimer = useRef<number | undefined>(undefined);
  const playheadListener = useLatest(onPlayheadChange);
  useEffect(() => {
    playheadListener.current?.(playhead);
  }, [playhead, playheadListener]);
  function cancelAutoReplay() {
    window.clearTimeout(autoReplayTimer.current);
    autoReplayTimer.current = undefined;
  }
  /** Stops the replay at a time, or with the complete trace (`null`). */
  function stopAt(at: number | null) {
    cancelAutoReplay();
    setPlaying(false);
    setPlayhead(at);
  }
  useImperativeHandle(seekRef, () => stopAt);
  const seek = (at: number) => stopAt(bounded(at));
  function stepSample(direction: -1 | 1) {
    const times = sampleTimes?.() ?? [];
    const now = playhead ?? last;
    const next =
      direction > 0 ? times.find((time) => time > now) : [...times].reverse().find((time) => time < now);
    seek(next ?? (direction > 0 ? last : first));
  }
  function togglePlay() {
    cancelAutoReplay();
    setAutoPlaying(false);
    if (playing) setPlaying(false);
    else if (canReplay) {
      if (playhead === null || playhead >= loopEnd) setPlayhead(loopStart);
      setPlaying(true);
    }
  }

  // Auto-replay (FR-PAR-001): after the post-shot window and the pause.
  const startAutoReplay = useLatest(() => {
    setPlayhead(first);
    setAutoPlaying(true);
    setPlaying(true);
  });
  useEffect(() => {
    if (!autoReplay || !canReplay || shotUs == null || autoPlay) return;
    autoReplayTimer.current = window.setTimeout(() => startAutoReplay.current(), autoPauseMs);
    return cancelAutoReplay;
  }, [autoReplay, canReplay, first, shotUs, autoPauseMs, autoPlay, startAutoReplay]);

  // The replay mode stays while the next shot loads.
  const replays = playing || (autoPlay && !canReplay);
  useEffect(() => onPlayingChange?.(replays), [replays, onPlayingChange]);

  const playSpeed = autoPlaying ? autoSpeedPct / 100 : speed;
  useEffect(() => {
    if (!playing) return;
    const start = autoPlaying ? first : loopStart;
    const end = autoPlaying ? last : loopEnd;
    let origin = Math.max(start, Math.min(end, playhead ?? start));
    // The replay reads performance.now() in each frame. It does not use the
    // time stamp of the animation frame (see replayClock.ts).
    let started = performance.now();
    let frame = 0;
    const step = () => {
      const now = performance.now();
      let at = playheadAt(origin, started, now, playSpeed);
      if (at >= end) {
        if (loopActive && !autoPlaying) {
          origin = start;
          started = now;
          at = start;
        } else {
          setPlayhead(end);
          setPlaying(false);
          setAutoPlaying(false);
          return;
        }
      }
      setPlayhead(at);
      frame = requestAnimationFrame(step);
    };
    frame = requestAnimationFrame(step);
    return () => cancelAnimationFrame(frame);
    // Playback starts from the playhead at the moment Play is pressed; the
    // animation itself advances the playhead, so it must not restart the loop.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [playing, episode, last, playSpeed, loopActive, loopStart, loopEnd]);

  return {
    playhead,
    playing,
    /** The automatic replay plays. */
    autoPlaying,
    playSpeed,
    first,
    last,
    shotUs,
    canReplay,
    speed,
    setSpeed,
    loop,
    setLoop,
    loopActive,
    loopWindow,
    setLoopWindow,
    autoReplay,
    setAutoReplay,
    autoPauseMs,
    autoSpeedPct,
    stopAt,
    seek,
    stepSample,
    togglePlay,
  };
}
