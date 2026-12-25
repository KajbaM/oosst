import { useState } from 'react';
import type { CameraPerformance } from './types';
import { useLoad } from './useLoad';

/** The route of the performance document of a camera. */
export const performancePath = (deviceId: string) =>
  `/api/v1/devices/cameras/${encodeURIComponent(deviceId)}/performance`;

/**
 * The performance document of the camera `deviceId`, read each `periodMs`.
 * `null` without a camera, before the first answer and after a failed read.
 * The next read starts after the answer, so a slow station gets one request
 * at a time.
 */
export function useCameraPerformance(deviceId: string | null, periodMs: number): CameraPerformance | null {
  const { data, error } = useLoad<CameraPerformance | null>(deviceId ? performancePath(deviceId) : null, {
    pollMs: periodMs,
  });
  return error ? null : data;
}

/** The number of the newest capture. A failed read does not change it. */
export function useCaptureRun(performance: CameraPerformance | null): number | undefined {
  const [run, setRun] = useState<number>();
  if (performance && performance.run !== run) setRun(performance.run);
  return run;
}
