import { useState } from 'react';
import { requestJson } from './api';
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

/** A performance document and the rates since the document before it. */
export interface PerformanceRead {
  last: CameraPerformance;
  shown: CameraPerformance;
}

export async function readPerformance(
  path: string,
  signal: AbortSignal,
  before: PerformanceRead | null,
): Promise<PerformanceRead | null> {
  const last = await requestJson<CameraPerformance | null>(path, { signal });
  if (!last?.running) return null;
  const interval = before ? last.elapsed_s - before.last.elapsed_s : 0;
  if (!before || interval <= 0) return { last, shown: last };
  const rate = (key: 'captured' | 'processed' | 'preview_sent') => (last[key] - before.last[key]) / interval;
  return {
    last,
    shown: {
      ...last,
      capture_fps: rate('captured'),
      processing_fps: rate('processed'),
      preview_fps: rate('preview_sent'),
    },
  };
}
