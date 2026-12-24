import { useEffect, useState } from 'react';
import { requestJson } from './api';
import type { CameraPerformance } from './types';

/**
 * The performance document of the camera `deviceId`, read each `periodMs`.
 * `null` without a camera, before the first answer and after a failed read.
 * The next read starts after the answer, so a slow station gets one request
 * at a time.
 */
export function useCameraPerformance(deviceId: string | null, periodMs: number): CameraPerformance | null {
  const [performance, setPerformance] = useState<CameraPerformance | null>(null);
  useEffect(() => {
    if (!deviceId) return;
    let active = true;
    let timer: number | undefined;
    const load = () =>
      requestJson<CameraPerformance | null>(
        `/api/v1/devices/cameras/${encodeURIComponent(deviceId)}/performance`,
      )
        .then((answer) => active && setPerformance(answer))
        .catch(() => active && setPerformance(null))
        .finally(() => {
          if (active) timer = window.setTimeout(() => void load(), periodMs);
        });
    void load();
    return () => {
      active = false;
      window.clearTimeout(timer);
      setPerformance(null);
    };
  }, [deviceId, periodMs]);
  return performance;
}

/** The number of the newest capture. A failed read does not change it. */
export function useCaptureRun(performance: CameraPerformance | null): number | undefined {
  const [run, setRun] = useState<number>();
  if (performance && performance.run !== run) setRun(performance.run);
  return run;
}
