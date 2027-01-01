import { useEffect, useMemo, useRef, useState, type ComponentProps } from 'react';
import { LiveTrace } from '../pkg/oosst_wasm';
import { errorMessage, requestJson } from './api';
import type { MetricValues, ShiftPoint, TimelinePoint } from './analysisPreferences';
import type { ShotAudio } from './laneData';
import type TargetView from './TargetView';
import { styledTrace, unpackTrace } from './traceSegments';
import type { LiveMetrics, Shot, Target, TracePoint, TraceRender } from './types';
import { t } from './i18n';
import { RETRY_MS } from './useLoad';

/**
 * The recorded trace, lanes and metrics of one stored shot (FR-REP-001,
 * FR-COACH-007): `GET /api/v1/history/sessions/{id}/shots/{number}`. The
 * station stores a live session continuously, so History and the Coach
 * shot drawer read the same route.
 */
export interface ShotDetail {
  shot: Shot;
  points: TracePoint[];
  complete: boolean;
  metrics: MetricValues;
  timeline: TimelinePoint[];
  shift: ShiftPoint[];
  /** The audio of the shot window (FR-REP-003); `null` without audio. */
  audio?: ShotAudio | null;
  analysis: {
    samples: number;
    distance_mm: number;
    pre_shot_coverage_pct: number;
    raw_path_1s_mm: number;
    raw_speed_1s_mm_s: number | null;
    average_aim_x_mm: number | null;
    average_aim_y_mm: number | null;
    release_deviation_mm: number | null;
  };
}

interface Request {
  sessionId: string | null;
  shotNumber: number | null;
  target: Target | null;
  controlMs: number;
  /** A new value reads the shot again (a changed shot or a new recording). */
  revision: string | number;
}

interface ShotAnswer {
  request: string;
  shot: ShotDetail | null;
  trace: TraceRender | null;
  live: LiveMetrics | null;
  error: string | null;
}

/** A number of the metrics that the station gives for the shot, else null. */
function stored({ metrics }: ShotDetail, key: string): number | null {
  const value = metrics[key];
  return typeof value === 'number' ? value : null;
}

const EMPTY: ShotAnswer = { request: '', shot: null, trace: null, live: null, error: null };

/**
 * Reads one stored shot and loads its samples into a core trace model.
 * Gives the shot detail, the rendered trace, the AAP of the control window,
 * the model and the error of the last read.
 */
export function useRecordedShot({ sessionId, shotNumber, target, controlMs, revision }: Request) {
  const [answer, setAnswer] = useState<ShotAnswer | null>(null);
  const model = useRef<LiveTrace | null>(null);
  // A failed read starts again after `RETRY_MS` (NFR-USA-010).
  const [attempt, setAttempt] = useState(0);
  const targetJson = target ? JSON.stringify(target) : null;
  // The answer of another request never shows (NFR-USA-009).
  const request = JSON.stringify([sessionId, shotNumber, targetJson, controlMs, revision]);
  useEffect(() => {
    if (!sessionId || !shotNumber || !targetJson) return;
    let loaded: LiveTrace | null = null;
    const reading = new AbortController();
    let retry: number | undefined;
    void requestJson<ShotDetail>(
      `/api/v1/history/sessions/${encodeURIComponent(sessionId)}/shots/${shotNumber}?control_ms=${controlMs}`,
      { signal: reading.signal },
    )
      .then((shot) => {
        if (reading.signal.aborted) return;
        if (!Array.isArray(shot.points)) throw new Error(t('shot.stationSentNoShot'));
        loaded = new LiveTrace();
        loaded.configure_target_json(targetJson);
        loaded.set_control_ms(controlMs);
        loaded.load_recorded_json(JSON.stringify(shot.points), shot.shot.t_us);
        model.current = loaded;
        const render = unpackTrace(loaded.render_packed());
        if (!shot.complete) {
          render.finished = false;
          render.phase = 'tracking';
        }
        // The AAP of the shot's control window, for the AAP cross. The
        // station knows the previous shot of a rapid-fire trace (FR-TRK-006).
        const metrics = JSON.parse(
          loaded.live_metrics_json(0, 0, shot.shot.x_mm, shot.shot.y_mm, new Float64Array()),
        ) as LiveMetrics | null;
        const live = metrics && {
          ...metrics,
          aap_x_mm: stored(shot, 'aap_x_mm') ?? metrics.aap_x_mm,
          aap_y_mm: stored(shot, 'aap_y_mm') ?? metrics.aap_y_mm,
        };
        setAnswer({ request, shot, trace: render, live, error: null });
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
  }, [request, sessionId, shotNumber, targetJson, controlMs, attempt]);
  const { shot, trace, live, error } = answer?.request === request ? answer : EMPTY;
  return { shot, trace, live, model, error };
}

/**
 * The `TargetView` callbacks that draw the trace of a recorded model. The
 * functions stay the same while the target stays (NFR-PERF-015).
 */
export function useRecordedRenderers(
  model: { current: LiveTrace | null },
  target: Target | null,
): Pick<ComponentProps<typeof TargetView>, 'renderStyled' | 'sampleTimes'> {
  return useMemo(
    () => ({
      renderStyled: (settings, at, x, y) =>
        model.current && target ? styledTrace(model.current, target, settings, at, x, y) : null,
      sampleTimes: () => (model.current ? (JSON.parse(model.current.sample_times_json()) as number[]) : []),
    }),
    [model, target],
  );
}
