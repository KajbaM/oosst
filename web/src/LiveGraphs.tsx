import { useEffect, useRef } from 'react';
import uPlot from 'uplot';
import 'uplot/dist/uPlot.min.css';
import type { RingReference } from './coach/ringReference';
import { t } from './i18n';
import type { LiveGraphPoint } from './types';
import { canvasColor, chartColors, useTheme } from './theme';
import { useLatest } from './useLatest';

interface Props {
  points: LiveGraphPoint[];
  /** The series is relative to a shot (0 = shot) rather than to now. */
  atShot: boolean;
  controlMs: number;
  /** Ring reference lines of the distance graph (FR-COACH-004). */
  references?: RingReference[];
}

const HEIGHT = 112;

interface Overlay {
  atShot: boolean;
  controlMs: number;
}

function series(points: LiveGraphPoint[]): uPlot.AlignedData {
  const x: number[] = [];
  const distance: (number | null)[] = [];
  const speed: (number | null)[] = [];
  for (const [index, point] of points.entries()) {
    if (index > 0 && point.break_before) {
      x.push(point.relative_s);
      distance.push(null);
      speed.push(null);
    }
    x.push(point.relative_s);
    distance.push(point.distance_mm);
    speed.push(point.speed_mm_s);
  }
  return [x, distance, speed];
}

/** Draws each reference distance as a dashed horizontal line. */
function drawReferences(plot: uPlot, references: RingReference[]) {
  const context = plot.ctx;
  context.save();
  context.strokeStyle = chartColors().axis;
  context.globalAlpha = 0.55;
  context.lineWidth = 1;
  context.setLineDash([2, 4]);
  for (const reference of references) {
    const y = plot.valToPos(reference.distance_mm, 'y', true);
    if (y < plot.bbox.top || y > plot.bbox.top + plot.bbox.height) continue;
    context.beginPath();
    context.moveTo(plot.bbox.left, y);
    context.lineTo(plot.bbox.left + plot.bbox.width, y);
    context.stroke();
  }
  context.restore();
}

function makePlot(
  host: HTMLDivElement,
  label: string,
  unit: string,
  color: string,
  index: 1 | 2,
  overlay: { current: Overlay },
  data: uPlot.AlignedData,
  references: RingReference[] = [],
) {
  // The plots start again on a change of the theme, so one read is enough.
  const windowColor = canvasColor('var(--chart-window)');
  const shotColor = canvasColor('var(--chart-shot)');
  const top = Math.max(0, ...references.map((reference) => reference.distance_mm));
  // The distance scale holds the reference lines (FR-COACH-004).
  const scales: uPlot.Scales = references.length
    ? {
        x: { time: false },
        y: {
          range: (_plot, min, max) => {
            const [low, high] = uPlot.rangeNum(min ?? 0, max ?? 0, 0.1, true);
            return [Math.min(low ?? 0, 0), Math.max(high ?? 0, top * 1.1)];
          },
        },
      }
    : { x: { time: false } };
  return new uPlot(
    {
      width: Math.max(200, host.clientWidth),
      height: HEIGHT,
      scales,
      legend: { show: false },
      cursor: { sync: { key: 'oosst-live-graphs' }, drag: { x: false, y: false } },
      // The right side holds half of the last time label.
      padding: [6, 14, 0, 0],
      axes: [
        {
          stroke: chartColors().axis,
          grid: { show: false },
          // The ticks (4), the gap (4) and the 11 px text fit in the size.
          ticks: { size: 4 },
          gap: 4,
          size: 22,
          font: '11px ui-monospace, monospace',
          values: (_plot, values, _axis, _space, increment) =>
            values.map((value) =>
              value.toFixed(Math.max(0, Math.min(3, -Math.floor(Math.log10(increment))))),
            ),
        },
        {
          label: `${label} (${unit})`,
          labelSize: 14,
          labelFont: '11px sans-serif',
          stroke: chartColors().axis,
          size: 40,
          font: '11px ui-monospace, monospace',
          grid: { stroke: chartColors().gridFaint, width: 1 },
        },
      ],
      series: [
        {},
        {
          label,
          stroke: canvasColor(color),
          width: 1.5,
          spanGaps: false,
          points: { show: false },
          show: index === 1,
        },
        {
          label,
          stroke: canvasColor(color),
          width: 1.5,
          spanGaps: false,
          points: { show: false },
          show: index === 2,
        },
      ],
      hooks: {
        drawClear: [
          (plot) => {
            // Shade the control window W[-C, 0] (yellow, like the trace).
            const context = plot.ctx;
            const left = plot.valToPos(-overlay.current.controlMs / 1000, 'x', true);
            const right = plot.valToPos(0, 'x', true);
            const from = Math.max(plot.bbox.left, left);
            const to = Math.min(plot.bbox.left + plot.bbox.width, right);
            if (to <= from) return;
            context.save();
            context.fillStyle = windowColor;
            context.fillRect(from, plot.bbox.top, to - from, plot.bbox.height);
            context.restore();
          },
        ],
        draw: [
          (plot) => {
            if (references.length) drawReferences(plot, references);
            if (!overlay.current.atShot) return;
            const x = plot.valToPos(0, 'x', true);
            if (x < plot.bbox.left || x > plot.bbox.left + plot.bbox.width) return;
            const context = plot.ctx;
            context.save();
            context.strokeStyle = shotColor;
            context.lineWidth = 1.5;
            context.setLineDash([4, 3]);
            context.beginPath();
            context.moveTo(x, plot.bbox.top);
            context.lineTo(x, plot.bbox.top + plot.bbox.height);
            context.stroke();
            context.restore();
          },
        ],
      },
    },
    data,
    host,
  );
}

/**
 * Real-time distance-from-center and speed of the current (or last) trace.
 * The plots are created once and fed with `setData`, so they can follow the
 * live trace every frame.
 */
export default function LiveGraphs({ points, atShot, controlMs, references = [] }: Props) {
  const distanceHost = useRef<HTMLDivElement>(null);
  const speedHost = useRef<HTMLDivElement>(null);
  const plots = useRef<uPlot[]>([]);
  const overlay = useLatest<Overlay>({ atShot, controlMs });
  const latest = useLatest(points);
  // A change of the reference lines makes the plots again.
  const referenceKey = JSON.stringify(references);

  const [theme] = useTheme();
  useEffect(() => {
    if (!distanceHost.current || !speedHost.current) return;
    const lines = JSON.parse(referenceKey) as RingReference[];
    const data = series(latest.current);
    plots.current = [
      makePlot(distanceHost.current, t('live.distance'), 'mm', 'var(--series-teal)', 1, overlay, data, lines),
      makePlot(speedHost.current, t('live.speed'), 'mm/s', 'var(--series-blue)', 2, overlay, data),
    ];
    const hosts = [distanceHost.current, speedHost.current];
    const observer = new ResizeObserver(() => {
      plots.current.forEach((plot, index) =>
        plot.setSize({ width: Math.max(200, hosts[index].clientWidth), height: HEIGHT }),
      );
    });
    hosts.forEach((host) => observer.observe(host));
    return () => {
      observer.disconnect();
      plots.current.forEach((plot) => plot.destroy());
      plots.current = [];
    };
  }, [referenceKey, theme, latest, overlay]);

  useEffect(() => {
    const data = series(points);
    for (const plot of plots.current) plot.setData(data);
  }, [points, atShot, controlMs]);

  return (
    <section
      className="live-graphs"
      aria-label={t('live.liveDistanceSpeedGraphs')}
      data-graph-points={points.length}
    >
      <header>
        <span className="eyebrow">{atShot ? t('live.lastShot0Shot') : t('live.currentTrace0Now')}</span>
        <span className="live-graphs-key">
          <i className="key-distance" /> {t('live.distance')} <i className="key-speed" /> {t('live.speed')}{' '}
          <i className="key-window" /> {t('live.controlTime')}
        </span>
        {references.length > 0 && (
          <ul className="live-graphs-references" aria-label={t('coach.graphs.references')}>
            {references.map((reference) => (
              <li key={reference.score} data-ring={reference.score} data-distance-mm={reference.distance_mm}>
                {t('coach.graphs.reference', {
                  score: reference.score,
                  distance: reference.distance_mm.toFixed(1),
                })}
              </li>
            ))}
          </ul>
        )}
      </header>
      <div
        ref={distanceHost}
        className="live-plot"
        role="img"
        aria-label={t('live.distanceCenterOverTime')}
      />
      <div ref={speedHost} className="live-plot" role="img" aria-label={t('live.aimSpeedOverTime')} />
    </section>
  );
}
