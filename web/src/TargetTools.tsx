import { useState, type KeyboardEvent } from 'react';
import { AlertTriangle, Crosshair } from 'lucide-react';
import { requestJson } from './api';
import { t } from './i18n';
import ThresholdEditor from './ThresholdEditor';
import type { CameraCalibration, CameraDetection, CameraDevice } from './types';
import { showsSetting, useUiMode } from './uiMode';
import type { D1Threshold, ThresholdMode } from './useD1Threshold';
import { useStateOf } from './useStateOf';

/** Enter applies a zero field, as the loss of the focus does. */
function blurOnEnter(event: KeyboardEvent<HTMLInputElement>) {
  if (event.key === 'Enter') event.currentTarget.blur();
}

interface Props {
  /** The selected camera, `null` while it is not connected. */
  device: CameraDevice | null;
  /** The id of the selected camera, also while it is not connected. */
  deviceId: string;
  targetId: string;
  targets: { id: string; name: string }[];
  onTarget: (targetId: string) => void;
  calibration: CameraCalibration | null;
  /** A new value removes the result of the target check. */
  revision: string;
  threshold: D1Threshold | null;
  onThreshold: (patch: Partial<D1Threshold>, delayMs?: number) => void;
  /** The station stored a calibration for a camera and a target. */
  onCalibration: (key: string, value: CameraCalibration) => void;
  onPreview: () => void;
  onError: (text: string) => void;
}

/**
 * The manual tools of the Detection page and the Calibration page: the
 * threshold, the target check, the scale lock and the zero.
 */
export default function TargetTools({
  device,
  deviceId,
  targetId,
  targets,
  onTarget,
  calibration,
  revision,
  threshold,
  onThreshold,
  onCalibration,
  onPreview,
  onError,
}: Props) {
  const [uiMode] = useUiMode();
  const thresholdShown = showsSetting(uiMode, 'd1.threshold_mode');
  const [detection, setDetection] = useStateOf<CameraDetection | null>(`${revision}:${deviceId}`, null);
  const [detecting, setDetecting] = useState(false);
  const zeros = [calibration?.zero_x_mm ?? 0, calibration?.zero_y_mm ?? 0].map(String);
  // Each field follows its own stored value: the answer for one field comes
  // while the user types in the other one.
  const zeroKey = `${deviceId}|${targetId}`;
  const [zeroX, setZeroX] = useStateOf(`${zeroKey}|${zeros[0]}`, zeros[0]);
  const [zeroY, setZeroY] = useStateOf(`${zeroKey}|${zeros[1]}`, zeros[1]);

  async function checkTarget() {
    if (!device) return;
    setDetecting(true);
    onError('');
    try {
      const result = await requestJson<CameraDetection>(
        `/api/v1/devices/cameras/${encodeURIComponent(device.id)}/detection`,
      );
      setDetection(result);
      onPreview();
    } catch (reason) {
      onError(reason instanceof Error ? reason.message : t('camera.cameraTargetDetectionFailed'));
    } finally {
      setDetecting(false);
    }
  }

  async function lockScale() {
    if (!device) return;
    setDetecting(true);
    onError('');
    try {
      const result = await requestJson<CameraCalibration>(
        `/api/v1/devices/cameras/${encodeURIComponent(device.id)}/calibration/scale`,
        { method: 'POST', body: JSON.stringify({ target_id: targetId }) },
      );
      // The page shows the calibration of its camera and target from here.
      onCalibration(`${device.id}|${targetId}`, result);
      onPreview();
    } catch (reason) {
      onError(reason instanceof Error ? reason.message : t('camera.scaleLockFailed'));
    } finally {
      setDetecting(false);
    }
  }

  /** Applies the zero when a zero field loses the focus; an unchanged zero is not sent. */
  async function saveZero() {
    if (!device || !calibration) return;
    const zeroXmm = Number(zeroX);
    const zeroYmm = Number(zeroY);
    if (
      zeroX.trim() === '' ||
      zeroY.trim() === '' ||
      !Number.isFinite(zeroXmm) ||
      !Number.isFinite(zeroYmm)
    ) {
      onError(t('camera.zeroOffsetsMustValid'));
      return;
    }
    if (zeroXmm === (calibration.zero_x_mm ?? 0) && zeroYmm === (calibration.zero_y_mm ?? 0)) return;
    try {
      const updated = await requestJson<CameraCalibration>(
        `/api/v1/devices/cameras/${encodeURIComponent(device.id)}/calibration/zero`,
        {
          method: 'PUT',
          body: JSON.stringify({ target_id: targetId, zero_x_mm: zeroXmm, zero_y_mm: zeroYmm }),
        },
      );
      onCalibration(`${device.id}|${targetId}`, updated);
      onError('');
    } catch (reason) {
      onError(reason instanceof Error ? reason.message : t('camera.couldNotSaveZero'));
    }
  }

  return (
    <>
      <div className="preview-tools-row">
        <label className="detection-threshold" hidden={!thresholdShown}>
          {t('camera.threshold')}
          <select
            className="settings-control"
            data-setting-key="d1.threshold_mode"
            aria-label={t('camera.thresholdMode')}
            value={threshold?.threshold_mode ?? ''}
            disabled={!threshold}
            onChange={(event) => {
              onThreshold({ threshold_mode: event.target.value as ThresholdMode });
            }}
          >
            <option value="otsu">{t('camera.automatic')}</option>
            <option value="adaptive">{t('camera.adaptiveUnevenLight')}</option>
            <option value="fixed">{t('camera.fixed')}</option>
          </select>
          {threshold?.threshold_mode === 'fixed' && (
            <ThresholdEditor
              value={threshold.threshold}
              onChange={(value) => {
                onThreshold({ threshold: value }, 250);
              }}
            />
          )}
        </label>
        <button
          className="button button-secondary"
          onClick={() => void checkTarget()}
          disabled={!device?.available || detecting}
        >
          <Crosshair size={15} /> {detecting ? t('camera.checking') : t('camera.findTarget')}
        </button>
      </div>
      <div className={`detection-result ${detection?.found ? 'detection-found' : ''}`} role="status">
        {!detection
          ? t('camera.targetDetectionHasNot')
          : detection.found
            ? t('camera.darkCircleCenterPx', {
                center_x_px: detection.center_x_px.toFixed(1),
                center_y_px: detection.center_y_px.toFixed(1),
                diameter: (detection.radius_px * 2).toFixed(0),
                confidence: (detection.confidence * 100).toFixed(0),
                warning:
                  detection.quality === 'low_confidence'
                    ? t('camera.belowTrackingGate')
                    : detection.quality === 'too_small'
                      ? t('camera.belowRecommendedSize')
                      : '',
              })
            : t('camera.noRoundDarkTarget')}
      </div>
      <div className="scale-lock-row">
        <label htmlFor="scale-target">{t('camera.issfTarget')}</label>
        <select
          id="scale-target"
          className="settings-control"
          value={targetId}
          onChange={(event) => onTarget(event.target.value)}
        >
          {targets.map((targetOption) => (
            <option key={targetOption.id} value={targetOption.id}>
              {targetOption.name}
            </option>
          ))}
        </select>
        <button
          className="button button-secondary"
          onClick={() => void lockScale()}
          disabled={!device?.available || detecting}
        >
          <Crosshair size={15} /> {t('camera.lockScale')}
        </button>
        <span className="scale-lock-value">
          {calibration
            ? t('camera.pxMm', {
                px_per_nominal_mm: calibration.px_per_nominal_mm.toFixed(3),
                image_width: calibration.image_width,
                image_height: calibration.image_height,
              })
            : deviceId && t('camera.scaleNotLocked')}
        </span>
      </div>
      {device && calibration && (
        <div className="zero-offset-row">
          <label>
            {t('camera.zeroXMm')}
            <input
              className="settings-control"
              type="number"
              min="-500"
              max="500"
              step="0.1"
              value={zeroX}
              onChange={(event) => setZeroX(event.target.value)}
              onBlur={() => void saveZero()}
              onKeyDown={blurOnEnter}
            />
          </label>
          <label>
            {t('camera.zeroYMm')}
            <input
              className="settings-control"
              type="number"
              min="-500"
              max="500"
              step="0.1"
              value={zeroY}
              onChange={(event) => setZeroY(event.target.value)}
              onBlur={() => void saveZero()}
              onKeyDown={blurOnEnter}
            />
          </label>
        </div>
      )}
      {calibration?.quality_warning && (
        <div className="calibration-warning">
          <AlertTriangle size={14} /> {calibration.quality_warning}
        </div>
      )}
    </>
  );
}
