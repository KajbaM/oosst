import { useEffect, useState, type RefObject } from 'react';
import type { LiveStation } from './liveStation';

/** Tracking quality of the live trace in percent (FR-TRK-005), for simulator sessions. */
export function useTraceTracking(station: RefObject<LiveStation | null>): number | null {
  const [pct, setPct] = useState<number | null>(null);
  useEffect(() => {
    const timer = window.setInterval(() => {
      const trace = station.current?.trace;
      const quality = trace
        ? (JSON.parse(trace.tracking_quality_json(10_000)) as { pct: number } | null)
        : null;
      setPct(quality?.pct ?? null);
    }, 1000);
    return () => window.clearInterval(timer);
  }, [station]);
  return pct;
}
