import { RequestError, stationFetch } from './api';
import { defaultAt } from './settingsSchema';
import type { CameraSettingsSnapshot } from './types';

/** Mounting orientation and roll of a calibration version (docs/10 §3, §4.5). */
export interface PreviewOrientation {
  rotate: number;
  mirror_h: boolean;
  mirror_v: boolean;
  roll_deg: number;
}

/**
 * The CSS transform that shows a raw W×H preview in the oriented,
 * roll-corrected frame (docs/10 §3: the client transforms the preview
 * image with the same setting). CSS applies the functions from right to
 * left: mirror first, then the clockwise rotation and the roll. The roll
 * φ turns the image clockwise on the screen, because the aim is
 * R(−φ)·a_cam and the image y axis points down. A quarter turn shrinks
 * the image so that it fits the W×H frame.
 */
export function previewTransform(orientation: PreviewOrientation, width: number, height: number): string {
  const quarter = orientation.rotate === 90 || orientation.rotate === 270;
  const fit = quarter && width > 0 && height > 0 ? Math.min(width / height, height / width) : 1;
  const sx = (orientation.mirror_h ? -1 : 1) * fit;
  const sy = (orientation.mirror_v ? -1 : 1) * fit;
  return `rotate(${orientation.rotate + orientation.roll_deg}deg) scale(${sx}, ${sy})`;
}

export interface CalibrationVersion {
  id: string;
  created_utc: string;
  reason: string;
  params: { orientation: Omit<PreviewOrientation, 'roll_deg'>; roll_deg: number; zero_mm: [number, number] };
}

export interface CurrentCalibration {
  profile: { id: string };
  version: CalibrationVersion | null;
}

/** The camera path without a version uses the default orientation and roll (docs/10 §8). */
export const DEFAULT_ORIENTATION: PreviewOrientation = {
  rotate: defaultAt<number>('orientation.rotate'),
  mirror_h: defaultAt<boolean>('orientation.mirror_h'),
  mirror_v: defaultAt<boolean>('orientation.mirror_v'),
  roll_deg: defaultAt<number>('calibration.roll_deg'),
};

export function orientationOf(version: CalibrationVersion | null): PreviewOrientation {
  return version ? { ...version.params.orientation, roll_deg: version.params.roll_deg } : DEFAULT_ORIENTATION;
}

/** The route of the current calibration of `targetId`. */
export const currentCalibrationPath = (targetId: string) =>
  `/api/v1/calibration-profiles/current?target_id=${encodeURIComponent(targetId)}`;

/**
 * The current calibration profile and version of the current equipment
 * profile and `targetId`. `null` when the station has no profile (404).
 */
export async function fetchCurrentCalibration(
  targetId: string,
  signal?: AbortSignal,
): Promise<CurrentCalibration | null> {
  const response = await stationFetch(currentCalibrationPath(targetId), { signal });
  if (response.status === 404) return null;
  if (!response.ok) throw new RequestError(await response.text());
  return (await response.json()) as CurrentCalibration;
}

/**
 * The raw frame size of the camera: the selected mode, else the size of
 * the camera calibration of the target. `null` when the settings have none.
 */
export function frameSizeOf(
  settings: CameraSettingsSnapshot | null,
  deviceId: string,
  targetId: string,
): { width: number; height: number } | null {
  const mode = settings?.modes[deviceId];
  if (mode) return { width: mode.width, height: mode.height };
  const calibration = settings?.calibrations[`${deviceId}|${targetId}`];
  return calibration ? { width: calibration.image_width, height: calibration.image_height } : null;
}
