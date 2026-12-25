import type { Readiness } from './readiness';
import { useLoad } from './useLoad';

/** Time between two readiness checks. */
const REFRESH_MS = 5000;

/**
 * Reads `GET /api/v1/readiness` for a target every 5 s (FR-PRO-003,
 * docs/13 §3). A null target stops the checks: a session runs. The result
 * of another target is not shown.
 */
export function useReadiness(targetId: string | null): { readiness: Readiness | null; error: string } {
  const { data, error } = useLoad<Readiness>(
    targetId === null ? null : `/api/v1/readiness?target_id=${encodeURIComponent(targetId)}`,
    { pollMs: REFRESH_MS },
  );
  return { readiness: error === null ? data : null, error: error ?? '' };
}
