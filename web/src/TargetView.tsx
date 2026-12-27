import { layerCanvas, useCanvasRevision } from './canvasRestore';
import {
  useEffect,
  useImperativeHandle,
  useMemo,
  useRef,
  useState,
  type ReactNode,
  type RefObject,
} from 'react';
import type { OverlayTrace } from './traceOverlay';
import DraftNumber from './DraftNumber';
import { Maximize, ZoomIn, ZoomOut } from 'lucide-react';
import { group_summary_json, preset_trace_colors_json } from '../pkg/oosst_wasm';
import {
  nextColorChoice,
  useDisplayPreferences,
  useTracePalette,
  type ColorChoice,
  type DisplayPreferences,
} from './displayPreferences';
import ReplayTransport, { REPLAY_SPEEDS, type LoopWindow } from './ReplayTransport';
import { playheadAt } from './replayClock';
import TraceColorEditor from './TraceColorEditor';
import { t } from './i18n';
import { formatShotScore, useScoreMode } from './scoreMode';
import { boundsAt, defaultAt, enumAt } from './settingsSchema';
import { useShortcutAction, type ShortcutAction } from './shortcuts';
import { seriesShots, seriesTitle, sessionStatistics, shotLabel, statisticsShots } from './shotNumbers';
import {
  LOGICAL_SIZE,
  appendStart,
  drawCentre,
  drawCross,
  drawGroupOverlay,
  drawSegments,
  drawShots,
  drawSighterMark,
  drawTargetFace,
  drawTenGlow,
  prepareCanvas,
  recordFrame,
  toCanvas,
  type GroupGeometry,
  type GroupOverlayKind,
  type InterpolatedStyle,
  type ViewGeometry,
} from './targetRenderer';
import { SEGMENT_STRIDE, TraceSegments } from './traceSegments';
import type { AimPoint, GradientLegend, LiveMetrics, Shot, Target, TraceRender, TraceState } from './types';
import { boolCodec, enumCodec, jsonCodec, numberCodec, useViewSetting } from './viewSettings';
import { TARGET_VIEW_SETTING_KEYS, targetViewSettings } from './targetViewSettings';
import { AdvancedChangedNotice, HiddenSettingsGroup, UiModeSwitch, useHiddenSettings } from './uiMode';
import { useLatest } from './useLatest';
import { useStateOf } from './useStateOf';
import {
  FIT_MODES,
  ZOOM_MAX,
  ZOOM_MIN,
  AUTO_WINDOW_US,
  autoZoom,
  DOUBLE_TAP_MS,
  TAP_SLOP_PX,
  SMOOTH_ZOOM_MS,
  clampZoom,
  fitZoom,
  interpolateView,
  isDoubleTap,
  nextFitMode,
  panAbout,
  pinchStep,
  prefersReducedMotion,
  ringAt,
  ringZoom,
  zoomToRect,
  type FitMode,
  type Tap,
  type ViewPoint,
  type ZoomView,
} from './zoom';

/** Stops the replay at a time (µs), for a click in another view. */
export type SeekRef = RefObject<((at_us: number) => void) | null>;

interface Props {
  target: Target | null;
  /**
   * The state of the trace. A new object tells that the trace changed. A
   * recorded trace has its segments too, for the ghost and the brush.
   */
  trace: (TraceState & Partial<Pick<TraceRender, 'segments'>>) | null;
  shots: Shot[];
  recorded?: boolean;
  /** The next shot is a sighter, or the selected shot was one (FR-LIVE-010). */
  sighter?: boolean;
  selectedShotNumber?: number | null;
  /** Draws the trace with the display settings. Keep the function while the target stays. */
  renderStyled: (
    settings: DisplayPreferences,
    at: number | null,
    centerX: number,
    centerY: number,
  ) => TraceRender | null;
  seekRef?: SeekRef;
  /** Called with the replay playhead time (µs) or `null` (FR-REP-003). */
  onPlayheadChange?: (t_us: number | null) => void;
  /** Overlay traces in place of the single trace (FR-REP-004, FR-PAR-004). */
  traceOverlays?: OverlayTrace[] | null;
  /** A brushed time window to highlight on the trace (FR-MET-010). */
  brush?: { from_us: number; to_us: number } | null;
  /** Control-window metrics: draws the average aiming point (AAP) cross. */
  live?: LiveMetrics | null;
  /** Shot placement correction mode: clicks and drags move `point`. */
  correction?: { shotNumber: number; point: AimPoint; onPoint: (point: AimPoint) => void } | null;
  /** Sample times of the trace (µs) for the ±1 sample replay steps. */
  sampleTimes?: () => number[];
  /** Controls next to the replay transport (History shot navigation). */
  replayNavigation?: ReactNode;
  /** Start the replay when the trace is loaded (FR-REP-002: keep the replay mode). */
  autoPlay?: boolean;
  /** Reports the replay state, so the next shot can keep it. */
  onPlayingChange?: (playing: boolean) => void;
}

const groupGeometry = (shots: Shot[]) =>
  JSON.parse(group_summary_json(JSON.stringify(shots))) as GroupGeometry;

const fitModeCodec = enumCodec<FitMode>(FIT_MODES);
const interpolatedCodec = enumCodec<InterpolatedStyle>(['hidden', 'dashed', 'solid']);
const OVERLAYS = enumAt<GroupOverlayKind>('display.group_overlay');
const overlayCodec = jsonCodec(
  (value): value is GroupOverlayKind[] =>
    Array.isArray(value) && value.every((item) => OVERLAYS.includes(item as GroupOverlayKind)),
);
const pauseBounds = boundsAt('live.auto_replay.pause_ms');
const speedPctBounds = boundsAt('live.auto_replay.speed_pct');
const lineWidthBounds = boundsAt('display.trace_line_width_px');
const maxTraceBounds = boundsAt('display.max_trace_s');
const headingBounds = boundsAt('display.trace_heading_ms');
const speedBounds = boundsAt('display.speed_max_rings_per_s');
const loopCodec = jsonCodec(
  (value): value is LoopWindow =>
    typeof value === 'object' &&
    value !== null &&
    typeof (value as LoopWindow).before_ms === 'number' &&
    typeof (value as LoopWindow).after_ms === 'number',
);
// Control time C (`metrics.control_time_ms`) for a trace that has none yet.
const controlDefaultUs = defaultAt<number>('metrics.control_time_ms') * 1000;
const OVERLAY_LABELS: Record<GroupOverlayKind, string> = {
  mpi: t('target.mpiCross'),
  enclosing_circle: t('target.enclosingCircle'),
  extreme_spread: t('target.extremeSpread'),
  r50: 'R50 circle',
};
const FIT_LABELS: Record<FitMode, string> = {
  fit_card: t('target.fitCard'),
  fit_scoring: t('target.fitScoringArea'),
  fit_black: t('target.fitBlack'),
  fit_9: t('target.fit9Ring'),
  auto: t('target.autoFollowTrace'),
};

function GradientBar({ gradient }: { gradient: GradientLegend }) {
  const background = `linear-gradient(90deg, ${gradient.stops
    .map((stop) => `${stop.color} ${(stop.offset * 100).toFixed(1)}%`)
    .join(', ')})`;
  return (
    <span
      className="gradient-legend"
      aria-label={t('target.gradientLabel', {
        title: gradient.title,
        max: gradient.max.toFixed(1),
        unit: gradient.unit,
      })}
    >
      <span className="gradient-title">
        {gradient.title} ({gradient.unit})
      </span>
      <span className="gradient-scale">
        <span className="gradient-bar" style={{ background }} />
        {gradient.ticks.map((tick) => (
          <span key={tick.label} className="gradient-tick" style={{ left: `${tick.offset * 100}%` }}>
            {tick.label}
          </span>
        ))}
      </span>
      <span className="gradient-max">
        {t('target.gradientMax', { max: gradient.max.toFixed(gradient.max < 10 ? 1 : 0) })}
      </span>
    </span>
  );
}

/** A client position in logical canvas units from the canvas centre. */
function toLogical(bounds: DOMRect, clientX: number, clientY: number): ViewPoint {
  return {
    x: ((clientX - bounds.left) * LOGICAL_SIZE) / bounds.width - LOGICAL_SIZE / 2,
    y: ((clientY - bounds.top) * LOGICAL_SIZE) / bounds.height - LOGICAL_SIZE / 2,
  };
}

const sameView = (a: ZoomView, b: ZoomView) =>
  a.zoom === b.zoom && a.pan.x === b.pan.x && a.pan.y === b.pan.y;

/**
 * The view to draw (FR-PAR-003 smooth zoom). When `wanted` changes and
 * `animate` is true, the shown view moves to `wanted` in `SMOOTH_ZOOM_MS`.
 * Otherwise the shown view is `wanted` at once.
 */
function useSmoothView(wanted: ZoomView, animate: boolean): ZoomView {
  const [target, setTarget] = useState(wanted);
  // `start` and `at` are times of animation frames; null before the first one.
  const [motion, setMotion] = useState<{
    from: ZoomView;
    start: number | null;
    at: number | null;
  } | null>(null);
  const viewOf = (moving: NonNullable<typeof motion>, to: ZoomView) =>
    interpolateView(moving.from, to, ((moving.at ?? 0) - (moving.start ?? 0)) / SMOOTH_ZOOM_MS);
  let current = motion;
  if (!sameView(target, wanted)) {
    // The new movement starts at the shown view. It keeps the frame time, so
    // a target that moves with each frame does not stop the movement.
    current = animate
      ? { from: motion ? viewOf(motion, target) : target, start: motion?.at ?? null, at: motion?.at ?? null }
      : null;
    setTarget(wanted);
    setMotion(current);
  }
  const moving = current !== null;
  useEffect(() => {
    if (!moving) return;
    let frame = 0;
    const step = (time: number) => {
      setMotion((last) => {
        if (!last) return null;
        const start = last.start ?? time;
        return time - start >= SMOOTH_ZOOM_MS ? null : { ...last, start, at: time };
      });
      frame = requestAnimationFrame(step);
    };
    frame = requestAnimationFrame(step);
    return () => cancelAnimationFrame(frame);
  }, [moving]);
  return current ? viewOf(current, wanted) : wanted;
}

/** Largest distance from the centre of the newest trace part (auto zoom). */
function traceRadius(segments: TraceSegments): number | null {
  const { endUs, numbers } = segments;
  if (endUs === null) return null;
  let radius = 0;
  for (let index = segments.length - 1; index >= 0; index--) {
    if (segments.toUs(index) < endUs - AUTO_WINDOW_US) break;
    const at = index * SEGMENT_STRIDE;
    radius = Math.max(radius, Math.hypot(numbers[at + 3], numbers[at + 4]));
  }
  return radius;
}

/**
 * The target view with its toolbars. The group counts the hidden settings
 * of the toolbars and of the Display options panel (FR-UI-008).
 */
export default function TargetView(props: Props) {
  return (
    <HiddenSettingsGroup>
      <TargetViewContent {...props} />
    </HiddenSettingsGroup>
  );
}

function TargetViewContent({
  target,
  trace,
  shots,
  recorded = false,
  sighter = false,
  selectedShotNumber,
  renderStyled,
  seekRef,
  onPlayheadChange,
  brush = null,
  traceOverlays = null,
  live,
  correction,
  sampleTimes,
  replayNavigation,
  autoPlay = false,
  onPlayingChange,
}: Props) {
  // Drawing transform of the last frame, for canvas → target mm conversion.
  const geometry = useRef<ViewGeometry>({ centerX: 400, centerY: 400, scale: 1 });
  const correcting = useRef(false);
  const [display, setDisplay] = useDisplayPreferences();
  const [palette, setPalette] = useTracePalette();
  const [canvasSize, setCanvasSize] = useState(520);
  const [pickedSeries, setSeries] = useState(0);
  const [chosenShot, setPickedShot] = useState(0);
  const canvasRef = useRef<HTMLCanvasElement>(null);
  const revision = useCanvasRevision();
  // Cached layers (docs/13 §10.1): static target face and the trace.
  // The definition, not only the id: an edited custom target keeps its id.
  const faceDefinition = useMemo(() => JSON.stringify(target), [target]);
  const faceLayer = useRef<{ canvas: HTMLCanvasElement; key: string } | null>(null);
  const traceLayer = useRef<{ canvas: HTMLCanvasElement; key: string; drawn: TraceSegments } | null>(null);
  const shotLayer = useRef<{ canvas: HTMLCanvasElement; key: string; drawn: readonly unknown[] } | null>(
    null,
  );
  const [scoreMode] = useScoreMode();
  const [showGhost, setShowGhost] = useViewSetting(
    'live',
    'ghost',
    boolCodec,
    defaultAt<boolean>('display.ghost_previous'),
  );
  const [autoReplay, setAutoReplay] = useViewSetting(
    'live',
    'auto_replay',
    boolCodec,
    defaultAt<boolean>('live.auto_replay.enabled'),
  );
  const [autoPauseMs, setAutoPauseMs] = useViewSetting(
    'live',
    'auto_replay_pause_ms',
    numberCodec(pauseBounds.min, pauseBounds.max),
    defaultAt<number>('live.auto_replay.pause_ms'),
  );
  const [autoSpeedPct, setAutoSpeedPct] = useViewSetting(
    'live',
    'auto_replay_speed_pct',
    numberCodec(speedPctBounds.min, speedPctBounds.max),
    defaultAt<number>('live.auto_replay.speed_pct'),
  );
  const [fitMode, setFitMode] = useViewSetting(
    'live',
    'zoom_mode',
    fitModeCodec,
    defaultAt<FitMode>('display.zoom'),
  );
  const [manual, setManual] = useViewSetting('live', 'zoom_manual', boolCodec, false);
  const [storedZoom, setStoredZoom] = useViewSetting('live', 'zoom', numberCodec(ZOOM_MIN, ZOOM_MAX), 1);
  const [smoothZoom, setSmoothZoom] = useViewSetting(
    'live',
    'smooth_zoom',
    boolCodec,
    defaultAt<boolean>('display.smooth_zoom'),
  );
  const [interpolated, setInterpolated] = useViewSetting(
    'live',
    'show_interpolated',
    interpolatedCodec,
    defaultAt<InterpolatedStyle>('display.show_interpolated'),
  );
  const [groupOn, setGroupOn] = useViewSetting('live', 'group_overlay_on', boolCodec, false);
  const [overlays, setOverlays] = useViewSetting(
    'live',
    'group_overlay',
    overlayCodec,
    defaultAt<GroupOverlayKind[]>('display.group_overlay'),
  );
  const [speed, setSpeed] = useViewSetting('live', 'replay_speed', numberCodec(0.1, 4, REPLAY_SPEEDS), 1);
  const [loop, setLoop] = useViewSetting('live', 'replay_loop_on', boolCodec, false);
  const [loopWindow, setLoopWindow] = useViewSetting('live', 'replay_loop', loopCodec, {
    before_ms: defaultAt<number>('live.replay_loop.before_ms'),
    after_ms: defaultAt<number>('live.replay_loop.after_ms'),
  });
  const [autoZoomValue, setAutoZoomValue] = useState<number | null>(null);
  const [pan, setPan] = useStateOf(target?.id, { x: 0, y: 0 });
  const pointers = useRef(new Map<number, { x: number; y: number }>());
  // Rubber-band zoom (FR-PAR-003): the start of a Shift + drag (CSS px from the
  // canvas corner) and the rectangle to show (CSS px in the target stage).
  const bandStart = useRef<{ id: number; x: number; y: number } | null>(null);
  const [band, setBand] = useState<{ left: number; top: number; width: number; height: number } | null>(null);
  // A direct change (wheel, slider, pinch, pan) shows the new view at once.
  const jump = useRef(false);
  // Touch gestures (FR-UI-007): the open tap, the last tap and the type of the last pointer.
  const tapStart = useRef<(Tap & { id: number }) | null>(null);
  const lastTap = useRef<Tap | null>(null);
  const lastPointerType = useRef('mouse');
  const first = trace?.first_t_us ?? 0;
  const last = trace?.last_t_us ?? first;
  const shotUs = trace?.shot_t_us ?? null;
  const canReplay = Boolean(trace?.finished && trace.points > 1 && last > first);
  const bounded = (at: number) => Math.max(first, Math.min(last, at));
  const loopActive = loop && shotUs !== null;
  const loopStart = loopActive ? bounded(shotUs - loopWindow.before_ms * 1000) : first;
  const loopEnd = loopActive ? bounded(shotUs + loopWindow.after_ms * 1000) : last;
  // A replay belongs to one episode, so a new episode ends it at once
  // (E2E-16). History keeps a playing replay on the previous or next shot:
  // it starts with the trace of that shot (FR-REP-002).
  const episode = `${trace?.first_t_us} ${target?.id}`;
  const resumes = autoPlay && canReplay;
  const [playhead, setPlayhead] = useStateOf<number | null>(episode, resumes ? loopStart : null);
  const [playing, setPlaying] = useStateOf(episode, resumes);
  // Auto-replay plays at `live.auto_replay.speed_pct`; manual replay at `speed`.
  const [autoPlaying, setAutoPlaying] = useStateOf(episode, false);
  const autoReplayTimer = useRef<number | undefined>(undefined);
  const playheadListener = useLatest(onPlayheadChange);
  useEffect(() => {
    playheadListener.current?.(playhead);
  }, [playhead, playheadListener]);
  // An undo can remove the selected shot or series: then the newest one shows again.
  const pickedShot = shots.some((shot) => shot.number === chosenShot) ? chosenShot : 0;
  const selectedNumber = pickedShot || selectedShotNumber || shots.at(-1)?.number || 1;
  // Series come from the core (session actor `series_index`, FR-SES-007).
  const statistics = useMemo(() => sessionStatistics(shots), [shots]);
  const groups = useMemo(() => seriesShots(shots, statistics), [shots, statistics]);
  const series = statistics.series.some((item) => item.number === pickedSeries) ? pickedSeries : 0;
  const selectedIndex = shots.findIndex((shot) => shot.number === selectedNumber);
  const currentSeries =
    series ||
    statistics.trend.points.at(selectedIndex)?.series ||
    statistics.trend.points.at(-1)?.series ||
    1;
  const scopedShots = useMemo(() => {
    if (display.shot_scope === 'series') return groups[currentSeries - 1] ?? [];
    return shots.filter(
      (shot) =>
        display.shot_scope === 'session' ||
        (display.shot_scope === 'last' && shot.number === shots.at(-1)?.number) ||
        (display.shot_scope === 'selected' && shot.number === selectedNumber),
    );
  }, [shots, groups, display.shot_scope, selectedNumber, currentSeries]);
  // Group colouring uses the shown group; with markers hidden, the session.
  // Only shots that count in the statistics make a group (FR-SES-005).
  const groupShots = useMemo(
    () => statisticsShots(display.shot_scope === 'none' ? shots : scopedShots),
    [scopedShots, shots, display.shot_scope],
  );
  const group = useMemo(() => groupGeometry(groupShots), [groupShots]);
  // The MPI cross is the session MPI: the absolute-ten centre of 10a0.
  const sessionGroup = useMemo(() => groupGeometry(statisticsShots(shots)), [shots]);
  // The custom intervals apply only while the custom preset is on (FR-PAR-002).
  const styleSettings = useMemo(
    () => ({ ...display, trace_colors: palette === 'custom' ? display.trace_colors : null }),
    [display, palette],
  );
  const groupX = group.mpi_x_mm ?? 0;
  const groupY = group.mpi_y_mm ?? 0;
  const displayTrace = useMemo(
    () => (trace ? renderStyled(styleSettings, playhead, groupX, groupY) : null),
    [trace, renderStyled, styleSettings, playhead, groupX, groupY],
  );
  const legendTrace = displayTrace ?? trace;
  // The brushed window of a recorded trace (FR-MET-010).
  const brushed = useMemo(
    () => (brush && trace?.segments?.startingIn(brush.from_us, brush.to_us)) || null,
    [brush, trace],
  );
  const colorChoice: ColorChoice = display.color_mode === 'time' ? palette : display.color_mode;
  const overlaySet = useMemo(() => new Set(overlays), [overlays]);
  // FR-UI-008: the simple mode shows the basic settings only. A hidden
  // setting still applies; one that is not the default counts.
  const shows = useHiddenSettings(
    TARGET_VIEW_SETTING_KEYS,
    targetViewSettings({
      display,
      palette,
      ghost: showGhost,
      interpolated,
      overlays: OVERLAYS.filter((overlay) => overlaySet.has(overlay)),
      smoothZoom,
      autoPauseMs,
      autoSpeedPct,
      loopWindow,
    }),
  );

  // Zoom: a fit mode (or auto) unless the user zoomed by hand.
  const autoActive = !manual && fitMode === 'auto';
  const autoRadius = autoActive ? traceRadius(displayTrace?.segments ?? TraceSegments.EMPTY) : null;
  let zoom = manual ? storedZoom : target ? fitZoom(target, fitMode) : 1;
  if (autoActive && target) {
    zoom = autoZoom(target, autoZoomValue ?? zoom, autoRadius);
    if (zoom !== autoZoomValue) setAutoZoomValue(zoom);
  }
  const zoomRef = useLatest(zoom);
  // The flag applies to the render of the change only, so it is not a state.
  // eslint-disable-next-line react-hooks/refs
  const shown = useSmoothView({ zoom, pan }, smoothZoom && !jump.current && !prefersReducedMotion());
  useEffect(() => {
    jump.current = false;
  });

  /**
   * Zoom about `anchor`, and move the point below the anchor to `to` (logical
   * units from the centre). A `direct` change does not animate.
   */
  function changeZoom(
    next: number,
    anchor: ViewPoint = { x: 0, y: 0 },
    to: ViewPoint = anchor,
    direct = false,
  ) {
    const bounded = clampZoom(next);
    const ratio = bounded / zoomRef.current;
    jump.current = direct;
    zoomRef.current = bounded;
    setManual(true);
    setStoredZoom(bounded);
    setPan((pan) => panAbout(pan, ratio, anchor, to));
  }
  function fitTarget() {
    setManual(false);
    setPan({ x: 0, y: 0 });
  }
  function chooseFit(mode: FitMode) {
    setFitMode(mode);
    setAutoZoomValue(null);
    fitTarget();
  }
  /** Zoom to the rubber-band rectangle with the corners `a` and `b` (CSS px from the canvas corner). */
  function zoomToBand(bounds: DOMRect, a: ViewPoint, b: ViewPoint) {
    const next = zoomToRect(
      shown,
      toLogical(bounds, bounds.left + a.x, bounds.top + a.y),
      toLogical(bounds, bounds.left + b.x, bounds.top + b.y),
    );
    if (!next) return;
    jump.current = false;
    zoomRef.current = next.zoom;
    setManual(true);
    setStoredZoom(next.zoom);
    setPan(next.pan);
  }
  function zoomToRing(score: number) {
    if (!target) return;
    const next = ringZoom(target, score);
    if (next === null) return;
    setPan({ x: 0, y: 0 });
    zoomRef.current = next;
    setManual(true);
    setStoredZoom(next);
  }
  function cancelAutoReplay() {
    window.clearTimeout(autoReplayTimer.current);
    autoReplayTimer.current = undefined;
  }
  /** Stops the replay at a time, or with the complete trace (`null`). */
  function stopAt(at: number | null) {
    cancelAutoReplay();
    setPlaying(false);
    setPlayhead(at);
  }
  useImperativeHandle(seekRef, () => stopAt);
  const seek = (at: number) => stopAt(bounded(at));
  function stepSample(direction: -1 | 1) {
    const times = sampleTimes?.() ?? [];
    const now = playhead ?? last;
    const next =
      direction > 0 ? times.find((time) => time > now) : [...times].reverse().find((time) => time < now);
    seek(next ?? (direction > 0 ? last : first));
  }
  function togglePlay() {
    cancelAutoReplay();
    setAutoPlaying(false);
    if (playing) setPlaying(false);
    else if (canReplay) {
      if (playhead === null || playhead >= loopEnd) setPlayhead(loopStart);
      setPlaying(true);
    }
  }

  useShortcutAction((action: ShortcutAction) => {
    if (action.startsWith('zoom_ring_')) zoomToRing(Number(action.slice('zoom_ring_'.length)));
    else if (action === 'zoom_cycle') chooseFit(nextFitMode(fitMode));
    else if (action === 'fit') fitTarget();
    else if (action === 'replay') togglePlay();
    else if (action === 'step_back') stepSample(-1);
    else if (action === 'step_forward') stepSample(1);
    else if (action === 'back_100') seek((playhead ?? last) - 100_000);
    else if (action === 'forward_100') seek((playhead ?? last) + 100_000);
    else if (action === 'jump_shot' && shotUs !== null) seek(shotUs);
    else if (action === 'loop_toggle') setLoop(!loop);
    else if (action === 'group_toggle') setGroupOn(!groupOn);
    else if (action === 'scope_toggle')
      setDisplay({ shot_scope: display.shot_scope === 'series' ? 'session' : 'series' });
    else if (action === 'color_cycle') {
      const next = nextColorChoice(colorChoice, display.trace_colors !== null);
      if (next === 'oosst' || next === 'custom') {
        setPalette(next);
        setDisplay({ color_mode: 'time' });
      } else setDisplay({ color_mode: next });
    }
  });

  const latestZoom = useLatest(changeZoom);
  useEffect(() => {
    const canvas = canvasRef.current;
    if (!canvas) return;
    const wheel = (event: WheelEvent) => {
      event.preventDefault();
      const anchor = toLogical(canvas.getBoundingClientRect(), event.clientX, event.clientY);
      latestZoom.current(zoomRef.current * Math.exp(-event.deltaY * 0.001), anchor, anchor, true);
    };
    canvas.addEventListener('wheel', wheel, { passive: false });
    return () => canvas.removeEventListener('wheel', wheel);
  }, [latestZoom, zoomRef]);

  useEffect(() => {
    const canvas = canvasRef.current;
    if (!canvas || typeof ResizeObserver === 'undefined') return;
    const observer = new ResizeObserver(([entry]) => {
      const width = Math.round(entry.contentRect.width);
      if (width > 0) setCanvasSize(width);
    });
    observer.observe(canvas);
    return () => observer.disconnect();
  }, []);

  // Auto-replay (FR-PAR-001): after the post-shot window and the pause.
  const startAutoReplay = useLatest(() => {
    setPlayhead(first);
    setAutoPlaying(true);
    setPlaying(true);
  });
  useEffect(() => {
    if (!autoReplay || !canReplay || shotUs == null || autoPlay) return;
    autoReplayTimer.current = window.setTimeout(() => startAutoReplay.current(), autoPauseMs);
    return cancelAutoReplay;
  }, [autoReplay, canReplay, first, shotUs, autoPauseMs, autoPlay, startAutoReplay]);

  // The replay mode stays while the next shot loads.
  const replays = playing || (autoPlay && !canReplay);
  useEffect(() => onPlayingChange?.(replays), [replays, onPlayingChange]);

  const playSpeed = autoPlaying ? autoSpeedPct / 100 : speed;
  useEffect(() => {
    if (!playing) return;
    const start = autoPlaying ? first : loopStart;
    const end = autoPlaying ? last : loopEnd;
    let origin = Math.max(start, Math.min(end, playhead ?? start));
    // The replay reads performance.now() in each frame. It does not use the
    // time stamp of the animation frame (see replayClock.ts).
    let started = performance.now();
    let frame = 0;
    const step = () => {
      const now = performance.now();
      let at = playheadAt(origin, started, now, playSpeed);
      if (at >= end) {
        if (loopActive && !autoPlaying) {
          origin = start;
          started = now;
          at = start;
        } else {
          setPlayhead(end);
          setPlaying(false);
          setAutoPlaying(false);
          return;
        }
      }
      setPlayhead(at);
      frame = requestAnimationFrame(step);
    };
    frame = requestAnimationFrame(step);
    return () => cancelAnimationFrame(frame);
    // Playback starts from the playhead at the moment Play is pressed; the
    // animation itself advances the playhead, so it must not restart the loop.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [playing, episode, last, playSpeed, loopActive, loopStart, loopEnd]);

  useEffect(() => {
    const canvas = canvasRef.current;
    if (!canvas || !target) return;
    const started = performance.now();
    const pixels = Math.max(200, Math.round(canvasSize * (window.devicePixelRatio || 1)));
    const center = LOGICAL_SIZE / 2;
    const centerX = center + shown.pan.x;
    const centerY = center + shown.pan.y;
    const outerDiameter = Math.max(...target.rings.map((ring) => ring.diameter_mm));
    const halfWidth = trace?.canvas_half_width_mm ?? 0;
    const scale = (halfWidth > 0 ? 400 / halfWidth : 520 / outerDiameter) * shown.zoom;
    const view: ViewGeometry = { centerX, centerY, scale };
    geometry.current = view;
    const geometryKey = `${revision}|${pixels}|${centerX}|${centerY}|${scale}`;

    // Static layer: redrawn only when the view or the target changes.
    const faceKey = `${geometryKey}|${faceDefinition}|${display.paper_color}|${display.show_rings}|${display.show_inner_ten}|${display.show_ring_numbers}|${sighter}`;
    if (!faceLayer.current || faceLayer.current.key !== faceKey) {
      const layer = faceLayer.current?.canvas ?? layerCanvas();
      const context = prepareCanvas(layer, pixels);
      if (context) {
        drawTargetFace(context, target, view, {
          paper: display.paper_color,
          showRings: display.show_rings,
          showInnerTen: display.show_inner_ten,
          showNumbers: display.show_ring_numbers,
        });
        if (sighter) drawSighterMark(context);
      }
      faceLayer.current = { canvas: layer, key: faceKey };
    }

    // Trace layer: appends new segments; redraws only when the drawn trace
    // is not a prefix of the new one (recolouring at the shot, clipping).
    const ghostSegments = recorded && playhead !== null ? trace?.segments : displayTrace?.ghost_segments;
    const segments = displayTrace?.segments ?? TraceSegments.EMPTY;
    const ghost = (showGhost && ghostSegments) || TraceSegments.EMPTY;
    const ghostKey = ghost.length ? `${ghost.fromUs(0)}|${ghost.color(ghost.length - 1)}` : '';
    const traceKey = `${geometryKey}|${display.line_width}|${display.fade_colors}|${interpolated}|${ghost.length}|${ghostKey}`;
    const options = { lineWidth: display.line_width, fade: display.fade_colors, interpolated };
    let layer = traceLayer.current;
    const start = layer && layer.key === traceKey ? appendStart(layer.drawn, segments) : -1;
    const incremental = start >= 0 && layer !== null;
    if (!incremental || !layer) {
      const canvasLayer = layer?.canvas ?? layerCanvas();
      const context = prepareCanvas(canvasLayer, pixels);
      if (context) {
        if (ghost.length) {
          context.save();
          context.globalAlpha = 0.3;
          drawSegments(context, view, ghost, options);
          context.restore();
        }
        drawSegments(context, view, segments, options);
      }
      layer = { canvas: canvasLayer, key: traceKey, drawn: segments };
    } else {
      const context = layer.canvas.getContext('2d');
      if (context && start < segments.length) drawSegments(context, view, segments.slice(start), options);
      layer = { ...layer, drawn: segments };
    }
    traceLayer.current = layer;

    if (canvas.width !== pixels) canvas.width = pixels;
    if (canvas.height !== pixels) canvas.height = pixels;
    const context = canvas.getContext('2d');
    if (!context) return;
    context.setTransform(1, 0, 0, 1, 0, 0);
    context.drawImage(faceLayer.current.canvas, 0, 0);
    // The glow goes under the trace, so that it does not hide the trace.
    if (displayTrace?.on_target) {
      context.setTransform(pixels / LOGICAL_SIZE, 0, 0, pixels / LOGICAL_SIZE, 0, 0);
      drawTenGlow(context, view, target);
      context.setTransform(1, 0, 0, 1, 0, 0);
    }
    if (!traceOverlays) context.drawImage(layer.canvas, 0, 0);
    context.setTransform(pixels / LOGICAL_SIZE, 0, 0, pixels / LOGICAL_SIZE, 0, 0);
    // Trace heading (FR-SET-006): the newest part of the live trace at double width.
    const latestUs = segments.endUs;
    if (
      display.trace_heading_ms > 0 &&
      !recorded &&
      playhead === null &&
      !traceOverlays &&
      latestUs !== null
    ) {
      const fromUs = latestUs - display.trace_heading_ms * 1000;
      const heading = segments.endingAfter(fromUs);
      if (heading.length)
        drawSegments(context, view, heading, { ...options, lineWidth: display.line_width * 2 });
    }
    // Overlay traces: one polyline per shot in its colour, a dot at its shot.
    for (const overlay of traceOverlays ?? []) {
      context.save();
      context.strokeStyle = overlay.color;
      context.fillStyle = overlay.color;
      context.lineWidth = display.line_width;
      context.lineJoin = 'round';
      context.beginPath();
      overlay.points.forEach((point, index) => {
        const at = toCanvas(view, point);
        if (index === 0 || point.break_before) context.moveTo(at.x, at.y);
        else context.lineTo(at.x, at.y);
      });
      context.stroke();
      const shotAt = toCanvas(view, overlay.shot);
      context.beginPath();
      context.arc(shotAt.x, shotAt.y, 3, 0, Math.PI * 2);
      context.fill();
      context.restore();
    }
    // The brushed window: a wide white stroke under the trace colours.
    if (brushed?.length && !traceOverlays) {
      context.save();
      context.globalAlpha = 0.55;
      drawSegments(context, view, brushed.inColor('#ffffff'), {
        ...options,
        lineWidth: display.line_width + 3,
      });
      context.restore();
      drawSegments(context, view, brushed, options);
    }

    const visibleShots =
      playhead === null ? scopedShots : scopedShots.filter((shot) => shot.t_us <= playhead);
    // Shot layer: a session can have many shots, and a frame of a trace or of
    // a replay changes them only when it passes the time of a shot. The count
    // is sufficient for that: a later playhead only adds shots.
    if (visibleShots.length || groupOn) {
      const shotKey = `${geometryKey}|${visibleShots.length}|${target.default_projectile_diameter_mm}|${display.show_scores && scoreMode}|${display.shot_marker}|${groupOn}`;
      const drawn = [scopedShots, group, groupShots, overlaySet];
      let shotsDrawn = shotLayer.current;
      if (shotsDrawn?.key !== shotKey || shotsDrawn.drawn.some((value, index) => value !== drawn[index])) {
        const layer = shotsDrawn?.canvas ?? layerCanvas();
        const context = prepareCanvas(layer, pixels);
        if (context) {
          if (groupOn) drawGroupOverlay(context, view, group, groupShots, overlaySet);
          drawShots(context, view, target, visibleShots, {
            highlight: visibleShots.at(-1)?.number,
            label: display.show_scores ? (shot) => formatShotScore(shot, scoreMode) : undefined,
            marker: display.shot_marker,
          });
        }
        shotsDrawn = { canvas: layer, key: shotKey, drawn };
        shotLayer.current = shotsDrawn;
      }
      context.setTransform(1, 0, 0, 1, 0, 0);
      context.drawImage(shotsDrawn.canvas, 0, 0);
      context.setTransform(pixels / LOGICAL_SIZE, 0, 0, pixels / LOGICAL_SIZE, 0, 0);
    }
    if (displayTrace?.head) {
      const point = toCanvas(view, displayTrace.head);
      context.beginPath();
      context.arc(point.x, point.y, 3.5, 0, Math.PI * 2);
      context.fillStyle = displayTrace.head_color;
      context.fill();
    }
    if (display.show_mpi && sessionGroup.mpi_x_mm !== null && sessionGroup.mpi_y_mm !== null) {
      drawCross(
        context,
        toCanvas(view, { x_mm: sessionGroup.mpi_x_mm, y_mm: sessionGroup.mpi_y_mm }),
        '#ffd23f',
        11,
      );
    }
    const aapVisible =
      display.show_aap &&
      live?.aap_x_mm != null &&
      live.aap_y_mm != null &&
      (playhead === null || playhead >= live.reference_t_us);
    if (aapVisible && live?.aap_x_mm != null && live.aap_y_mm != null) {
      const aap = toCanvas(view, { x_mm: live.aap_x_mm, y_mm: live.aap_y_mm });
      if (live.at_shot && live.shot_x_mm !== null && live.shot_y_mm !== null) {
        const shot = toCanvas(view, { x_mm: live.shot_x_mm, y_mm: live.shot_y_mm });
        context.save();
        context.setLineDash([5, 4]);
        context.strokeStyle = '#19c3e6';
        context.lineWidth = 1.6;
        context.beginPath();
        context.moveTo(aap.x, aap.y);
        context.lineTo(shot.x, shot.y);
        context.stroke();
        context.restore();
      }
      drawCross(context, aap, '#19c3e6', 8, true);
    }
    if (correction) {
      const original = shots.find((shot) => shot.number === correction.shotNumber);
      const radius = Math.max(5, (target.default_projectile_diameter_mm * scale) / 2);
      const to = toCanvas(view, correction.point);
      context.save();
      if (original) {
        const from = toCanvas(view, original);
        context.setLineDash([4, 3]);
        context.strokeStyle = '#7b8580';
        context.lineWidth = 1.5;
        context.beginPath();
        context.arc(from.x, from.y, radius, 0, Math.PI * 2);
        context.stroke();
        context.setLineDash([]);
        context.strokeStyle = '#19c3e6';
        context.lineWidth = 2;
        context.beginPath();
        context.moveTo(from.x, from.y);
        context.lineTo(to.x, to.y);
        context.stroke();
      }
      context.beginPath();
      context.arc(to.x, to.y, radius, 0, Math.PI * 2);
      context.fillStyle = 'rgba(25, 195, 230, 0.55)';
      context.fill();
      context.strokeStyle = '#ffffff';
      context.lineWidth = 2;
      context.stroke();
      context.restore();
      drawCross(context, to, '#19c3e6', radius + 7);
    }
    drawCentre(context, view);
    recordFrame(performance.now() - started, incremental);
  }, [
    canvasSize,
    scoreMode,
    correction,
    sighter,
    faceDefinition,
    live,
    sessionGroup,
    group,
    groupShots,
    groupOn,
    overlaySet,
    displayTrace,
    shots,
    scopedShots,
    target,
    shown.zoom,
    shown.pan.x,
    shown.pan.y,
    showGhost,
    recorded,
    playhead,
    trace,
    display,
    interpolated,
    brushed,
    traceOverlays,
    revision,
  ]);

  /** Pointer position in nominal target millimetres. */
  function toTarget(
    event: React.PointerEvent<HTMLCanvasElement> | React.MouseEvent<HTMLCanvasElement>,
  ): AimPoint {
    const bounds = event.currentTarget.getBoundingClientRect();
    const { centerX, centerY, scale } = geometry.current;
    const x = ((event.clientX - bounds.left) * LOGICAL_SIZE) / bounds.width;
    const y = ((event.clientY - bounds.top) * LOGICAL_SIZE) / bounds.height;
    return { x_mm: (x - centerX) / scale, y_mm: -(y - centerY) / scale };
  }
  const interpolatedCount = displayTrace?.segments.interpolatedCount ?? 0;
  return (
    <div className="target-view">
      <div className="target-tools target-tools-top" aria-label={t('target.targetViewControls')}>
        {(shows('display.color_mode') || shows('display.trace_color_preset')) && (
          <label className="tool-select">
            {t('target.traceColors')}
            <select
              data-setting-key="display.color_mode display.trace_color_preset"
              aria-label={t('target.traceColors')}
              value={colorChoice}
              onChange={(event) => {
                const value = event.target.value;
                if (value === 'oosst' || value === 'custom') {
                  setPalette(value);
                  // A new custom preset starts from the OOSST default intervals.
                  const seed =
                    value === 'custom' && !display.trace_colors
                      ? (JSON.parse(
                          preset_trace_colors_json(
                            Math.round((trace?.control_us ?? controlDefaultUs) / 1000),
                          ),
                        ) as DisplayPreferences['trace_colors'])
                      : display.trace_colors;
                  setDisplay({ color_mode: 'time', trace_colors: seed });
                } else setDisplay({ color_mode: value as DisplayPreferences['color_mode'] });
              }}
            >
              <option value="oosst">{t('target.timeOosst')}</option>
              <option value="custom">{t('target.traceColorsCustom')}</option>
              <option value="speed">{t('target.movementSpeed')}</option>
              <option value="score">{t('target.scoreZone')}</option>
              <option value="group">{t('target.distanceGroupCenter')}</option>
            </select>
          </label>
        )}
        {shows('display.show_shots') && (
          <label className="tool-select">
            {t('target.shots')}
            <select
              data-setting-key="display.show_shots"
              aria-label={t('target.showShots')}
              value={display.shot_scope}
              onChange={(event) =>
                setDisplay({ shot_scope: event.target.value as DisplayPreferences['shot_scope'] })
              }
            >
              <option value="none">{t('target.none')}</option>
              <option value="last">{t('target.lastShot')}</option>
              <option value="series">{t('target.series')}</option>
              <option value="session">{t('target.allShots')}</option>
              <option value="selected">{t('target.selectedShot')}</option>
            </select>
          </label>
        )}
        {display.shot_scope === 'series' && (
          <select
            aria-label={t('target.series')}
            value={series}
            onChange={(event) => setSeries(Number(event.target.value))}
          >
            <option value="0">{t('target.currentSeries')}</option>
            {statistics.series.map((item) => (
              <option key={item.number} value={item.number}>
                {seriesTitle(item)}
              </option>
            ))}
          </select>
        )}
        {display.shot_scope === 'selected' && (
          <select
            aria-label={t('target.selectedShot')}
            value={selectedNumber}
            onChange={(event) => setPickedShot(Number(event.target.value))}
          >
            {shots.map((shot) => (
              <option key={shot.number} value={shot.number}>
                {t('target.shot', { shotLabel: shotLabel(shot, false) })}
              </option>
            ))}
          </select>
        )}
        {shows('display.ghost_previous') && (
          <label title={t('target.previousTrace30Opacity')}>
            <input
              type="checkbox"
              data-setting-key="display.ghost_previous"
              checked={showGhost}
              onChange={(event) => setShowGhost(event.target.checked)}
            />
            {t('target.ghostTrace')}
          </label>
        )}
        {shows('live.auto_replay.enabled') && (
          <label title={t('target.replayTraceAfterFollow')}>
            <input
              type="checkbox"
              data-setting-key="live.auto_replay.enabled"
              checked={autoReplay}
              onChange={(event) => setAutoReplay(event.target.checked)}
            />
            {t('target.autoReplay')}
          </label>
        )}
        {shows('display.show_aap') && (
          <label title={t('target.averageAimingPointControl')}>
            <input
              type="checkbox"
              checked={display.show_aap}
              data-setting-key="display.show_aap"
              onChange={(event) => setDisplay({ show_aap: event.target.checked })}
            />
            {t('target.aap')}
          </label>
        )}
        <label title={t('target.sessionMeanPointImpact')}>
          <input
            type="checkbox"
            checked={display.show_mpi}
            onChange={(event) => setDisplay({ show_mpi: event.target.checked })}
          />
          {t('target.mpi')}
        </label>
        <label title={t('target.groupOverlayShownShots')}>
          <input type="checkbox" checked={groupOn} onChange={(event) => setGroupOn(event.target.checked)} />
          {t('target.group')}
        </label>
        <details
          className="display-options"
          onToggle={(event) => {
            // Keep the panel inside the viewport when the toolbar wraps.
            const summary = event.currentTarget.querySelector('summary')?.getBoundingClientRect();
            const panel = event.currentTarget.querySelector<HTMLElement>('.display-options-grid');
            if (!summary || !panel) return;
            const width = Math.min(640, window.innerWidth - 24);
            panel.style.position = 'fixed';
            panel.style.width = `${width}px`;
            panel.style.top = `${summary.bottom + 6}px`;
            panel.style.right = 'auto';
            panel.style.left = `${Math.max(12, Math.min(summary.right - width, window.innerWidth - width - 12))}px`;
            panel.style.maxHeight = `${Math.max(160, window.innerHeight - summary.bottom - 18)}px`;
          }}
        >
          <summary>{t('target.displayOptions')}</summary>
          <div className="display-options-grid">
            <div className="display-options-mode">
              <UiModeSwitch />
              <AdvancedChangedNotice />
            </div>
            {shows('display.trace_line_width_px') && (
              <label>
                {t('target.traceLineWidth')}
                <input
                  aria-label={t('target.traceLineWidth')}
                  data-setting-key="display.trace_line_width_px"
                  type="range"
                  min={lineWidthBounds.min}
                  max={lineWidthBounds.max}
                  step="0.1"
                  value={display.line_width}
                  onChange={(event) => setDisplay({ line_width: Number(event.target.value) })}
                />
                <output>{t('unit.pxValue', { value: display.line_width.toFixed(1) })}</output>
              </label>
            )}
            {shows('display.max_trace_s') && (
              <label title={t('target.olderPartsTraceDropped')}>
                {t('target.maxTraceLengthS')}
                <DraftNumber
                  aria-label={t('target.maxTraceLengthS')}
                  min={maxTraceBounds.min}
                  max={maxTraceBounds.max}
                  step="0.5"
                  value={display.max_trace_s}
                  data-setting-key="display.max_trace_s"
                  live
                  onCommit={(value) => setDisplay({ max_trace_s: value })}
                />
                <output>
                  {display.max_trace_s > 0
                    ? t('target.lastSeconds', { max_trace_s: display.max_trace_s })
                    : t('target.wholeTrace')}
                </output>
              </label>
            )}
            {shows('display.show_interpolated') && (
              <label title={t('target.segmentsOverMissingSamples')}>
                {t('target.interpolatedPieces')}
                <select
                  aria-label={t('target.interpolatedPieces')}
                  data-setting-key="display.show_interpolated"
                  value={interpolated}
                  onChange={(event) => setInterpolated(event.target.value as InterpolatedStyle)}
                >
                  <option value="dashed">{t('target.dashed')}</option>
                  <option value="solid">{t('target.solid')}</option>
                  <option value="hidden">{t('target.hidden')}</option>
                </select>
              </label>
            )}
            {shows('live.auto_replay.pause_ms') && (
              <label>
                {t('target.autoReplayPauseMs')}
                <DraftNumber
                  aria-label={t('target.autoReplayPauseMs')}
                  data-setting-key="live.auto_replay.pause_ms"
                  min={pauseBounds.min}
                  max={pauseBounds.max}
                  step="100"
                  value={autoPauseMs}
                  live
                  onCommit={setAutoPauseMs}
                />
              </label>
            )}
            {shows('live.auto_replay.speed_pct') && (
              <label>
                {t('target.autoReplayRate')}
                <DraftNumber
                  aria-label={t('target.autoReplayRate')}
                  data-setting-key="live.auto_replay.speed_pct"
                  min={speedPctBounds.min}
                  max={speedPctBounds.max}
                  step="10"
                  value={autoSpeedPct}
                  live
                  onCommit={setAutoSpeedPct}
                />
              </label>
            )}
            {shows('display.group_overlay') && (
              <fieldset className="overlay-choices">
                <legend>{t('target.groupOverlay')}</legend>
                {OVERLAYS.map((overlay) => (
                  <label key={overlay}>
                    <input
                      type="checkbox"
                      data-setting-key="display.group_overlay"
                      checked={overlaySet.has(overlay)}
                      onChange={(event) =>
                        setOverlays(
                          event.target.checked
                            ? [...overlays, overlay]
                            : overlays.filter((item) => item !== overlay),
                        )
                      }
                    />
                    {OVERLAY_LABELS[overlay]}
                  </label>
                ))}
              </fieldset>
            )}
            {shows('display.fade_colors') && (
              <label>
                <input
                  type="checkbox"
                  checked={display.fade_colors}
                  data-setting-key="display.fade_colors"
                  onChange={(event) => setDisplay({ fade_colors: event.target.checked })}
                />
                {t('target.fadeBetweenColors')}
              </label>
            )}
            {shows('display.palette') && (
              <label title={t('target.paletteTitle')}>
                {t('target.palette')}
                <select
                  aria-label={t('target.palette')}
                  data-setting-key="display.palette"
                  value={display.palette}
                  onChange={(event) =>
                    setDisplay({ palette: event.target.value as DisplayPreferences['palette'] })
                  }
                >
                  <option value="default">{t('target.paletteDefault')}</option>
                  <option value="cvd_safe">{t('target.paletteCvd')}</option>
                </select>
              </label>
            )}
            {shows('display.smoothing') && (
              <label title={t('target.smoothingTitle')}>
                <input
                  type="checkbox"
                  data-setting-key="display.smoothing"
                  checked={display.smoothing === 'one_euro'}
                  onChange={(event) => setDisplay({ smoothing: event.target.checked ? 'one_euro' : 'off' })}
                />
                {t('target.smoothing')}
              </label>
            )}
            {shows('display.on_target_glow') && (
              <label title={t('target.glowTitle')}>
                <input
                  type="checkbox"
                  data-setting-key="display.on_target_glow"
                  checked={display.on_target_glow}
                  onChange={(event) => setDisplay({ on_target_glow: event.target.checked })}
                />
                {t('target.glow')}
              </label>
            )}
            {shows('display.shot_marker') && (
              <label title={t('target.shotMarkerTitle')}>
                {t('target.shotMarker')}
                <select
                  data-setting-key="display.shot_marker"
                  value={display.shot_marker}
                  onChange={(event) =>
                    setDisplay({
                      shot_marker: event.target.value === 'fixed_px' ? 'fixed_px' : 'true_calibre',
                    })
                  }
                >
                  <option value="true_calibre">{t('target.shotMarkerCalibre')}</option>
                  <option value="fixed_px">{t('target.shotMarkerFixed')}</option>
                </select>
              </label>
            )}
            {shows('display.trace_heading_ms') && (
              <label title={t('target.traceHeadingTitle')}>
                {t('target.traceHeading')}
                <DraftNumber
                  className="numeric-control"
                  data-setting-key="display.trace_heading_ms"
                  min={headingBounds.min}
                  max={headingBounds.max}
                  step={10}
                  value={display.trace_heading_ms}
                  live
                  onCommit={(value) => setDisplay({ trace_heading_ms: Math.round(value) })}
                />
              </label>
            )}
            {shows('display.trace_colors') &&
              display.color_mode === 'time' &&
              palette === 'custom' &&
              display.trace_colors && (
                <TraceColorEditor
                  value={display.trace_colors}
                  cvd={display.palette === 'cvd_safe'}
                  onChange={(next) => setDisplay({ trace_colors: next })}
                />
              )}
            {shows('display.smooth_zoom') && (
              <label title={t('target.smoothZoomTitle')}>
                <input
                  type="checkbox"
                  data-setting-key="display.smooth_zoom"
                  checked={smoothZoom}
                  onChange={(event) => setSmoothZoom(event.target.checked)}
                />
                {t('target.smoothZoom')}
              </label>
            )}
            {shows('display.speed_scale') && display.color_mode === 'speed' && (
              <label>
                {t('target.speedScale')}
                <select
                  aria-label={t('target.speedScale')}
                  value={display.speed_scale}
                  data-setting-key="display.speed_scale"
                  onChange={(event) =>
                    setDisplay({ speed_scale: event.target.value as DisplayPreferences['speed_scale'] })
                  }
                >
                  <option value="auto">{t('target.autoFastestTrace')}</option>
                  <option value="fixed">{t('target.fixedMaximum')}</option>
                </select>
              </label>
            )}
            {shows('display.speed_max_rings_per_s') &&
              display.color_mode === 'speed' &&
              display.speed_scale === 'fixed' && (
                <label>
                  {t('target.speedColorMaximumRings')}
                  <DraftNumber
                    aria-label={t('target.speedColorMaximumRings')}
                    data-setting-key="display.speed_max_rings_per_s"
                    min={speedBounds.min}
                    max={speedBounds.max}
                    step="0.5"
                    value={display.speed_max_rings_s}
                    live
                    onCommit={(value) => setDisplay({ speed_max_rings_s: value })}
                  />
                </label>
              )}
            {shows('display.show_scores') && (
              <label>
                <input
                  type="checkbox"
                  checked={display.show_scores}
                  data-setting-key="display.show_scores"
                  onChange={(event) => setDisplay({ show_scores: event.target.checked })}
                />
                {t('target.showScoresTarget')}
              </label>
            )}
            {shows('display.show_rings') && (
              <label>
                <input
                  type="checkbox"
                  checked={display.show_rings}
                  data-setting-key="display.show_rings"
                  onChange={(event) => setDisplay({ show_rings: event.target.checked })}
                />
                {t('target.showScoringRings')}
              </label>
            )}
            {shows('display.show_inner_ten') && (
              <label>
                <input
                  type="checkbox"
                  checked={display.show_inner_ten}
                  data-setting-key="display.show_inner_ten"
                  onChange={(event) => setDisplay({ show_inner_ten: event.target.checked })}
                />
                {t('target.showInnerTen')}
              </label>
            )}
            {shows('display.show_ring_numbers') && (
              <label>
                <input
                  type="checkbox"
                  checked={display.show_ring_numbers}
                  data-setting-key="display.show_ring_numbers"
                  onChange={(event) => setDisplay({ show_ring_numbers: event.target.checked })}
                />
                {t('target.showRingNumbers')}
              </label>
            )}
            {shows('display.paper_color') && (
              <label>
                {t('target.canvasPaperColor')}
                <input
                  aria-label={t('target.canvasPaperColor')}
                  type="color"
                  value={display.paper_color}
                  data-setting-key="display.paper_color"
                  onChange={(event) => setDisplay({ paper_color: event.target.value })}
                />
              </label>
            )}
            {shows('display.paper_color') && (
              <div className="paper-swatches" role="group" aria-label={t('target.paperColorPresets')}>
                {[
                  [t('target.neutral'), '#edece5'],
                  [t('target.warmCard'), '#f4e7b5'],
                  [t('target.yellowCard'), '#eed68c'],
                  [t('target.white'), '#ffffff'],
                ].map(([label, color]) => (
                  <button
                    key={color}
                    type="button"
                    title={label}
                    aria-label={t('target.paperLabel', { label })}
                    aria-pressed={display.paper_color === color}
                    style={{ backgroundColor: color }}
                    onClick={() => setDisplay({ paper_color: color })}
                  />
                ))}
              </div>
            )}
          </div>
        </details>
      </div>
      <div className="legend trace-legend" aria-label={t('target.traceColorLegend')}>
        {legendTrace?.gradient ? (
          <GradientBar gradient={legendTrace.gradient} />
        ) : (
          legendTrace?.legend.map((entry) => (
            <span key={entry.label}>
              <i style={{ backgroundColor: entry.color }} />
              {entry.label}
            </span>
          ))
        )}
        <span className="target-trace-status" role="status" aria-label={t('target.traceState')}>
          {recorded
            ? trace
              ? t('target.recordedTrace')
              : t('target.shotGroup')
            : trace?.phase === 'outside_dwell'
              ? t('target.outsideCanvas', {
                  elapsed: (trace.outside_elapsed_us / 1_000_000).toFixed(1),
                  required: (trace.outside_required_us / 1_000_000).toFixed(1),
                })
              : trace?.phase === 'waiting_for_exit'
                ? t('target.waitingCanvasExit')
                : trace?.phase === 'waiting_for_return'
                  ? t('target.waitingReturn')
                  : trace?.finished
                    ? t('target.traceHeld')
                    : t('target.liveTrace')}
        </span>
      </div>
      <div className="target-stage" aria-label={t('target.liveTargetAimTrace')}>
        <canvas
          ref={canvasRef}
          className={correction ? 'target-canvas correcting' : 'target-canvas'}
          aria-label={t(sighter ? 'target.targetLiveAimingTraceSighter' : 'target.targetLiveAimingTrace')}
          data-sighter={sighter}
          onDoubleClick={
            correction
              ? undefined
              : (event) => {
                  // A double tap resets the zoom (FR-UI-007): ignore the double click of a touch.
                  if (lastPointerType.current === 'touch') return;
                  // FR-PAR-003: double-click a ring zooms to it; the background resets.
                  const point = toTarget(event);
                  const ring = target ? ringAt(target, Math.hypot(point.x_mm, point.y_mm)) : null;
                  if (ring === null) fitTarget();
                  else zoomToRing(ring);
                }
          }
          onPointerDown={(event) => {
            lastPointerType.current = event.pointerType;
            // Shift + drag with a mouse or a pen draws a rubber band (FR-PAR-003).
            if (
              !correction &&
              event.shiftKey &&
              event.pointerType !== 'touch' &&
              event.button === 0 &&
              pointers.current.size === 0
            ) {
              const bounds = event.currentTarget.getBoundingClientRect();
              bandStart.current = {
                id: event.pointerId,
                x: event.clientX - bounds.left,
                y: event.clientY - bounds.top,
              };
              event.currentTarget.setPointerCapture(event.pointerId);
              return;
            }
            // A tap has one touch pointer only. A second pointer starts a pinch.
            tapStart.current =
              event.pointerType === 'touch' && pointers.current.size === 0
                ? { id: event.pointerId, t_ms: event.timeStamp, x: event.clientX, y: event.clientY }
                : null;
            pointers.current.set(event.pointerId, { x: event.clientX, y: event.clientY });
            event.currentTarget.setPointerCapture(event.pointerId);
            correcting.current = Boolean(correction) && pointers.current.size === 1;
            if (correcting.current) correction?.onPoint(toTarget(event));
          }}
          onPointerMove={(event) => {
            const start = bandStart.current;
            if (start?.id === event.pointerId) {
              const canvas = event.currentTarget;
              const bounds = canvas.getBoundingClientRect();
              const x = event.clientX - bounds.left;
              const y = event.clientY - bounds.top;
              setBand({
                left: canvas.offsetLeft + Math.min(start.x, x),
                top: canvas.offsetTop + Math.min(start.y, y),
                width: Math.abs(x - start.x),
                height: Math.abs(y - start.y),
              });
              return;
            }
            const previous = pointers.current.get(event.pointerId);
            if (!previous) return;
            const tap = tapStart.current;
            if (
              tap?.id === event.pointerId &&
              Math.hypot(event.clientX - tap.x, event.clientY - tap.y) > TAP_SLOP_PX
            )
              tapStart.current = null;
            if (correcting.current && pointers.current.size === 1) {
              correction?.onPoint(toTarget(event));
              return;
            }
            correcting.current = false;
            const bounds = event.currentTarget.getBoundingClientRect();
            const other = [...pointers.current.entries()].find(([id]) => id !== event.pointerId)?.[1];
            if (other) {
              // Pinch (FR-UI-007): zoom about the midpoint, and pan with the midpoint.
              const step = pinchStep(
                toLogical(bounds, previous.x, previous.y),
                toLogical(bounds, event.clientX, event.clientY),
                toLogical(bounds, other.x, other.y),
              );
              if (step) changeZoom(zoomRef.current * step.ratio, step.from, step.to, true);
            } else {
              jump.current = true;
              setPan((pan) => ({
                x: pan.x + ((event.clientX - previous.x) * LOGICAL_SIZE) / bounds.width,
                y: pan.y + ((event.clientY - previous.y) * LOGICAL_SIZE) / bounds.height,
              }));
            }
            pointers.current.set(event.pointerId, { x: event.clientX, y: event.clientY });
          }}
          onPointerUp={(event) => {
            const band = bandStart.current;
            if (band?.id === event.pointerId) {
              bandStart.current = null;
              setBand(null);
              event.currentTarget.releasePointerCapture(event.pointerId);
              const bounds = event.currentTarget.getBoundingClientRect();
              zoomToBand(bounds, band, { x: event.clientX - bounds.left, y: event.clientY - bounds.top });
              return;
            }
            correcting.current = false;
            pointers.current.delete(event.pointerId);
            event.currentTarget.releasePointerCapture(event.pointerId);
            // A double tap resets the zoom and the pan (FR-UI-007).
            const start = tapStart.current;
            tapStart.current = null;
            if (start?.id !== event.pointerId || correction) return;
            // A long press is not a tap.
            if (event.timeStamp - start.t_ms > DOUBLE_TAP_MS) {
              lastTap.current = null;
              return;
            }
            const tap = { t_ms: event.timeStamp, x: event.clientX, y: event.clientY };
            if (isDoubleTap(lastTap.current, tap)) {
              lastTap.current = null;
              fitTarget();
            } else lastTap.current = tap;
          }}
          onPointerCancel={(event) => {
            if (bandStart.current?.id === event.pointerId) {
              bandStart.current = null;
              setBand(null);
            }
            pointers.current.delete(event.pointerId);
            tapStart.current = null;
          }}
          data-target-id={target?.id ?? ''}
          data-trace-points={trace?.points ?? 0}
          data-overlay-traces={traceOverlays?.length ?? 0}
          data-brush-segments={brushed?.length ?? 0}
          data-trace-first-us={trace?.first_t_us ?? ''}
          data-trace-last-us={trace?.last_t_us ?? ''}
          data-trace-shot-us={trace?.shot_t_us ?? ''}
          data-trace-phase={trace?.phase ?? 'idle'}
          data-ghost-points={
            showGhost
              ? recorded && playhead !== null
                ? (trace?.points ?? 0)
                : (trace?.ghost_points ?? 0)
              : 0
          }
          data-visible-shots={
            playhead === null
              ? scopedShots.length
              : scopedShots.filter((shot) => shot.t_us <= playhead).length
          }
          data-shot-numbers={scopedShots.map((shot) => shot.number).join(',')}
          data-line-width={display.line_width}
          data-show-scores={display.show_scores}
          data-show-rings={display.show_rings}
          data-show-inner-ten={display.show_inner_ten}
          data-show-ring-numbers={display.show_ring_numbers}
          data-paper-color={display.paper_color}
          data-color-mode={display.color_mode}
          data-max-trace-s={display.max_trace_s}
          data-correction-x={correction?.point.x_mm ?? ''}
          data-correction-y={correction?.point.y_mm ?? ''}
          data-aap-x={live?.aap_x_mm ?? ''}
          data-aap-y={live?.aap_y_mm ?? ''}
          data-fade-colors={display.fade_colors}
          data-palette={display.palette}
          data-smoothing={display.smoothing}
          data-shot-marker={display.shot_marker}
          data-trace-heading-ms={display.trace_heading_ms}
          data-on-target={displayTrace?.on_target ?? false}
          data-shot-scope={display.shot_scope}
          data-outside-required-us={trace?.outside_required_us ?? 0}
          data-outside-elapsed-us={trace?.outside_elapsed_us ?? 0}
          data-replay-us={playhead ?? ''}
          data-replay-active={playing}
          data-replay-auto={autoPlaying}
          data-replay-speed={playSpeed}
          data-replay-loop={loopActive}
          data-zoom={Number(zoom.toFixed(4))}
          data-zoom-shown={Number(shown.zoom.toFixed(4))}
          data-zoom-mode={manual ? 'manual' : fitMode}
          data-pan-x={pan.x}
          data-pan-y={pan.y}
          data-group-shots={groupShots.map((shot) => shot.number).join(',')}
          data-group-overlay={groupOn ? [...overlays].sort().join(',') : ''}
          data-interpolated-segments={interpolatedCount}
          data-interpolated-style={interpolated}
          data-trace-colors={displayTrace?.segments.usedColors.join(',') ?? ''}
        />
        {band && (
          <div
            className="rubber-band"
            aria-hidden="true"
            style={{ left: band.left, top: band.top, width: band.width, height: band.height }}
          />
        )}
        <div className="target-axis target-axis-x">{t('target.nominalXMm')}</div>
        <div className="target-axis target-axis-y">{t('target.nominalYMm')}</div>
      </div>
      <div className="target-tools target-tools-bottom" aria-label={t('target.replayZoomControls')}>
        <ReplayTransport
          canReplay={canReplay}
          playing={playing}
          playhead={playhead}
          first={first}
          last={last}
          shotUs={shotUs}
          speed={speed}
          loop={loop}
          loopWindow={loopWindow}
          loopWindowShown={shows('live.replay_loop.before_ms') || shows('live.replay_loop.after_ms')}
          onPlayPause={togglePlay}
          onShowComplete={() => stopAt(null)}
          onSeek={seek}
          onStepSample={stepSample}
          onStepTime={(delta) => seek((playhead ?? last) + delta)}
          onJumpShot={() => shotUs !== null && seek(shotUs)}
          onSpeed={setSpeed}
          onLoop={setLoop}
          onLoopWindow={setLoopWindow}
        />
        {replayNavigation}
        <span className="tool-spacer" />
        {shows('display.zoom') && (
          <select
            aria-label={t('target.zoomMode')}
            data-setting-key="display.zoom"
            value={manual ? 'manual' : fitMode}
            onChange={(event) => chooseFit(event.target.value as FitMode)}
          >
            {manual && (
              <option value="manual" disabled>
                {t('target.zoomManual', { percent: Math.round(zoom * 100) })}
              </option>
            )}
            {FIT_MODES.map((mode) => (
              <option key={mode} value={mode}>
                {FIT_LABELS[mode]}
              </option>
            ))}
          </select>
        )}
        <button
          className="button button-secondary icon-button"
          title={t('target.zoomOut')}
          aria-label={t('target.zoomOut')}
          disabled={zoom <= ZOOM_MIN}
          onClick={() => changeZoom(zoomRef.current / 1.25)}
        >
          <ZoomOut size={15} />
        </button>
        <input
          aria-label={t('target.targetZoom')}
          className="target-zoom"
          type="range"
          min={ZOOM_MIN}
          max={ZOOM_MAX}
          step="0.25"
          value={zoom}
          onChange={(event) => changeZoom(Number(event.target.value), undefined, undefined, true)}
        />
        <output>{Math.round(zoom * 100)}%</output>
        <button
          className="button button-secondary icon-button"
          title={t('target.zoom')}
          aria-label={t('target.zoom')}
          disabled={zoom >= ZOOM_MAX}
          onClick={() => changeZoom(zoomRef.current * 1.25)}
        >
          <ZoomIn size={15} />
        </button>
        <button
          className="button button-secondary icon-button"
          title={t('target.fitTarget')}
          aria-label={t('target.fitTarget')}
          onClick={fitTarget}
        >
          <Maximize size={15} />
        </button>
      </div>
    </div>
  );
}
