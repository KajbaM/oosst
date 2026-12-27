import { requestJson } from './api';
import type { TraceAnswer } from './traceOverlay';

/** Shots in one traces request. The station takes at most 200 (docs/17). */
const PAGE = 100;

/** The traces of the shots `numbers`, in the same order, for a session of any length (FR-REP-004). */
export async function readTraces(
  sessionPath: string,
  numbers: readonly number[],
  beforeMs: number,
  afterMs: number,
  signal?: AbortSignal,
): Promise<TraceAnswer[]> {
  const traces: TraceAnswer[] = [];
  for (let start = 0; start < numbers.length; start += PAGE) {
    const page = numbers.slice(start, start + PAGE).join(',');
    const answer = await requestJson<{ traces: TraceAnswer[] }>(
      `${sessionPath}/traces?shots=${page}&before_ms=${beforeMs}&after_ms=${afterMs}`,
      { signal },
    );
    if (Array.isArray(answer.traces)) traces.push(...answer.traces);
  }
  return traces;
}
