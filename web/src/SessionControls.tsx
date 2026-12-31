import { Camera, Crosshair, Pause, Play, SkipForward, Square, Undo2 } from 'lucide-react';
import type { Snapshot } from './types';
import { t } from './i18n';

interface Props {
  snapshot: Snapshot;
  /** Whether the role can send the command (FR-NET-003). */
  can: (name: string) => boolean;
  /** Whether the role can capture a camera shot (`session.end` class). */
  cameraShot: boolean;
  onCommand: (name: string, args?: Record<string, unknown>) => void;
  onCameraShot: () => void;
  onSummary: () => void;
}

/**
 * The session controls of the Live view and of the Coach view (docs/13
 * §5.1, §5.2). Each button sends a session command. A button is hidden
 * when the session state or the role does not allow its command. "Undo
 * shot" stays in its place without a shot, so the first shot does not move
 * the other buttons away from the pointer (FR-LIVE-006). The view puts its
 * own controls before these controls. A `secondary-action` is behind "More
 * controls" on a phone (FR-UI-007).
 */
export default function SessionControls({
  snapshot,
  can,
  cameraShot,
  onCommand,
  onCameraShot,
  onSummary,
}: Props) {
  const actions = snapshot.actions;
  const endButton = can('session.end') && (
    <button
      className="button button-danger icon-button"
      aria-label={t('session.endSession')}
      title={t('session.endSession')}
      onClick={() => onCommand('session.end')}
    >
      <Square size={15} />
    </button>
  );
  return (
    <>
      {snapshot.status === 'created' && can('session.start') && (
        <button className="button button-primary" onClick={() => onCommand('session.start')}>
          <Play size={16} /> {t('session.start')}
        </button>
      )}
      {actions?.cancel && can('session.cancel') && (
        <button className="button button-secondary" onClick={() => onCommand('session.cancel')}>
          {t('session.cancelSession')}
        </button>
      )}
      {(snapshot.status === 'running' || snapshot.status === 'paused') && can('shot.undo') && (
        <button
          className="button button-secondary secondary-action"
          disabled={!actions?.undo}
          title={t('session.deleteLastValidShot')}
          onClick={() => onCommand('shot.undo')}
        >
          <Undo2 size={16} /> {t('session.undoShot')}
        </button>
      )}
      {actions?.sighter && can('session.sighter') && (
        <button
          className="button button-secondary"
          aria-pressed={Boolean(snapshot.sighter)}
          onClick={() => onCommand('session.sighter', { on: !snapshot.sighter })}
        >
          {snapshot.sighter ? t('session.sightersOn') : t('session.sightersOff')}
        </button>
      )}
      {actions?.preview && can('session.preview') && (
        <button
          className="button button-secondary secondary-action"
          aria-pressed={Boolean(snapshot.preview)}
          title={t('session.trackShowTraceWithout')}
          onClick={() => onCommand('session.preview', { on: !snapshot.preview })}
        >
          {snapshot.preview ? t('session.previewOn') : t('session.previewOff')}
        </button>
      )}
      {actions?.next_phase && can('session.phase.next') && (
        <button className="button button-secondary" onClick={() => onCommand('session.phase.next')}>
          <SkipForward size={16} /> {t('session.nextPhase')}
        </button>
      )}
      {(snapshot.status === 'ended' || snapshot.status === 'recovered') && (
        <button className="button button-secondary" onClick={onSummary}>
          {t('session.summary')}
        </button>
      )}
      {snapshot.status === 'running' && (
        <>
          {snapshot.input_mode === 'simulator'
            ? can('sim.shot') && (
                <button
                  className="button button-secondary secondary-action"
                  onClick={() => onCommand('sim.shot')}
                >
                  <Crosshair size={16} /> {t('session.simulateShot')}
                </button>
              )
            : cameraShot && (
                <button className="button button-secondary secondary-action" onClick={onCameraShot}>
                  <Camera size={16} /> {t('session.captureCameraShot')}
                </button>
              )}
          {can('session.pause') && (
            <button
              className="button button-secondary icon-button"
              aria-label={t('session.pauseSession')}
              title={t('session.pauseSession')}
              onClick={() => onCommand('session.pause')}
            >
              <Pause size={17} />
            </button>
          )}
          {endButton}
        </>
      )}
      {snapshot.status === 'paused' && (
        <>
          {can('session.resume') && (
            <button className="button button-primary" onClick={() => onCommand('session.resume')}>
              <Play size={16} /> {t('session.resume')}
            </button>
          )}
          {endButton}
        </>
      )}
    </>
  );
}
