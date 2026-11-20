import { useEffect, useRef, useState } from 'react';
import { LiveTrace } from '../pkg/oosst_wasm';
import { errorMessage, requestJson } from './api';
import type { EpisodeRow } from './episodeRows';
import { t } from './i18n';
import type { TracePoint, TraceRender } from './types';

/** `GET /api/v1/history/sessions/{id}/episodes/{number}` (FR-REP-005). */
export interface EpisodeDetail {
  episode: Omit<EpisodeRow, 'metrics'>;
  points: TracePoint[];
  metrics: NonNullable<EpisodeRow['metrics']>;
}

/**
 * Reads one stored non-shot episode and loads it into a core trace model
 * without a shot, for the History replay (FR-REP-005).
 */
export function useRecordedEpisode({
  sessionId,
  number,
  target,
  classic,
}: {
  sessionId: string | null;
  number: number | null;
  target: object | null;
  classic: boolean;
}) {
  const [episode, setEpisode] = useState<EpisodeDetail | null>(null);
  const [trace, setTrace] = useState<TraceRender | null>(null);
  const [error, setError] = useState<string | null>(null);
  const model = useRef<LiveTrace | null>(null);
  const targetJson = target ? JSON.stringify(target) : null;
  useEffect(() => {
    setEpisode(null);
    setTrace(null);
    setError(null);
    if (!sessionId || number === null || !targetJson) return;
    let active = true;
    let loaded: LiveTrace | null = null;
    void requestJson<EpisodeDetail>(
      `/api/v1/history/sessions/${encodeURIComponent(sessionId)}/episodes/${number}`,
    )
      .then((detail) => {
        if (!active) return;
        if (!Array.isArray(detail.points)) throw new Error(t('episodes.noSamples'));
        loaded = new LiveTrace();
        loaded.configure_target_json(targetJson);
        loaded.load_episode_json(JSON.stringify(detail.points));
        model.current = loaded;
        setTrace(JSON.parse(loaded.render_json(classic)) as TraceRender);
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
  }, [sessionId, number, targetJson, classic]);
  return { episode, trace, model, error };
}
