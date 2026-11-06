import {
  ChevronFirst,
  ChevronLast,
  Crosshair,
  Pause,
  Play,
  Repeat,
  RotateCcw,
  StepBack,
  StepForward,
} from 'lucide-react';
import { boundsAt } from './settingsSchema';
import './ReplayTransport.css';

/** Replay speeds (docs/13 §6.1). */
export const REPLAY_SPEEDS = [0.1, 0.25, 0.5, 1, 2, 4];

export interface LoopWindow {
  before_ms: number;
  after_ms: number;
}

interface Props {
  canReplay: boolean;
  playing: boolean;
  playhead: number | null;
  first: number;
  last: number;
  shotUs: number | null;
  speed: number;
  loop: boolean;
  loopWindow: LoopWindow;
  onPlayPause: () => void;
  onShowComplete: () => void;
  onSeek: (at: number) => void;
  onStepSample: (direction: -1 | 1) => void;
  onStepTime: (deltaUs: number) => void;
  onJumpShot: () => void;
  onSpeed: (speed: number) => void;
  onLoop: (loop: boolean) => void;
  onLoopWindow: (window: LoopWindow) => void;
}

const beforeBounds = boundsAt('live.replay_loop.before_ms');
const afterBounds = boundsAt('live.replay_loop.after_ms');

/**
 * Replay transport (FR-REP-002, docs/13 §6.1): play/pause, step ±1 sample,
 * ±100 ms, jump to the shot, loop window around the shot and speeds
 * 0.1×…4×. Used by the live target (auto-replay) and History.
 */
export default function ReplayTransport(props: Props) {
  const { canReplay, playing, playhead, first, last, shotUs, loopWindow } = props;
  const position = (playhead ?? last) - first;
  return (
    <div className="replay-transport" role="group" aria-label="Replay transport">
      <button
        className="button button-secondary icon-button"
        title={playing ? 'Pause replay' : 'Replay trace'}
        aria-label={playing ? 'Pause replay' : 'Replay trace'}
        disabled={!canReplay}
        onClick={props.onPlayPause}
      >
        {playing ? <Pause size={15} /> : <Play size={15} />}
      </button>
      <button
        className="button button-secondary icon-button"
        title="Show complete trace"
        aria-label="Show complete trace"
        disabled={playhead === null}
        onClick={props.onShowComplete}
      >
        <RotateCcw size={15} />
      </button>
      <span className="transport-steps">
        <button
          className="button button-secondary icon-button"
          title="Step back one sample"
          aria-label="Step back one sample"
          disabled={!canReplay}
          onClick={() => props.onStepSample(-1)}
        >
          <ChevronFirst size={15} />
        </button>
        <button
          className="button button-secondary icon-button"
          title="Back 100 ms"
          aria-label="Back 100 ms"
          disabled={!canReplay}
          onClick={() => props.onStepTime(-100_000)}
        >
          <StepBack size={15} />
        </button>
        <button
          className="button button-secondary icon-button"
          title="Forward 100 ms"
          aria-label="Forward 100 ms"
          disabled={!canReplay}
          onClick={() => props.onStepTime(100_000)}
        >
          <StepForward size={15} />
        </button>
        <button
          className="button button-secondary icon-button"
          title="Step forward one sample"
          aria-label="Step forward one sample"
          disabled={!canReplay}
          onClick={() => props.onStepSample(1)}
        >
          <ChevronLast size={15} />
        </button>
        <button
          className="button button-secondary icon-button"
          title="Jump to the shot"
          aria-label="Jump to shot"
          disabled={!canReplay || shotUs === null}
          onClick={props.onJumpShot}
        >
          <Crosshair size={15} />
        </button>
      </span>
      <details className="transport-loop">
        <summary
          className={props.loop ? 'active' : ''}
          title="Loop the replay around the shot"
          aria-label="Loop window"
        >
          <Repeat size={14} />
        </summary>
        <div className="transport-loop-panel">
          <label>
            <input
              type="checkbox"
              checked={props.loop}
              disabled={shotUs === null}
              onChange={(event) => props.onLoop(event.target.checked)}
            />
            Loop around the shot
          </label>
          <label>
            Start before shot (ms)
            <input
              aria-label="Loop start before shot (ms)"
              type="number"
              min={beforeBounds.min}
              max={beforeBounds.max}
              step="100"
              value={loopWindow.before_ms}
              onChange={(event) => {
                const value = Number(event.target.value);
                if (event.target.value !== '' && value >= beforeBounds.min && value <= beforeBounds.max)
                  props.onLoopWindow({ ...loopWindow, before_ms: value });
              }}
            />
          </label>
          <label>
            End after shot (ms)
            <input
              aria-label="Loop end after shot (ms)"
              type="number"
              min={afterBounds.min}
              max={afterBounds.max}
              step="100"
              value={loopWindow.after_ms}
              onChange={(event) => {
                const value = Number(event.target.value);
                if (event.target.value !== '' && value >= afterBounds.min && value <= afterBounds.max)
                  props.onLoopWindow({ ...loopWindow, after_ms: value });
              }}
            />
          </label>
        </div>
      </details>
      <select
        aria-label="Replay speed"
        value={props.speed}
        onChange={(event) => props.onSpeed(Number(event.target.value))}
      >
        {REPLAY_SPEEDS.map((speed) => (
          <option key={speed} value={speed}>
            {speed}x
          </option>
        ))}
      </select>
      <input
        className="replay-position"
        aria-label="Replay position"
        type="range"
        min="0"
        max={Math.max(1, last - first)}
        step="1000"
        value={position}
        disabled={!canReplay}
        onChange={(event) => props.onSeek(first + Number(event.target.value))}
      />
      <output aria-label="Replay time">
        {(Math.max(0, position) / 1_000_000).toFixed(1)} / {((last - first) / 1_000_000).toFixed(1)} s
        {shotUs !== null && playhead !== null && (
          <small> ({((playhead - shotUs) / 1_000_000).toFixed(2)} s)</small>
        )}
      </output>
    </div>
  );
}
