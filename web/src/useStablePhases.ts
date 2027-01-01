import { useMemo } from 'react';
import type { Phases } from './shotNumbers';

/**
 * The phases of the session summary for the props of memo components. Each
 * shot and each tick gives a new summary. The result is a new object only
 * when a phase starts, so the views do not render again for each summary.
 */
export function useStablePhases(phases: Phases = []): Phases {
  const key = JSON.stringify(phases.map(({ run, label }) => ({ run, label })));
  return useMemo(() => JSON.parse(key) as Phases, [key]);
}
