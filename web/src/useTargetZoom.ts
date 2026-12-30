import { useEffect, useRef, useState, type RefObject } from 'react';
import { defaultAt } from './settingsSchema';
import { t } from './i18n';
import { useSmoothView } from './smoothView';
import { LOGICAL_SIZE } from './targetRenderer';
import { useSmoothZoom } from './targetSettings';
import { SEGMENT_STRIDE, TraceSegments } from './traceSegments';
import type { Target } from './types';
import { useLatest } from './useLatest';
import { useStateOf } from './useStateOf';
import { boolCodec, enumCodec, numberCodec, useViewSetting } from './viewSettings';
import {
  AUTO_WINDOW_US,
  autoZoom,
  clampZoom,
  FIT_MODES,
  fitZoom,
  panAbout,
  prefersReducedMotion,
  ringZoom,
  ZOOM_MAX,
  ZOOM_MIN,
  zoomToRect,
  type FitMode,
  type ViewPoint,
} from './zoom';

/** The names of the fit modes. */
export const FIT_LABELS: Record<FitMode, string> = {
  fit_card: t('target.fitCard'),
  fit_scoring: t('target.fitScoringArea'),
  fit_black: t('target.fitBlack'),
  fit_9: t('target.fit9Ring'),
  auto: t('target.autoFollowTrace'),
};

const fitModeCodec = enumCodec<FitMode>(FIT_MODES);

/** A client position in logical canvas units from the canvas centre. */
export function toLogical(bounds: DOMRect, clientX: number, clientY: number): ViewPoint {
  return {
    x: ((clientX - bounds.left) * LOGICAL_SIZE) / bounds.width - LOGICAL_SIZE / 2,
    y: ((clientY - bounds.top) * LOGICAL_SIZE) / bounds.height - LOGICAL_SIZE / 2,
  };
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
 * The zoom and the pan of the target view (FR-PAR-003, FR-UI-007): a fit
 * mode, or a value that the user selected.
 */
export function useTargetZoom({
  target,
  canvasRef,
  segments,
}: {
  target: Target | null;
  canvasRef: RefObject<HTMLCanvasElement | null>;
  /** The drawn trace, for the automatic zoom. */
  segments: TraceSegments | undefined;
}) {
  const [smoothZoom] = useSmoothZoom();
  const [fitMode, setFitMode] = useViewSetting(
    'live',
    'zoom_mode',
    fitModeCodec,
    defaultAt<FitMode>('display.zoom'),
  );
  const [manual, setManual] = useViewSetting('live', 'zoom_manual', boolCodec, false);
  const [storedZoom, setStoredZoom] = useViewSetting('live', 'zoom', numberCodec(ZOOM_MIN, ZOOM_MAX), 1);
  const [autoZoomValue, setAutoZoomValue] = useState<number | null>(null);
  const [pan, setPan] = useStateOf(target?.id, { x: 0, y: 0 });
  // A direct change (wheel, slider, pinch, pan) shows the new view at once.
  const jump = useRef(false);
  // Zoom: a fit mode (or auto) unless the user zoomed by hand.
  const autoActive = !manual && fitMode === 'auto';
  const autoRadius = autoActive ? traceRadius(segments ?? TraceSegments.EMPTY) : null;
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
  /** Moves the view by a distance in logical units, at once. */
  function moveView(dx: number, dy: number) {
    jump.current = true;
    setPan((pan) => ({ x: pan.x + dx, y: pan.y + dy }));
  }
  /** Multiplies the zoom by `ratio` in a pinch, at once. */
  function pinchZoom(ratio: number, from: ViewPoint, to: ViewPoint) {
    changeZoom(zoomRef.current * ratio, from, to, true);
  }
  /** One step of the zoom buttons. */
  function stepZoom(ratio: number) {
    changeZoom(zoomRef.current * ratio);
  }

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
  }, [canvasRef, latestZoom, zoomRef]);

  return {
    zoom,
    /** The zoom and the pan that the canvas shows now, also in an animation. */
    shown,
    pan,
    manual,
    fitMode,
    smoothZoom,
    changeZoom,
    stepZoom,
    pinchZoom,
    moveView,
    fitTarget,
    chooseFit,
    zoomToBand,
    zoomToRing,
  };
}

export type TargetZoom = ReturnType<typeof useTargetZoom>;
