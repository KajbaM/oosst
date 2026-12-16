import { useEffect, useState } from 'react';
import { requestJson } from './api';
import type { Readiness } from './readiness';

/** Time between two readiness checks. */
const REFRESH_MS = 5000;

interface Answer {
  targetId: string;
  readiness: Readiness | null;
  error: string;
}

/**
 * Reads `GET /api/v1/readiness` for a target every 5 s (FR-PRO-003,
 * docs/13 §3). A null target stops the checks: a session runs. The result
 * of another target is not shown.
 */
export function useReadiness(targetId: string | null): { readiness: Readiness | null; error: string } {
  const [answer, setAnswer] = useState<Answer | null>(null);

  useEffect(() => {
    if (targetId === null) return;
    let active = true;
    const load = () =>
      requestJson<Readiness>(`/api/v1/readiness?target_id=${encodeURIComponent(targetId)}`)
        .then((readiness) => {
          if (active) setAnswer({ targetId, readiness, error: '' });
        })
        .catch((reason: unknown) => {
          if (active)
            setAnswer({
              targetId,
              readiness: null,
              error: reason instanceof Error ? reason.message : String(reason),
            });
        });
    void load();
    const timer = window.setInterval(() => void load(), REFRESH_MS);
    return () => {
      active = false;
      window.clearInterval(timer);
    };
  }, [targetId]);

  if (targetId === null || answer?.targetId !== targetId) return { readiness: null, error: '' };
  return { readiness: answer.readiness, error: answer.error };
}
