import { useCallback, useMemo } from 'react';
import { cvd_palette_json } from '../pkg/oosst_wasm';
import { useAnalysisPreferences } from './analysisPreferences';
import { useAppSetting } from './appSettings';
import type { SessionDetail } from './HistoryHeading';
import { shotsOnFace } from './sessionFace';
import { readTraces } from './traceRead';
import {
  overlayTraces,
  scopeShots,
  toggleTick,
  type OverlayMode,
  type OverlayPosition,
  type OverlayScope,
  type TraceAnswer,
} from './traceOverlay';
import { useLoad } from './useLoad';
import { useStateOf } from './useStateOf';
import { enumCodec, useViewSetting } from './viewSettings';

const OVERLAY_MODES = enumCodec<OverlayMode>(['single', 'compare', 'all']);
const OVERLAY_POSITIONS = enumCodec<OverlayPosition>(['shot_point', 'absolute']);
const OVERLAY_SCOPES = enumCodec<OverlayScope>(['series', 'phase', 'session']);
const NO_TRACES: TraceAnswer[] = [];

/**
 * The trace overlays of the open session (FR-REP-004, FR-PAR-004): the view
 * settings, the shots that the user marked, and the traces from the station.
 */
export function useTraceOverlays({
  sessionId,
  sessionPath,
  detail,
  faceId,
  shotNumber,
  reload,
}: {
  sessionId: string | null;
  sessionPath: string | null;
  detail: SessionDetail | null;
  /** The target face that the view shows: an overlay has only its shots. */
  faceId: string;
  shotNumber: number | null;
  /** A new value reads the traces again. */
  reload: number;
}) {
  const [mode, setMode] = useViewSetting<OverlayMode>('history', 'overlay_mode', OVERLAY_MODES, 'single');
  const [position, setPosition] = useViewSetting<OverlayPosition>(
    'history',
    'overlay_position',
    OVERLAY_POSITIONS,
    'shot_point',
  );
  const [scope, setScope] = useViewSetting<OverlayScope>(
    'history',
    'overlay_scope',
    OVERLAY_SCOPES,
    'session',
  );
  const [ticked, setTicked] = useStateOf<number[]>(sessionId, []);
  const palette = useMemo(() => JSON.parse(cvd_palette_json()) as string[], []);
  const overlayNumbers = useMemo(() => {
    if (!detail || mode === 'single') return [];
    const { shots, faces } = detail.snapshot;
    const onFace = shotsOnFace(shots, faces, faceId).map((item) => item.number);
    const numbers = mode === 'compare' ? ticked : scopeShots(shots, scope, shotNumber);
    return numbers.filter((number) => onFace.includes(number));
  }, [detail, faceId, mode, scope, ticked, shotNumber]);
  const overlayKey = overlayNumbers.join(',');
  const beforeMs = useAnalysisPreferences()[0].control_ms;
  const followthroughMs = useAppSetting<number>('metrics.followthrough_ms');
  const overlayRead = useLoad<TraceAnswer[]>(
    sessionPath && overlayKey
      ? `${sessionPath}/traces?shots=${overlayKey}&before_ms=${beforeMs}&after_ms=${followthroughMs}`
      : null,
    {
      subject: sessionId ?? '',
      revision: reload,
      read: (_path, signal) =>
        readTraces(sessionPath ?? '', overlayNumbers, beforeMs, followthroughMs, signal),
    },
  );
  const overlayAnswers = overlayRead.data ?? NO_TRACES;
  const traces = useMemo(
    () => (mode === 'single' ? null : overlayTraces(overlayAnswers, position, palette)),
    [mode, overlayAnswers, position, palette],
  );
  const tick = useCallback(
    (number: number) => setTicked((current) => toggleTick(current, number)),
    [setTicked],
  );
  return {
    mode,
    setMode,
    position,
    setPosition,
    scope,
    setScope,
    ticked,
    tick,
    /** The traces to draw, or null in the mode Single. */
    traces,
    error: overlayRead.error,
  };
}

export type TraceOverlays = ReturnType<typeof useTraceOverlays>;
