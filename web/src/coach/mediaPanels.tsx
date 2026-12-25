import { useMemo, useRef, useState } from 'react';
import CameraPreview from '../CameraPreview';
import { t } from '../i18n';
import LiveGraphs from '../LiveGraphs';
import { DEBUG_VIEWS, type DebugView } from '../PreviewDebugOverlay';
import type { CoachPanelContext } from './panels';
import { useStateOf } from '../useStateOf';
import { ringReferenceDistances } from './ringReference';
import { useOnScreen } from './visibility';

/**
 * The camera preview panel (FR-COACH-002, docs/13 §5.2). It shows the
 * preview of the session camera with the debug overlay, the camera fps and
 * the detection confidence. The preview turns with the calibration
 * orientation and roll, as in Camera settings. It streams only while the panel is
 * on the screen: else the panel has no image element and no debug socket.
 */
export function CameraPanel({ context }: { context: CoachPanelContext }) {
  const host = useRef<HTMLDivElement>(null);
  const onScreen = useOnScreen(host);
  // `roi` shows the detected circle and the calibrated centre crosshair.
  const [view, setView] = useState<DebugView>('roi');
  const [confidence, setConfidence] = useState<number | null>(null);
  const { snapshot, camera } = context;
  // Another session or camera starts the preview again.
  const [error, setError] = useStateOf(`${snapshot.session_id} ${camera.deviceId}`, '');
  const cameraSession =
    snapshot.input_mode === 'camera' && (snapshot.status === 'running' || snapshot.status === 'paused');
  let body;
  if (!cameraSession) body = <p className="coach-empty">{t('coach.camera.needsSession')}</p>;
  else if (!camera.deviceId) body = <p className="coach-empty">{t('coach.camera.noCamera')}</p>;
  else if (error !== '')
    body = (
      <div className="coach-empty" role="alert">
        <p>{error}</p>
        <button type="button" className="button button-secondary" onClick={() => setError('')}>
          {t('preview.tryAgain')}
        </button>
      </div>
    );
  else if (!onScreen) body = <p className="coach-empty">{t('coach.camera.offScreen')}</p>;
  else
    body = (
      <CameraPreview
        deviceId={camera.deviceId}
        debugView={view}
        targetId={snapshot.target_id}
        alt={t('coach.camera.alt')}
        frameSize={camera.frameSize}
        onError={(reason) =>
          setError(reason ? t('readiness.camera.error', { error: reason }) : t('preview.failed'))
        }
        onConfidence={(value) => setConfidence(value === null ? null : Math.round(value * 100))}
      />
    );
  return (
    <div ref={host} className="coach-camera">
      <div className="coach-camera-bar">
        <label>
          {t('coach.camera.debugView')}
          <select
            aria-label={t('coach.camera.debugView')}
            value={view}
            onChange={(event) => setView(event.target.value as DebugView)}
          >
            {DEBUG_VIEWS.map((option) => (
              <option key={option.value} value={option.value}>
                {option.label}
              </option>
            ))}
          </select>
        </label>
        <p className="coach-camera-status" role="status" aria-label={t('coach.camera.status')}>
          <span>
            {camera.fps === null
              ? t('coach.camera.fpsUnknown')
              : t('coach.camera.fps', { fps: camera.fps.toFixed(1) })}
          </span>
          <span>
            {confidence === null || view === 'raw'
              ? t('coach.camera.confidenceUnknown')
              : t('coach.camera.confidence', { value: confidence })}
          </span>
        </p>
      </div>
      {body}
    </div>
  );
}

/**
 * The live graphs panel (FR-COACH-004, docs/13 §5.2): the distance from
 * the centre and the speed of the current episode, with the shot marker,
 * the control window and the 10-ring and 9-ring reference lines. The
 * graphs draw only while the panel is on the screen.
 */
export function GraphsPanel({ context }: { context: CoachPanelContext }) {
  const host = useRef<HTMLDivElement>(null);
  const onScreen = useOnScreen(host);
  const { target, snapshot } = context;
  // The station scores the shots with the session projectile (FR-SCO-006).
  const projectile = snapshot.projectile_mm ?? target?.default_projectile_diameter_mm ?? Number.NaN;
  const references = useMemo(() => ringReferenceDistances(target, projectile), [target, projectile]);
  return (
    <div ref={host} className="coach-graphs">
      {onScreen ? (
        <LiveGraphs {...context.liveGraphs} references={references} />
      ) : (
        <p className="coach-empty">{t('coach.graphs.offScreen')}</p>
      )}
    </div>
  );
}
