import { pct_of_width } from '../pkg/oosst_wasm';
import { useAppSetting } from './appSettings';
import { t } from './i18n';
import type { CameraCalibration } from './types';

/** The radius limits of the user in px of one camera mode (FR-DET-017). */
export interface RadiusLimits {
  min: number;
  max: number;
}

/** The limits of the user at an image width, or `null` while the station selects them. */
export function useRadiusLimits(width: number | null): RadiusLimits | null {
  const mode = useAppSetting<string>('d1.radius_limits');
  const min = useAppSetting<number>('d1.r_min_pct');
  const max = useAppSetting<number>('d1.r_max_pct');
  if (mode !== 'manual' || width === null) return null;
  return { min: pct_of_width(min, width), max: pct_of_width(max, width) };
}

/**
 * The smallest and the largest disc that the search accepts, as two circles
 * in the centre of the preview. The user compares them with the target.
 */
export function RadiusLimitsOverlay({
  limits,
  frameSize,
}: {
  limits: RadiusLimits;
  frameSize: { width: number; height: number };
}) {
  const centre = { cx: frameSize.width / 2, cy: frameSize.height / 2 };
  return (
    <svg
      className="preview-debug-overlay"
      viewBox={`0 0 ${frameSize.width} ${frameSize.height}`}
      role="img"
      aria-label={t('preview.radiusLimits')}
    >
      <circle className="radius-limit" {...centre} r={limits.min} />
      <circle className="radius-limit" {...centre} r={limits.max} />
    </svg>
  );
}

/** Tells that the search does not use the calibrated radius, because it is outside the limits (A10). */
export function RadiusLimitsNote({
  calibration,
  width,
}: {
  calibration: CameraCalibration | null | undefined;
  width: number | null;
}) {
  const limits = useRadiusLimits(width);
  const radius = calibration?.image_width === width ? calibration?.radius_px : null;
  if (!limits || !radius || width === null || (radius >= limits.min && radius <= limits.max)) return null;
  return (
    <div className="settings-warning" role="status">
      {t('camera.calibrationOutsideLimits', {
        radius: radius.toFixed(1),
        min: limits.min.toFixed(1),
        max: limits.max.toFixed(1),
      })}
    </div>
  );
}
