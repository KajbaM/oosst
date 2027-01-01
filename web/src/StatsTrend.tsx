import { useEffect, useMemo, useRef, type ReactNode } from 'react';
import uPlot from 'uplot';
import { useCanvasRevision } from './canvasRestore';
import { t } from './i18n';
import { formatTenths, type ScoreMode } from './scoreMode';
import { average } from './sessionStatistics';
import { useShownTheme } from './theme';
import { useLatest } from './useLatest';
import { fixed } from './decimalText';
import { stepNumbers } from './chartNumbers';

/** One trend of the score or a metric versus the shot (FR-MET-007). */
export interface TrendData {
  window: number;
  points: { number: number; series: number; value: number; moving: number; cumulative: number }[];
  first: number | null;
  second: number | null;
  /** Score values are tenths, in this score mode; metric values are shown as they are. */
  score: ScoreMode | null;
  label: string;
}

export default function StatsTrend({
  data,
  labels,
  onShot,
  picker,
}: {
  data: TrendData;
  /** The shown number of each trend point (FR-SES-006). */
  labels: string[];
  onShot?: (number: number) => void;
  picker?: ReactNode;
}) {
  const host = useRef<HTMLDivElement>(null);
  const onShotRef = useLatest(onShot);
  const { window: trendWindow, score } = data;
  // Value-equality key: the parent makes a new points array on each render,
  // for example on each frame of a History replay. A new array must not
  // build the chart again: each new chart moved the page scroll position
  // in WebKit (NFR-PORT-002).
  const pointsJson = JSON.stringify(data.points);
  const points = useMemo(() => JSON.parse(pointsJson) as TrendData['points'], [pointsJson]);
  const show = (value: number | null) => (value == null ? '--' : score ? average(value) : fixed(value, 2));
  const labelsKey = labels.join(',');
  // The chart reads the tokens of the theme when it starts.
  const theme = useShownTheme();
  const revision = useCanvasRevision();
  useEffect(() => {
    const element = host.current;
    if (!element || points.length === 0) return;
    const style = getComputedStyle(element);
    const token = (name: string) => style.getPropertyValue(name).trim();
    // The x axis is the shot position; record numbers stay the click keys.
    const numbers = points.map((point) => point.number);
    const positions = points.map((_point, index) => index + 1);
    const shown = labelsKey.split(',');
    const plot = new uPlot(
      {
        width: Math.max(220, element.clientWidth),
        height: 170,
        scales: { x: { time: false } },
        legend: { show: true },
        cursor: { drag: { x: false, y: false } },
        axes: [
          {
            stroke: token('--stats-axis'),
            grid: { show: false },
            size: 28,
            values: (_plot, values) =>
              values.map((value) => (Number.isInteger(value) ? (shown[value - 1] ?? '') : '')),
          },
          {
            stroke: token('--stats-axis'),
            grid: { stroke: token('--stats-grid'), width: 1 },
            size: 36,
            values: stepNumbers(score ? 10 : 1, score ? 1 : 0),
          },
        ],
        series: [
          {
            label: t('stats.shotHeading'),
            value: (_plot: uPlot, value: number | null) =>
              value == null ? '--' : (shown[value - 1] ?? '--'),
          },
          {
            label: data.label,
            stroke: token('--stats-score'),
            width: 0,
            points: { show: true, size: 6, fill: token('--stats-score') },
            value: (_plot: uPlot, value: number | null) =>
              value == null ? '--' : score ? formatTenths(value, score) : fixed(value, 2),
          },
          {
            label: t('stats.movingAvg', { trendWindow }),
            stroke: token('--stats-moving'),
            width: 2,
            points: { show: false },
            value: (_plot: uPlot, value: number | null) =>
              value == null ? '--' : score ? average(value) : fixed(value, 2),
          },
          {
            label: t('stats.cumulativeAvg'),
            stroke: token('--stats-cumulative'),
            width: 1.5,
            dash: [4, 4],
            points: { show: false },
            value: (_plot: uPlot, value: number | null) =>
              value == null ? '--' : score ? average(value) : fixed(value, 2),
          },
        ],
        hooks: {
          draw: [
            (plot) => {
              // Series boundaries from the core series (docs/11 §5 sequence graph).
              const context = plot.ctx;
              context.save();
              context.strokeStyle = token('--stats-grid');
              context.lineWidth = 1;
              context.setLineDash([3, 3]);
              for (let boundary = 1; boundary < points.length; boundary += 1) {
                if (points[boundary].series === points[boundary - 1].series) continue;
                const x = plot.valToPos(boundary + 0.5, 'x', true);
                context.beginPath();
                context.moveTo(x, plot.bbox.top);
                context.lineTo(x, plot.bbox.top + plot.bbox.height);
                context.stroke();
              }
              context.restore();
            },
          ],
          ready: [
            (plot) => {
              plot.over.addEventListener('click', () => {
                const index = plot.cursor.idx;
                if (index != null && numbers[index] !== undefined) onShotRef.current?.(numbers[index]);
              });
            },
          ],
        },
      },
      [
        positions,
        points.map((point) => point.value),
        points.map((point) => point.moving),
        points.map((point) => point.cumulative),
      ],
      element,
    );
    const observer = new ResizeObserver(() =>
      plot.setSize({ width: Math.max(220, element.clientWidth), height: 170 }),
    );
    observer.observe(element);
    return () => {
      observer.disconnect();
      plot.destroy();
    };
  }, [points, trendWindow, labelsKey, score, data.label, theme, revision, onShotRef]);
  return (
    <figure className="stats-trend" aria-label={t('stats.scoreTrend')} data-trend-points={points.length}>
      <figcaption>
        {t('stats.scoreTrend')}
        {picker}
        {data.first !== null && (
          <span>
            {t('stats.trendHalves', {
              first: show(data.first),
              second: show(data.second),
            })}
          </span>
        )}
      </figcaption>
      {points.length ? (
        <div ref={host} className="stats-plot" role="img" aria-label={t('stats.scoreTrendPlottedData')} />
      ) : (
        <p className="stats-empty">{t('stats.noShotsYet')}</p>
      )}
    </figure>
  );
}
