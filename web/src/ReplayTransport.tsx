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
import { t } from './i18n';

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
  /** Whether the UI mode shows the loop window fields (FR-UI-008); default shown. */
  loopWindowShown?: boolean;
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
  const { canReplay, playing, playhead, first, last, shotUs, loopWindow, loopWindowShown = true } = props;
  const position = (playhead ?? last) - first;
  return (
    <div className="replay-transport" role="group" aria-label={t('replay.replayTransport')}>
      <button
        className="button button-secondary icon-button"
        title={playing ? t('replay.pauseReplay') : t('replay.replayTrace')}
        aria-label={playing ? t('replay.pauseReplay') : t('replay.replayTrace')}
        disabled={!canReplay}
        onClick={props.onPlayPause}
      >
        {playing ? <Pause size={15} /> : <Play size={15} />}
      </button>
      <button
        className="button button-secondary icon-button"
        title={t('replay.showCompleteTrace')}
        aria-label={t('replay.showCompleteTrace')}
        disabled={playhead === null}
        onClick={props.onShowComplete}
      >
        <RotateCcw size={15} />
      </button>
      <span className="transport-steps">
        <button
          className="button button-secondary icon-button"
          title={t('replay.stepBackOneSample')}
          aria-label={t('replay.stepBackOneSample')}
          disabled={!canReplay}
          onClick={() => props.onStepSample(-1)}
        >
          <ChevronFirst size={15} />
        </button>
        <button
          className="button button-secondary icon-button"
          title={t('replay.back100Ms')}
          aria-label={t('replay.back100Ms')}
          disabled={!canReplay}
          onClick={() => props.onStepTime(-100_000)}
        >
          <StepBack size={15} />
        </button>
        <button
          className="button button-secondary icon-button"
          title={t('replay.forward100Ms')}
          aria-label={t('replay.forward100Ms')}
          disabled={!canReplay}
          onClick={() => props.onStepTime(100_000)}
        >
          <StepForward size={15} />
        </button>
        <button
          className="button button-secondary icon-button"
          title={t('replay.stepForwardOneSample')}
          aria-label={t('replay.stepForwardOneSample')}
          disabled={!canReplay}
          onClick={() => props.onStepSample(1)}
        >
          <ChevronLast size={15} />
        </button>
        <button
          className="button button-secondary icon-button"
          title={t('replay.jumpShot')}
          aria-label={t('replay.jumpShotLabel')}
          disabled={!canReplay || shotUs === null}
          onClick={props.onJumpShot}
        >
          <Crosshair size={15} />
        </button>
      </span>
      <details className="transport-loop">
        <summary
          className={props.loop ? 'active' : ''}
          title={t('replay.loopReplayAroundShot')}
          aria-label={t('replay.loopWindow')}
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
            {t('replay.loopAroundShot')}
          </label>
          {loopWindowShown && (
            <>
              <label>
                {t('replay.startBeforeShotMs')}
                <input
                  aria-label={t('replay.loopStartBeforeShot')}
                  data-setting-key="live.replay_loop.before_ms"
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
                {t('replay.endAfterShotMs')}
                <input
                  aria-label={t('replay.loopEndAfterShot')}
                  data-setting-key="live.replay_loop.after_ms"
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
            </>
          )}
        </div>
      </details>
      <select
        aria-label={t('replay.replaySpeed')}
        value={props.speed}
        onChange={(event) => props.onSpeed(Number(event.target.value))}
      >
        {REPLAY_SPEEDS.map((speed) => (
          <option key={speed} value={speed}>
            {t('replay.speedValue', { speed })}
          </option>
        ))}
      </select>
      <input
        className="replay-position"
        aria-label={t('replay.replayPosition')}
        type="range"
        min="0"
        max={Math.max(1, last - first)}
        step="1000"
        value={position}
        disabled={!canReplay}
        onChange={(event) => props.onSeek(first + Number(event.target.value))}
      />
      <output aria-label={t('replay.replayTime')}>
        {(Math.max(0, position) / 1_000_000).toFixed(1)} / {((last - first) / 1_000_000).toFixed(1)}{' '}
        {t('unit.s')}
        {shotUs !== null && playhead !== null && (
          <small>
            {' '}
            {t('replay.offsetFromShot', { seconds: ((playhead - shotUs) / 1_000_000).toFixed(2) })}
          </small>
        )}
      </output>
    </div>
  );
}
