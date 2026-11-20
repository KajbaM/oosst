import { useEffect, useRef, useState, type ComponentProps } from 'react';
import { LiveTrace } from '../pkg/oosst_wasm';
import { errorMessage, requestJson } from './api';
import type { MetricValues, ShiftPoint, TimelinePoint } from './analysisPreferences';
import type { ShotAudio } from './laneData';
import type TargetView from './TargetView';
import type { LiveMetrics, Shot, Target, TracePoint, TraceRender } from './types';
import { t } from './i18n';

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
  classic: boolean;
  /** A new value reads the shot again (a changed shot or a new recording). */
  revision: string | number;
}

/**
 * Reads one stored shot and loads its samples into a core trace model.
 * Gives the shot detail, the rendered trace, the AAP of the control window,
 * the model and the error of the last read.
 */
export function useRecordedShot({ sessionId, shotNumber, target, controlMs, classic, revision }: Request) {
  const [shot, setShot] = useState<ShotDetail | null>(null);
  const [trace, setTrace] = useState<TraceRender | null>(null);
  const [live, setLive] = useState<LiveMetrics | null>(null);
  const [error, setError] = useState<string | null>(null);
  const model = useRef<LiveTrace | null>(null);
  const targetJson = target ? JSON.stringify(target) : null;
  useEffect(() => {
    setShot(null);
    setTrace(null);
    setError(null);
    if (!sessionId || !shotNumber || !targetJson) return;
    let active = true;
    let loaded: LiveTrace | null = null;
    void requestJson<ShotDetail>(
      `/api/v1/history/sessions/${encodeURIComponent(sessionId)}/shots/${shotNumber}?control_ms=${controlMs}`,
    )
      .then((shot) => {
        if (!active) return;
        if (!Array.isArray(shot.points)) throw new Error(t('shot.stationSentNoShot'));
        loaded = new LiveTrace();
        loaded.configure_target_json(targetJson);
        loaded.set_control_ms(controlMs);
        loaded.load_recorded_json(JSON.stringify(shot.points), shot.shot.t_us);
        model.current = loaded;
        // The AAP of the shot's control window, for the AAP cross.
        setLive(
          JSON.parse(loaded.live_metrics_json(0, 0, shot.shot.x_mm, shot.shot.y_mm)) as LiveMetrics | null,
        );
        const render = JSON.parse(loaded.render_json(classic)) as TraceRender;
        if (!shot.complete) {
          render.finished = false;
          render.phase = 'tracking';
        }
        setTrace(render);
        setShot(shot);
      })
      .catch((reason: unknown) => {
        if (active) setError(errorMessage(reason));
      });
    return () => {
      active = false;
      if (model.current === loaded) model.current = null;
      loaded?.free();
    };
  }, [sessionId, shotNumber, targetJson, classic, controlMs, revision]);
  return { shot, trace, live, model, error };
}

/** The `TargetView` callbacks that draw the trace of a recorded shot model. */
export function recordedRenderers(
  model: { current: LiveTrace | null },
  target: Target,
): Pick<ComponentProps<typeof TargetView>, 'renderStyled' | 'renderReplay' | 'sampleTimes'> {
  return {
    renderStyled: (settings, at, x, y, classicColors) =>
      model.current
        ? (JSON.parse(
            model.current.render_styled_json(
              JSON.stringify(target),
              JSON.stringify(settings),
              classicColors,
              x,
              y,
              at ?? -1,
            ),
          ) as TraceRender)
        : null,
    renderReplay: (at, classicColors) =>
      model.current ? (JSON.parse(model.current.replay_json(classicColors, at)) as TraceRender) : null,
    sampleTimes: () => (model.current ? (JSON.parse(model.current.sample_times_json()) as number[]) : []),
  };
}
