import { useEffect, useRef, useState } from 'react';
import { LiveTrace } from '../pkg/oosst_wasm';
import { errorMessage, requestJson } from './api';
import type { EpisodeRow } from './episodeRows';
import { t } from './i18n';
import { shotFace } from './sessionFace';
import { unpackTrace } from './traceSegments';
import type { Snapshot, Target, TracePoint, TraceRender } from './types';
import { RETRY_MS } from './useLoad';

/** `GET /api/v1/history/sessions/{id}/episodes/{number}` (FR-REP-005). */
export interface EpisodeDetail {
  episode: Omit<EpisodeRow, 'metrics'>;
  points: TracePoint[];
  metrics: NonNullable<EpisodeRow['metrics']>;
}

interface EpisodeAnswer {
  request: string;
  episode: EpisodeDetail | null;
  face: Target | null;
  trace: TraceRender | null;
  error: string | null;
}
const EMPTY: EpisodeAnswer = { request: '', episode: null, face: null, trace: null, error: null };

/**
 * Reads one stored non-shot episode and loads it into a core trace model
 * without a shot, for the History replay (FR-REP-005). `face` is the target
 * of the episode: after a target swap it is not always the session target.
 */
export function useRecordedEpisode({
  sessionId,
  number,
  target,
  faces,
  revision,
}: {
  sessionId: string | null;
  number: number | null;
  /** The session target. */
  target: Target | null;
  /** The faces of a session with a target swap. */
  faces: Snapshot['faces'];
  /** A new value reads the episode again. */
  revision: number;
}) {
  const [answer, setAnswer] = useState<EpisodeAnswer | null>(null);
  const model = useRef<LiveTrace | null>(null);
  // A failed read starts again after `RETRY_MS` (NFR-USA-010).
  const [attempt, setAttempt] = useState(0);
  const facesJson = target ? JSON.stringify([target, faces ?? null]) : null;
  // The answer of another request never shows (NFR-USA-009).
  const request = JSON.stringify([sessionId, number, facesJson, revision]);
  useEffect(() => {
    if (!sessionId || number === null || !facesJson) return;
    const [first, later] = JSON.parse(facesJson) as [Target, Snapshot['faces'] | null];
    const reading = new AbortController();
    let retry: number | undefined;
    let loaded: LiveTrace | null = null;
    void requestJson<EpisodeDetail>(
      `/api/v1/history/sessions/${encodeURIComponent(sessionId)}/episodes/${number}`,
      { signal: reading.signal },
    )
      .then((detail) => {
        if (reading.signal.aborted) return;
        if (!Array.isArray(detail.points)) throw new Error(t('episodes.noSamples'));
        const shown = shotFace(first, later ?? undefined, detail.episode);
        loaded = new LiveTrace();
        loaded.configure_target_json(JSON.stringify(shown));
        loaded.load_episode_json(JSON.stringify(detail.points));
        model.current = loaded;
        const trace = unpackTrace(loaded.render_packed());
        setAnswer({ request, episode: detail, face: shown, trace, error: null });
      })
      .catch((reason: unknown) => {
        if (reading.signal.aborted) return;
        setAnswer({ ...EMPTY, request, error: errorMessage(reason) });
        retry = window.setTimeout(() => setAttempt((count) => count + 1), RETRY_MS);
      });
    return () => {
      window.clearTimeout(retry);
      reading.abort();
      if (model.current === loaded) model.current = null;
      loaded?.free();
    };
  }, [request, sessionId, number, facesJson, attempt]);
  const { episode, face, trace, error } = answer?.request === request ? answer : EMPTY;
  return { episode, face, trace, model, error };
}
