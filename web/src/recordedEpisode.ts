import { useEffect, useRef, useState } from 'react';
import { LiveTrace } from '../pkg/oosst_wasm';
import { errorMessage, requestJson } from './api';
import type { EpisodeRow } from './episodeRows';
import { t } from './i18n';
import { shotFace } from './sessionFace';
import { unpackTrace } from './traceSegments';
import type { Snapshot, Target, TracePoint, TraceRender } from './types';

/** `GET /api/v1/history/sessions/{id}/episodes/{number}` (FR-REP-005). */
export interface EpisodeDetail {
  episode: Omit<EpisodeRow, 'metrics'>;
  points: TracePoint[];
  metrics: NonNullable<EpisodeRow['metrics']>;
}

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
}: {
  sessionId: string | null;
  number: number | null;
  /** The session target. */
  target: Target | null;
  /** The faces of a session with a target swap. */
  faces: Snapshot['faces'];
}) {
  const [episode, setEpisode] = useState<EpisodeDetail | null>(null);
  const [face, setFace] = useState<Target | null>(null);
  const [trace, setTrace] = useState<TraceRender | null>(null);
  const [error, setError] = useState<string | null>(null);
  const model = useRef<LiveTrace | null>(null);
  const facesJson = target ? JSON.stringify([target, faces ?? null]) : null;
  useEffect(() => {
    setEpisode(null);
    setFace(null);
    setTrace(null);
    setError(null);
    if (!sessionId || number === null || !facesJson) return;
    const [first, later] = JSON.parse(facesJson) as [Target, Snapshot['faces'] | null];
    let active = true;
    let loaded: LiveTrace | null = null;
    void requestJson<EpisodeDetail>(
      `/api/v1/history/sessions/${encodeURIComponent(sessionId)}/episodes/${number}`,
    )
      .then((detail) => {
        if (!active) return;
        if (!Array.isArray(detail.points)) throw new Error(t('episodes.noSamples'));
        const shown = shotFace(first, later ?? undefined, detail.episode);
        loaded = new LiveTrace();
        loaded.configure_target_json(JSON.stringify(shown));
        loaded.load_episode_json(JSON.stringify(detail.points));
        model.current = loaded;
        setTrace(unpackTrace(loaded.render_packed()));
        setFace(shown);
        setEpisode(detail);
      })
      .catch((reason: unknown) => {
        if (active) setError(errorMessage(reason));
      });
    return () => {
      active = false;
      if (model.current === loaded) model.current = null;
      loaded?.free();
    };
  }, [sessionId, number, facesJson]);
  return { episode, face, trace, model, error };
}
