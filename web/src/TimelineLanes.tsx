import { useCanvasRevision } from './canvasRestore';
import { useEffect, useMemo, useRef, useState } from 'react';
import uPlot from 'uplot';
import 'uplot/dist/uPlot.min.css';
import { ArrowLeft, ArrowRight, RotateCcw, ZoomIn, ZoomOut } from 'lucide-react';
import { t } from './i18n';
import { fullRange, panRange, zoomRange, type Lane, type Range } from './laneData';
import { canvasColor, chartColors, useTheme } from './theme';
import { useLatest } from './useLatest';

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

interface Overlay {
  playhead: number | null;
  brush: Range | null;
}

function drawOverlay(plot: uPlot, lane: Lane, overlay: Overlay) {
  const context = plot.ctx;
  const { left, top, width, height } = plot.bbox;
  const ratio = devicePixelRatio || 1;
  context.save();
  context.font = `${11 * ratio}px sans-serif`;
  if (overlay.brush) {
    const from = plot.valToPos(overlay.brush[0], 'x', true);
    const to = plot.valToPos(overlay.brush[1], 'x', true);
    context.fillStyle = canvasColor('var(--chart-band)');
    context.fillRect(Math.max(left, from), top, Math.min(left + width, to) - Math.max(left, from), height);
  }
  context.strokeStyle = canvasColor('var(--chart-mark)');
  context.fillStyle = chartColors().axis;
  context.setLineDash([4 * ratio, 4 * ratio]);
  for (const reference of lane.references) {
    const y = plot.valToPos(reference.value, 'y', true);
    if (y < top || y > top + height) continue;
    context.beginPath();
    context.moveTo(left, y);
    context.lineTo(left + width, y);
    context.stroke();
    context.fillText(reference.label, left + 4 * ratio, y - 3 * ratio);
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
  if (overlay.playhead !== null) {
    const x = plot.valToPos(overlay.playhead, 'x', true);
    if (x >= left && x <= left + width) {
      context.setLineDash([]);
      context.strokeStyle = canvasColor('var(--chart-playhead)');
      context.lineWidth = 1.5 * ratio;
      context.beginPath();
      context.moveTo(x, top);
      context.lineTo(x, top + height);
      context.stroke();
    }
  }
  context.restore();
}

/** One lane: a uPlot instance on the shared range (FR-EXT-004). */
function LanePlot({
  lane,
  range,
  overlay,
  callbacks,
}: {
  lane: Lane;
  range: Range;
  overlay: Overlay;
  callbacks: Callbacks;
}) {
  const host = useRef<HTMLDivElement>(null);
  const plotRef = useRef<uPlot | null>(null);
  const live = useLatest({ overlay, callbacks, range });
  const points = lane.series[0]?.x.length ?? 0;

  const [theme] = useTheme();
  const revision = useCanvasRevision();
  useEffect(() => {
    if (!host.current || !points) return;
    const data: uPlot.AlignedData = [lane.series[0].x, ...lane.series.map((series) => series.y)];
    let dragStart: number | null = null;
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
            values: (_plot, values) => values.map((value) => value.toFixed(2)),
          },
          {
            label: lane.unit,
            stroke: chartColors().axis,
            grid: { stroke: chartColors().grid, width: 1 },
            size: 52,
          },
        ],
        series: [
          {},
          ...lane.series.map((series) => ({
            label: series.label,
            stroke: canvasColor(series.color),
            width: 1.5,
            spanGaps: false,
            points: { show: false },
          })),
        ],
        hooks: {
          draw: [(plot) => drawOverlay(plot, lane, live.current.overlay)],
          setSelect: [
            (plot) => {
              const { left, width } = plot.select;
              if (width < CLICK_PX) return;
              live.current.callbacks.onBrush([plot.posToVal(left, 'x'), plot.posToVal(left + width, 'x')]);
              plot.setSelect({ left: 0, top: 0, width: 0, height: 0 }, false);
            },
          ],
        },
      },
      data,
      host.current,
    );
    plotRef.current = plot;
    const over = plot.over;
    const down = (event: MouseEvent) => {
      dragStart = event.offsetX;
    };
    const up = (event: MouseEvent) => {
      if (dragStart !== null && Math.abs(event.offsetX - dragStart) < CLICK_PX)
        live.current.callbacks.onSeek(plot.posToVal(event.offsetX, 'x'));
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
      observer.disconnect();
      over.removeEventListener('mousedown', down);
      over.removeEventListener('mouseup', up);
      over.removeEventListener('wheel', wheel);
      plotRef.current = null;
      plot.destroy();
    };
  }, [lane, points, theme, revision, live]);

  useEffect(() => {
    plotRef.current?.setScale('x', { min: range[0], max: range[1] });
  }, [range]);
  useEffect(() => {
    plotRef.current?.redraw(false);
  }, [overlay.playhead, overlay.brush]);

  return (
    <section
      className="analysis-graph timeline-lane"
      aria-label={t('lanes.lane', { label: lane.label })}
      data-lane-id={lane.id}
      data-graph-points={points}
      data-range-min={range[0].toFixed(3)}
      data-range-max={range[1].toFixed(3)}
      data-playhead={overlay.playhead === null ? '' : overlay.playhead.toFixed(3)}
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
  brush,
  onBrush,
  onSeek,
}: {
  lanes: Lane[];
  /** Seconds relative to the shot, or `null`. */
  playhead: number | null;
  brush: Range | null;
  onBrush: (window: Range | null) => void;
  onSeek: (x: number) => void;
}) {
  const full = useMemo(() => fullRange(lanes), [lanes]);
  const [range, setRange] = useState<Range>(full);
  useEffect(() => setRange(full), [full]);
  const callbacks: Callbacks = {
    onZoom: (factor, center) => setRange((current) => zoomRange(current, factor, center, full)),
    onBrush,
    onSeek,
  };
  const middle = (range[0] + range[1]) / 2;
  const overlay = useMemo(() => ({ playhead, brush }), [playhead, brush]);
  return (
    <div className="timeline-lanes" role="group" aria-label={t('lanes.group')}>
      <div className="timeline-lanes-toolbar">
        <button
          className="button button-secondary icon-button"
          aria-label={t('lanes.zoomIn')}
          title={t('lanes.zoomIn')}
          onClick={() => callbacks.onZoom(ZOOM_STEP, middle)}
        >
          <ZoomIn size={14} />
        </button>
        <button
          className="button button-secondary icon-button"
          aria-label={t('lanes.zoomOut')}
          title={t('lanes.zoomOut')}
          onClick={() => callbacks.onZoom(1 / ZOOM_STEP, middle)}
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
        <LanePlot key={lane.id} lane={lane} range={range} overlay={overlay} callbacks={callbacks} />
      ))}
    </div>
  );
}
