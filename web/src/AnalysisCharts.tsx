import { useCanvasRevision } from './canvasRestore';
import { useEffect, useMemo, useRef, useState } from 'react';
import uPlot from 'uplot';
import 'uplot/dist/uPlot.min.css';
import { bucket_means_json, correlation_json, histogram_json } from '../pkg/oosst_wasm';
import { metricDefinitions, metricTitle } from './analysisPreferences';
import { chartPairs, chartValues, type MetricRows } from './chartData';
import { t, tCount } from './i18n';
import { useAppSetting } from './appSettings';
import type { Shot } from './types';
import { canvasColor, chartColors, useShownTheme } from './theme';
import { useChartChoice, useChartValue } from './chartChoices';
import {
  axisNumbers,
  barHeights,
  barRange,
  legendNumber,
  noCorrelationText,
  pValueText,
  stepNumbers,
} from './chartNumbers';
import { fixed } from './decimalText';

const CHART_KINDS = ['correlation', 'histogram', 'buckets', 'intervals'] as const;
type ChartKind = (typeof CHART_KINDS)[number];

interface Correlation {
  n: number;
  r: number | null;
  slope: number | null;
  intercept: number | null;
  p_value: number | null;
}

function answer<T>(text: string): T | null {
  const parsed = JSON.parse(text) as { ok: true; result: T } | { ok: false };
  return parsed.ok ? parsed.result : null;
}

/** The height of a chart with the titles of its axes (px). */
const PLOT_HEIGHT = 250;

/** One uPlot chart: points (scatter) or bars, with an optional line. The titles name the axes with their units. */
export function Plot({
  label,
  x,
  xTitle,
  yTitle,
  series,
  bars,
  scoreBars = false,
  xStep,
}: {
  label: string;
  x: number[];
  xTitle: string;
  yTitle: string;
  series: { label: string; values: (number | null)[]; color: string; line?: boolean; dash?: number[] }[];
  bars: boolean;
  /** The bars show scores: the axis starts at a full ring below them, not at 0. */
  scoreBars?: boolean;
  /** The smallest step of the x ticks, for example 1 for an axis of rings. */
  xStep?: number;
}) {
  const host = useRef<HTMLDivElement>(null);
  const theme = useShownTheme();
  const revision = useCanvasRevision();
  useEffect(() => {
    const element = host.current;
    if (!element || x.length === 0) return;
    const colors = chartColors();
    const title = (text: string) => ({ label: text, labelSize: 18, labelFont: '11px sans-serif' });
    const plot = new uPlot(
      {
        width: Math.max(240, element.clientWidth),
        height: PLOT_HEIGHT,
        scales: bars
          ? { x: { time: false, range: barRange(x) }, y: { range: barHeights(series, scoreBars) } }
          : { x: { time: false } },
        legend: { show: true },
        series: [
          { label: xTitle, value: legendNumber },
          ...series.map((item) => ({
            label: item.label,
            value: legendNumber,
            stroke: canvasColor(item.color),
            fill: bars ? canvasColor(item.color) : undefined,
            width: item.line ? 1.5 : bars ? 1 : 0,
            dash: item.dash,
            points: { show: !item.line && !bars, size: 6, fill: canvasColor(item.color) },
            paths: bars && !item.line ? uPlot.paths.bars?.({ size: [0.8, 120] }) : undefined,
          })),
        ],
        axes: [
          {
            ...title(xTitle),
            stroke: colors.axis,
            values: stepNumbers(),
            ...(xStep ? { incrs: [1, 2, 5, 10, 20, 50, 100].map((factor) => factor * xStep) } : {}),
          },
          {
            ...title(yTitle),
            stroke: colors.axis,
            values: stepNumbers(),
            grid: { stroke: colors.grid, width: 1 },
          },
        ],
      },
      [x, ...series.map((item) => item.values)],
      element,
    );
    const observer = new ResizeObserver(() =>
      plot.setSize({ width: Math.max(240, element.clientWidth), height: PLOT_HEIGHT }),
    );
    observer.observe(element);
    return () => {
      observer.disconnect();
      plot.destroy();
    };
  }, [x, xTitle, yTitle, series, bars, scoreBars, xStep, theme, revision]);
  return x.length ? (
    <div ref={host} className="plot-host" role="img" aria-label={t('analysis.plottedData', { label })} />
  ) : (
    <p className="history-empty">{t('charts.noValues')}</p>
  );
}

/** The day of the change to summer time has 23 hours. */
const SHORTEST_DAY_MS = 23 * 3_600_000;

/**
 * The labels of times (ms) in the date format of `locale` (the browser
 * locale when `undefined`). Times of less than one day apart also show the
 * hour and the minute (FR-HIST-002 "Date axis").
 */
export function dateLabels(times: number[], locale?: string): string[] {
  const close = times.some((time, index) => index > 0 && time - times[index - 1] < SHORTEST_DAY_MS);
  const format = new Intl.DateTimeFormat(locale, {
    year: 'numeric',
    month: '2-digit',
    day: '2-digit',
    ...(close ? { hour: '2-digit', minute: '2-digit' } : {}),
  });
  return times.map((time) => format.format(time));
}

/**
 * A line chart of values versus the date (FR-HIST-002, docs/13 §6): a date
 * axis, and a legend that shows the value name with the date and the value
 * of the point under the pointer, else of the newest point. `times` are ms
 * in increasing order. The colour is the token `--chart-progress`.
 */
export function DatePlot({
  label,
  valueLabel,
  times,
  values,
  withTime = false,
  locale,
}: {
  label: string;
  valueLabel: string;
  times: number[];
  values: number[];
  /** The points are sessions: the legend also shows the start time. */
  withTime?: boolean;
  locale?: string;
}) {
  const host = useRef<HTMLDivElement>(null);
  const theme = useShownTheme();
  const revision = useCanvasRevision();
  const [hover, setHover] = useState<number | null>(null);
  // The chart is drawn again only when the points change, not on each
  // render of the view (a new chart would lose the pointer).
  const data = JSON.stringify([times, values]);
  useEffect(() => {
    const element = host.current;
    const [xs, ys] = JSON.parse(data) as [number[], number[]];
    if (!element || xs.length === 0) return;
    const colors = chartColors();
    const plot = new uPlot(
      {
        width: Math.max(240, element.clientWidth),
        height: 240,
        scales: { x: { time: true } },
        // uPlot's legend shows "--" without a point; the legend below replaces it.
        legend: { show: false },
        series: [
          {},
          {
            label: valueLabel,
            stroke: colors.progress,
            width: 1.5,
            points: { show: true, size: 6, fill: colors.progress },
          },
        ],
        axes: [
          {
            stroke: colors.axis,
            space: 90,
            values: (_u: uPlot, splits: number[]) =>
              dateLabels(
                splits.map((split) => split * 1000),
                locale,
              ),
          },
          { stroke: colors.axis, values: axisNumbers, grid: { stroke: colors.grid, width: 1 } },
        ],
        hooks: {
          setCursor: [(u: uPlot) => setHover(u.cursor.idx ?? null)],
        },
      },
      [xs.map((time) => time / 1000), ys],
      element,
    );
    const observer = new ResizeObserver(() =>
      plot.setSize({ width: Math.max(240, element.clientWidth), height: 240 }),
    );
    observer.observe(element);
    return () => {
      observer.disconnect();
      plot.destroy();
    };
  }, [data, valueLabel, locale, theme, revision]);
  if (times.length === 0) return <p className="history-empty">{t('charts.noValues')}</p>;
  const index = hover !== null && hover >= 0 && hover < times.length ? hover : times.length - 1;
  const date = new Intl.DateTimeFormat(locale, {
    year: 'numeric',
    month: '2-digit',
    day: '2-digit',
    ...(withTime ? { hour: '2-digit', minute: '2-digit' } : {}),
  }).format(times[index]);
  const value = String(Number(values[index].toFixed(2)));
  return (
    <figure className="date-plot">
      <div ref={host} className="plot-host" role="img" aria-label={t('analysis.plottedData', { label })} />
      <figcaption className="plot-legend" data-index={index}>
        <span className="plot-legend-swatch" />
        <span>{valueLabel}</span>
        <time>{date}</time>
        <strong>{value}</strong>
      </figcaption>
    </figure>
  );
}

/**
 * History analysis charts for the shots of the statistics scope (FR-REP-006,
 * FR-MET-006, docs/13 §6.3). Every number comes from the core (A2).
 */
export default function AnalysisCharts({ shots, rows }: { shots: Shot[]; rows: MetricRows }) {
  const [kind, setKind] = useChartChoice<ChartKind>('chart', CHART_KINDS, 'correlation');
  const [xKey, setXKey] = useChartValue('chart_x', ['score'], 'aiming_time_s');
  const [yKey, setYKey] = useChartValue('chart_y', ['score'], 'score');
  const [histKey, setHistKey] = useChartValue('chart_histogram', ['score'], 'score');
  const definitions = metricDefinitions();
  const keys = [
    { key: 'score', label: t('stats.score') },
    ...definitions.map((d) => ({ key: d.key, label: d.label })),
  ];
  const titleOf = (key: string) => metricTitle(key) ?? t('stats.score');
  const nameOf = (key: string) => keys.find((item) => item.key === key)?.label ?? key;
  const minN = useAppSetting<number>('analysis.min_n_correlation');
  const bucket = useAppSetting<number>('analysis.aiming_time_bucket_s');
  const view = useMemo(() => {
    if (kind === 'histogram') {
      const values = chartValues(shots, rows, histKey);
      const bins =
        answer<{ from: number; to: number; count: number }[]>(
          histogram_json(
            JSON.stringify(values),
            values.length < 10 ? Math.ceil(Math.sqrt(values.length)) : 10,
          ),
        ) ?? [];
      return {
        caption: tCount('charts.histogramCaption', values.length, { n: values.length }),
        x: bins.map((bin) => (bin.from + bin.to) / 2),
        xTitle: titleOf(histKey),
        yTitle: t('charts.count'),
        series: [
          { label: t('charts.count'), values: bins.map((bin) => bin.count), color: 'var(--series-blue)' },
        ],
        bars: true,
        points: values.length,
      };
    }
    if (kind === 'buckets') {
      const pairs = chartPairs(shots, rows, 'aiming_time_s', 'score');
      const buckets =
        answer<{ from: number; to: number; n: number; mean: number }[]>(
          bucket_means_json(JSON.stringify(pairs.map((pair) => [pair.x, pair.y])), bucket),
        ) ?? [];
      return {
        caption: t('charts.bucketCaption', { width: bucket }),
        x: buckets.map((item) => (item.from + item.to) / 2),
        xTitle: titleOf('aiming_time_s'),
        yTitle: t('charts.meanScore'),
        series: [
          {
            label: t('charts.meanScore'),
            values: buckets.map((item) => item.mean),
            color: 'var(--series-amber)',
          },
        ],
        bars: true,
        scoreBars: true,
        xStep: bucket,
        points: buckets.length,
      };
    }
    const [xk, yk] = kind === 'intervals' ? ['interval_s', 'score'] : [xKey, yKey];
    const pairs = chartPairs(shots, rows, xk, yk).sort((a, b) => a.x - b.x);
    const correlation = answer<Correlation>(
      correlation_json(
        JSON.stringify(pairs.map((pair) => pair.x)),
        JSON.stringify(pairs.map((pair) => pair.y)),
        minN,
      ),
    );
    const line =
      correlation?.slope != null && correlation.intercept != null
        ? pairs.map((pair) => correlation.intercept! + correlation.slope! * pair.x)
        : null;
    return {
      caption:
        correlation?.r != null
          ? t('charts.correlationCaption', {
              r: fixed(correlation.r, 3),
              p: pValueText(correlation.p_value ?? 1),
              n: correlation.n,
            })
          : noCorrelationText(correlation?.n ?? pairs.length, minN),
      x: pairs.map((pair) => pair.x),
      xTitle: titleOf(xk),
      yTitle: titleOf(yk),
      series: [
        {
          label: `${nameOf(yk)} / ${nameOf(xk)}`,
          values: pairs.map((pair) => pair.y),
          color: 'var(--series-teal)',
        },
        ...(line
          ? [{ label: t('charts.regression'), values: line, color: 'var(--series-violet)', line: true }]
          : []),
      ],
      bars: false,
      points: pairs.length,
    };
    // `nameOf` reads the static registry.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [kind, xKey, yKey, histKey, shots, rows, minN, bucket]);
  const select = (value: string, onChange: (value: string) => void, label: string) => (
    <label>
      {label}
      <select value={value} onChange={(event) => onChange(event.target.value)}>
        {keys.map((item) => (
          <option key={item.key} value={item.key}>
            {item.label}
          </option>
        ))}
      </select>
    </label>
  );
  return (
    <section
      className="analysis-charts"
      aria-label={t('charts.title')}
      data-chart={kind}
      data-points={view.points}
    >
      <header className="analysis-charts-controls">
        <h3>{t('charts.title')}</h3>
        <label>
          {t('charts.chart')}
          <select value={kind} onChange={(event) => setKind(event.target.value as ChartKind)}>
            <option value="correlation">{t('charts.kind.correlation')}</option>
            <option value="histogram">{t('charts.kind.histogram')}</option>
            <option value="buckets">{t('charts.kind.buckets')}</option>
            <option value="intervals">{t('charts.kind.intervals')}</option>
          </select>
        </label>
        {kind === 'correlation' && select(xKey, setXKey, t('charts.x'))}
        {kind === 'correlation' && select(yKey, setYKey, t('charts.y'))}
        {kind === 'histogram' && select(histKey, setHistKey, t('charts.value'))}
      </header>
      <p className="analysis-charts-caption">{view.caption}</p>
      <Plot
        label={t(`charts.kind.${kind}`)}
        x={view.x}
        xTitle={view.xTitle}
        yTitle={view.yTitle}
        series={view.series}
        bars={view.bars}
        scoreBars={view.scoreBars}
        xStep={view.xStep}
      />
    </section>
  );
}
