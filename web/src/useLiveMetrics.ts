import { useEffect, useState } from 'react';
import type { MetricCollection } from './analysisPreferences';
import type { Shot, Snapshot } from './types';
import { useLoad } from './useLoad';

/** The time from a `shot.metrics_patch` to the read of the stored metrics. */
const METRIC_PATCH_DELAY_MS = 400;

/**
 * The stored metrics of the shots of the live session (FR-MET-002).
 * `patches` is the count of the `shot.metrics_patch` messages: an exclusion,
 * a deletion or a kind change gives other shots new values (FR-SES-005).
 */
export function useLiveMetrics(
  snapshot: Snapshot,
  lastShot: Shot | undefined,
  controlMs: number,
  patches: number,
): { metrics: MetricCollection | null; error: string | null } {
  const [readPatches, setReadPatches] = useState(0);
  // The station stores the change of a patch first. Patches that follow each
  // other give one read.
  useEffect(() => {
    const timer = window.setTimeout(() => setReadPatches(patches), METRIC_PATCH_DELAY_MS);
    return () => window.clearTimeout(timer);
  }, [patches]);
  const shotCount = snapshot.shots.length;
  const metricRevision = lastShot
    ? Math.min(snapshot.now_us ?? snapshot.elapsed_us, lastShot.t_us + 1_500_001)
    : 0;
  const { data, error } = useLoad<MetricCollection>(
    snapshot.session_id && shotCount
      ? `/api/v1/history/sessions/${encodeURIComponent(snapshot.session_id)}/metrics?control_ms=${controlMs}`
      : null,
    {
      subject: snapshot.session_id ?? undefined,
      revision: [
        snapshot.status,
        shotCount,
        metricRevision,
        readPatches,
        snapshot.corrections?.length,
      ].join(),
    },
  );
  return { metrics: error === null ? data : null, error };
}
