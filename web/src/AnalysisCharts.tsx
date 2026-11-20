import { useEffect, useMemo, useRef, useState } from 'react';
import uPlot from 'uplot';
import 'uplot/dist/uPlot.min.css';
import { bucket_means_json, correlation_json, histogram_json } from '../pkg/oosst_wasm';
import { metricDefinitions } from './analysisPreferences';
import { chartPairs, chartValues, type MetricRows } from './chartData';
import { t } from './i18n';
import { useAppSetting } from './appSettings';
import type { Shot } from './types';
import { chartColors, useTheme } from './theme';

type ChartKind = 'correlation' | 'histogram' | 'buckets' | 'intervals';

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

/** One uPlot chart: points (scatter) or bars, with an optional line. */
export function Plot({
  label,
  x,
  series,
  bars,
}: {
  label: string;
  x: number[];
  series: { label: string; values: (number | null)[]; color: string; line?: boolean; dash?: number[] }[];
  bars: boolean;
}) {
  const host = useRef<HTMLDivElement>(null);
  const [theme] = useTheme();
  useEffect(() => {
    const element = host.current;
    if (!element || x.length === 0) return;
    const colors = chartColors();
    const plot = new uPlot(
      {
        width: Math.max(240, element.clientWidth),
        height: 220,
        scales: { x: { time: false } },
        legend: { show: true },
        series: [
          {},
          ...series.map((item) => ({
            label: item.label,
            stroke: item.color,
            fill: bars ? item.color : undefined,
            width: item.line ? 1.5 : bars ? 1 : 0,
            dash: item.dash,
            points: { show: !item.line && !bars, size: 6, fill: item.color },
            paths: bars && !item.line ? uPlot.paths.bars?.({ size: [0.8, 60] }) : undefined,
          })),
        ],
        axes: [{ stroke: colors.axis }, { stroke: colors.axis, grid: { stroke: colors.grid, width: 1 } }],
      },
      [x, ...series.map((item) => item.values)],
      element,
    );
    const observer = new ResizeObserver(() =>
      plot.setSize({ width: Math.max(240, element.clientWidth), height: 220 }),
    );
    observer.observe(element);
    return () => {
      observer.disconnect();
      plot.destroy();
    };
  }, [x, series, bars, theme]);
  return x.length ? (
    <div ref={host} className="plot-host" role="img" aria-label={t('analysis.plottedData', { label })} />
  ) : (
    <p className="history-empty">{t('charts.noValues')}</p>
  );
}

/**
 * History analysis charts for the shots of the statistics scope (FR-REP-006,
 * FR-MET-006, docs/13 §6.3). Every number comes from the core (A2).
 */
export default function AnalysisCharts({ shots, rows }: { shots: Shot[]; rows: MetricRows }) {
  const [kind, setKind] = useState<ChartKind>('correlation');
  const [xKey, setXKey] = useState('aiming_time_s');
  const [yKey, setYKey] = useState('score');
  const [histKey, setHistKey] = useState('score');
  const definitions = metricDefinitions();
  const keys = [
    { key: 'score', label: t('stats.score') },
    ...definitions.map((d) => ({ key: d.key, label: d.label })),
  ];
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
        caption: t('charts.histogramCaption', { n: values.length }),
        x: bins.map((bin) => (bin.from + bin.to) / 2),
        series: [{ label: t('charts.count'), values: bins.map((bin) => bin.count), color: '#64a9f5' }],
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
        series: [
          { label: t('charts.meanScore'), values: buckets.map((item) => item.mean), color: '#e4b54e' },
        ],
        bars: true,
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
              r: correlation.r.toFixed(3),
              p: (correlation.p_value ?? 1).toFixed(3),
              n: correlation.n,
            })
          : t('charts.needShots', { min: minN, n: correlation?.n ?? pairs.length }),
      x: pairs.map((pair) => pair.x),
      series: [
        { label: `${nameOf(yk)} / ${nameOf(xk)}`, values: pairs.map((pair) => pair.y), color: '#8bcbb3' },
        ...(line ? [{ label: t('charts.regression'), values: line, color: '#d99bd8', line: true }] : []),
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
      <Plot label={t(`charts.kind.${kind}`)} x={view.x} series={view.series} bars={view.bars} />
    </section>
  );
}
