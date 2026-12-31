import { t } from './i18n';
import { overloadText } from './overload';
import type { CameraPerformance } from './types';

/** The rates, the vision time and the loss counters of a running camera (docs/13 §7.1, A10). */
export default function CameraPerformanceRow({ performance }: { performance: CameraPerformance }) {
  return (
    <div
      className="device-detail-row camera-performance"
      role="status"
      aria-label={t('camera.cameraPipelinePerformance')}
    >
      <span>{t('camera.captureFps', { capture_fps: performance.capture_fps.toFixed(1) })}</span>
      {performance.rate?.delivered_fps != null && (
        <span className={performance.rate.low || performance.rate.high ? 'rate-low' : ''}>
          {t('camera.delivered')} {performance.rate.delivered_fps.toFixed(1)} {t('camera.of')}{' '}
          {performance.rate.requested_fps?.toFixed(0)} {t('unit.fps')}
          {performance.rate.low ? t('camera.belowRequestedRate') : ''}
          {performance.rate.high ? t('camera.aboveRequestedRate') : ''}
        </span>
      )}
      <span>{t('camera.visionFps', { processing_fps: performance.processing_fps.toFixed(1) })}</span>
      <span>{t('camera.previewFps', { preview_fps: performance.preview_fps.toFixed(1) })}</span>
      <span>
        {t('camera.visionMsFrame', {
          value: (performance.processing_mean_us / 1000).toFixed(2),
        })}
      </span>
      <span>{t('camera.driverGaps', { driver_gaps: performance.driver_gaps })}</span>
      <span>{t('camera.pipelineDrops', { pipeline_drops: performance.pipeline_drops })}</span>
      <span>{t('camera.decodeErrors', { decode_errors: performance.decode_errors })}</span>
      {performance.damage?.warn && (
        <span className="rate-low" data-damage-warning="">
          {t('banners.cameraFramesDamaged', { pct: performance.damage.pct.toFixed(0) })}
        </span>
      )}
      {performance.overload?.warn && (
        <span className="rate-low" data-overload-warning="">
          {overloadText(performance.overload)}
        </span>
      )}
      {performance.flicker?.warn && (
        <span className="rate-low" data-flicker-warning="">
          {t('readiness.camera.flicker', {
            hz: performance.flicker.light_hz,
            pct: performance.flicker.amplitude_pct.toFixed(1),
          })}
        </span>
      )}
    </div>
  );
}
