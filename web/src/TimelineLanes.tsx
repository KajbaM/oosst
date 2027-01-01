import { useCanvasRevision } from './canvasRestore';
import { useEffect, useMemo, useRef } from 'react';
import uPlot from 'uplot';
import 'uplot/dist/uPlot.min.css';
import { ArrowLeft, ArrowRight, RotateCcw, ZoomIn, ZoomOut } from 'lucide-react';
import { t } from './i18n';
import { buttonZoomCenter, fullRange, panRange, zoomRange, type Lane, type Range } from './laneData';
import { canvasColor, chartColors, useShownTheme } from './theme';
import type { Playhead } from './playhead';
import { useLatest } from './useLatest';
import { useStateOf } from './useStateOf';
import { TAP_SLOP_PX } from './zoom';
import { axisNumbers, legendNumber, stepNumbers } from './chartNumbers';

/** One zoom step of the buttons and the wheel. */
const ZOOM_STEP = 0.8;
const PAN_STEP = 0.25;
const LANE_HEIGHT = 140;
/** A drag shorter than this (px) is a click: it seeks the replay. */
const CLICK_PX = 3;

interface Callbacks {
  onZoom: (factor: number, center: number) => void;
  onBrush: (window: Range | null) => void;
  onSeek: (x: number) => void;
}

function drawOverlay(plot: uPlot, lane: Lane, brush: Range | null) {
  const context = plot.ctx;
  const { left, top, width, height } = plot.bbox;
  const ratio = devicePixelRatio || 1;
  context.save();
  context.font = `${11 * ratio}px sans-serif`;
  // The chart library leaves the alignment of its axis labels.
  context.textAlign = 'left';
  context.textBaseline = 'alphabetic';
  if (brush) {
    const from = plot.valToPos(brush[0], 'x', true);
    const to = plot.valToPos(brush[1], 'x', true);
    context.fillStyle = canvasColor('var(--chart-band)');
    context.fillRect(Math.max(left, from), top, Math.min(left + width, to) - Math.max(left, from), height);
  }
  context.strokeStyle = canvasColor('var(--chart-mark)');
  context.fillStyle = chartColors().axis;
  context.setLineDash([4 * ratio, 4 * ratio]);
  // The ring lines can be less than one text height apart. Then the next
  // label goes to the right of the label before it.
  let before: { y: number; right: number } | null = null;
  for (const reference of lane.references) {
    const y = plot.valToPos(reference.value, 'y', true);
    if (y < top || y > top + height) continue;
    context.beginPath();
    context.moveTo(left, y);
    context.lineTo(left + width, y);
    context.stroke();
    const x: number = (before && Math.abs(before.y - y) < 12 * ratio ? before.right : left) + 4 * ratio;
    context.fillText(reference.label, x, y - 3 * ratio);
    before = { y, right: x + context.measureText(reference.label).width };
  }
  for (const marker of lane.markers) {
    const x = plot.valToPos(marker.x, 'x', true);
    if (x < left || x > left + width) continue;
    context.beginPath();
    context.moveTo(x, top);
    context.lineTo(x, top + height);
    context.stroke();
    context.fillText(marker.label, x + 3 * ratio, top + 12 * ratio);
  }
  context.restore();
}

const NO_SELECTION = { left: 0, top: 0, width: 0, height: 0 };

/**
 * A drag with one finger selects a window (FR-MET-010), and a tap calls
 * `onTap` with its position (px). The chart library uses mouse events only.
 * A browser sends no mouse events for a drag with a finger, and Chromium
 * also sends none for the first tap after such a drag. The browser keeps a
 * vertical drag for the scroll of the page and cancels the pointer.
 */
function listenToFinger(plot: uPlot, onTap: (x: number) => void) {
  const { over } = plot;
  let start: { id: number; x: number } | null = null;
  const selectionTo = (event: PointerEvent, from: number) => {
    const x = event.clientX - over.getBoundingClientRect().left;
    const to = Math.max(0, Math.min(over.clientWidth, x));
    return { left: Math.min(from, to), top: 0, width: Math.abs(to - from), height: over.clientHeight };
  };
  over.addEventListener('pointerdown', (event) => {
    if (event.pointerType !== 'touch' || !event.isPrimary) return;
    start = { id: event.pointerId, x: event.clientX - over.getBoundingClientRect().left };
  });
  over.addEventListener('pointermove', (event) => {
    if (start?.id === event.pointerId) plot.setSelect(selectionTo(event, start.x), false);
  });
  over.addEventListener('pointerup', (event) => {
    if (start?.id !== event.pointerId) return;
    const { x } = start;
    const selection = selectionTo(event, x);
    const drag = selection.width > TAP_SLOP_PX;
    start = null;
    plot.setSelect(drag ? selection : NO_SELECTION, drag);
    if (!drag) onTap(x);
  });
  over.addEventListener('pointercancel', () => {
    if (start) plot.setSelect(NO_SELECTION, false);
    start = null;
  });
}

/** One lane: a uPlot instance on the shared range (FR-EXT-004). */
function LanePlot({
  lane,
  range,
  playhead,
  shotUs,
  brush,
  callbacks,
}: {
  lane: Lane;
  range: Range;
  playhead: Playhead;
  shotUs: number;
  brush: Range | null;
  callbacks: Callbacks;
}) {
  const section = useRef<HTMLElement>(null);
  const host = useRef<HTMLDivElement>(null);
  const plotRef = useRef<uPlot | null>(null);
  const live = useLatest({ brush, callbacks, range });
  const points = lane.series[0]?.x.length ?? 0;

  const theme = useShownTheme();
  const revision = useCanvasRevision();
  useEffect(() => {
    if (!host.current || !points) return;
    const data: uPlot.AlignedData = [lane.series[0].x, ...lane.series.map((series) => series.y)];
    let dragStart: number | null = null;
    // The playhead is an element above the chart. A replay moves it in each
    // frame, and the chart does not draw again (NFR-PERF-015).
    const line = document.createElement('div');
    line.className = 'lane-playhead';
    const movePlayhead = (plot: uPlot) => {
      const at = playhead.get();
      const x = at === null ? null : plot.valToPos((at - shotUs) / 1_000_000, 'x');
      line.hidden = x === null || x < 0 || x > plot.over.clientWidth;
      if (x !== null) line.style.transform = `translateX(${x}px)`;
    };
    const plot = new uPlot(
      {
        width: Math.max(240, host.current.clientWidth),
        height: LANE_HEIGHT,
        scales: { x: { time: false, auto: false, range: () => live.current.range } },
        legend: { show: lane.series.length > 1 },
        cursor: { sync: { key: 'history-lanes' }, drag: { x: true, y: false, setScale: false } },
        axes: [
          {
            stroke: chartColors().axis,
            grid: { show: false },
            values: stepNumbers(),
          },
          {
            label: lane.unit,
            stroke: chartColors().axis,
            grid: { stroke: chartColors().grid, width: 1 },
            values: axisNumbers,
            size: 52,
          },
        ],
        series: [
          { label: t('scopeGraphs.timeAxis'), value: legendNumber },
          ...lane.series.map((series) => ({
            label: series.label,
            value: legendNumber,
            stroke: canvasColor(series.color),
            width: 1.5,
            spanGaps: false,
            points: { show: false },
          })),
        ],
        hooks: {
          // Also after a zoom, a pan and a change of the size.
          draw: [(plot) => drawOverlay(plot, lane, live.current.brush), movePlayhead],
          setSelect: [
            (plot) => {
              const { left, width } = plot.select;
              if (width < CLICK_PX) return;
              live.current.callbacks.onBrush([plot.posToVal(left, 'x'), plot.posToVal(left + width, 'x')]);
              plot.setSelect(NO_SELECTION, false);
            },
          ],
        },
      },
      data,
      host.current,
    );
    plotRef.current = plot;
    const over = plot.over;
    over.append(line);
    const unsubscribe = playhead.subscribe(() => movePlayhead(plot));
    const seek = (x: number) => live.current.callbacks.onSeek(plot.posToVal(x, 'x'));
    listenToFinger(plot, seek);
    const down = (event: MouseEvent) => {
      dragStart = event.button === 0 ? event.offsetX : null;
    };
    const up = (event: MouseEvent) => {
      if (dragStart !== null && Math.abs(event.offsetX - dragStart) < CLICK_PX) seek(event.offsetX);
      dragStart = null;
    };
    const wheel = (event: WheelEvent) => {
      if (!event.ctrlKey && !event.shiftKey) return;
      event.preventDefault();
      const delta = event.deltaY || event.deltaX;
      live.current.callbacks.onZoom(delta > 0 ? 1 / ZOOM_STEP : ZOOM_STEP, plot.posToVal(event.offsetX, 'x'));
    };
    over.addEventListener('mousedown', down);
    over.addEventListener('mouseup', up);
    over.addEventListener('wheel', wheel, { passive: false });
    const observer = new ResizeObserver(() => {
      if (host.current) plot.setSize({ width: Math.max(240, host.current.clientWidth), height: LANE_HEIGHT });
    });
    observer.observe(host.current);
    return () => {
      unsubscribe();
      observer.disconnect();
      over.removeEventListener('mousedown', down);
      over.removeEventListener('mouseup', up);
      over.removeEventListener('wheel', wheel);
      plotRef.current = null;
      plot.destroy();
    };
  }, [lane, points, theme, revision, live, playhead, shotUs]);

  useEffect(() => {
    plotRef.current?.setScale('x', { min: range[0], max: range[1] });
  }, [range]);
  useEffect(() => {
    plotRef.current?.redraw(false);
  }, [brush]);
  // The time of the playhead as an attribute, for the tests.
  useEffect(() => {
    const show = () => {
      const at = playhead.get();
      if (section.current)
        section.current.dataset.playhead = at === null ? '' : ((at - shotUs) / 1_000_000).toFixed(3);
    };
    show();
    return playhead.subscribe(show);
  }, [playhead, shotUs]);

  return (
    <section
      ref={section}
      className="analysis-graph timeline-lane"
      aria-label={t('lanes.lane', { label: lane.label })}
      data-lane-id={lane.id}
      data-graph-points={points}
      data-range-min={range[0].toFixed(3)}
      data-range-max={range[1].toFixed(3)}
    >
      <header>
        <h3>{lane.label}</h3>
        <span>{lane.unit}</span>
      </header>
      {points ? (
        <div
          ref={host}
          className="plot-host"
          role="img"
          aria-label={t('analysis.plottedData', { label: lane.label })}
        />
      ) : (
        <p className="history-empty">{lane.empty ?? t('analysis.noRecordedSamplesInterval')}</p>
      )}
    </section>
  );
}

/**
 * Synchronised timeline lanes (FR-REP-003, docs/13 §6.2): one shared time
 * range, the replay playhead on each lane, and a brush window.
 */
export default function TimelineLanes({
  lanes,
  playhead,
  shotUs,
  brush,
  onBrush,
  onSeek,
}: {
  lanes: Lane[];
  playhead: Playhead;
  /** The time of the shot (absolute µs): zero of the time axis. */
  shotUs: number;
  brush: Range | null;
  onBrush: (window: Range | null) => void;
  onSeek: (x: number) => void;
}) {
  const full = useMemo(() => fullRange(lanes), [lanes]);
  const [range, setRange] = useStateOf<Range>(full, full);
  const callbacks: Callbacks = {
    onZoom: (factor, center) => setRange((current) => zoomRange(current, factor, center, full)),
    onBrush,
    onSeek,
  };
  const zoom = (factor: number) =>
    setRange((current) => zoomRange(current, factor, buttonZoomCenter(current), full));
  return (
    <div className="timeline-lanes" role="group" aria-label={t('lanes.group')}>
      <div className="timeline-lanes-toolbar">
        <button
          className="button button-secondary icon-button"
          aria-label={t('lanes.zoomIn')}
          title={t('lanes.zoomIn')}
          onClick={() => zoom(ZOOM_STEP)}
        >
          <ZoomIn size={14} />
        </button>
        <button
          className="button button-secondary icon-button"
          aria-label={t('lanes.zoomOut')}
          title={t('lanes.zoomOut')}
          onClick={() => zoom(1 / ZOOM_STEP)}
        >
          <ZoomOut size={14} />
        </button>
        <button
          className="button button-secondary icon-button"
          aria-label={t('lanes.panLeft')}
          title={t('lanes.panLeft')}
          onClick={() => setRange((current) => panRange(current, -PAN_STEP, full))}
        >
          <ArrowLeft size={14} />
        </button>
        <button
          className="button button-secondary icon-button"
          aria-label={t('lanes.panRight')}
          title={t('lanes.panRight')}
          onClick={() => setRange((current) => panRange(current, PAN_STEP, full))}
        >
          <ArrowRight size={14} />
        </button>
        <button
          className="button button-secondary icon-button"
          aria-label={t('lanes.reset')}
          title={t('lanes.reset')}
          onClick={() => setRange(full)}
        >
          <RotateCcw size={14} />
        </button>
        <span className="timeline-lanes-help">{t('lanes.help')}</span>
      </div>
      {lanes.map((lane) => (
        <LanePlot
          key={lane.id}
          lane={lane}
          range={range}
          playhead={playhead}
          shotUs={shotUs}
          brush={brush}
          callbacks={callbacks}
        />
      ))}
    </div>
  );
}
