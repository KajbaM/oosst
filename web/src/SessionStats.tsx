import { useEffect, useMemo, useRef } from 'react';
import uPlot from 'uplot';
import 'uplot/dist/uPlot.min.css';
import './SessionStats.css';
import { session_statistics_json } from '../pkg/oosst_wasm';
import { TraceGroupTiles } from './GroupStatistics';
import { formatScore } from './score';
import { formatMetric, metricDefinitions } from './analysisPreferences';
import type { MetricCollection } from './analysisPreferences';
import { recordLabel } from './shotNumbers';
import type { Shot, ShotKind } from './types';

/** JSON shape of `oosst_core::analysis::TraceGroupAnalysis` (FR-MET-004). */
export interface TraceGroupStatistics {
  shots: number;
  ef_trace: number | null;
  aim_stability_mm: number | null;
  aim_accuracy_mm: number | null;
}

/** JSON shape of `oosst_core::session_stats::SessionStatistics` (FR-MET-005/007). */
export interface SessionStatistics {
  shots: number;
  series_size: number;
  total_int: number;
  total_tenths: number;
  inner_tens: number;
  score: {
    mean_tenths: number;
    mean_int: number;
    median_tenths: number;
    sd_tenths: number | null;
    best_tenths: number;
    best_shot: number;
    worst_tenths: number;
    worst_shot: number;
  } | null;
  ring_counts: { score: number; count: number }[];
  decimal_buckets: { from_tenths: number; to_tenths: number | null; count: number }[];
  series: {
    number: number;
    /** The session actor's series and kind; absent for fixed-size chunks. */
    series_index?: number;
    kind?: ShotKind;
    first_shot: number;
    last_shot: number;
    shots: number;
    complete: boolean;
    total_int: number;
    total_tenths: number;
    average_tenths: number;
    best_tenths: number;
    worst_tenths: number;
    inner_tens: number;
    mpi_x_mm: number | null;
    mpi_y_mm: number | null;
    mean_radius_mm: number | null;
    extreme_spread_mm: number | null;
  }[];
  best_series: number | null;
  worst_series: number | null;
  trend: {
    window: number;
    points: {
      number: number;
      /** `series[].number` of the series that holds the shot. */
      series: number;
      score_tenths: number;
      moving_avg_tenths: number;
      cumulative_avg_tenths: number;
    }[];
    first_half_avg_tenths: number | null;
    second_half_avg_tenths: number | null;
  };
  metrics: { key: string; n: number; mean: number; sd: number | null; min: number; max: number }[];
  group: {
    shots: number;
    extreme_spread_mm: number | null;
    mean_radius_mm: number | null;
    mpi_x_mm: number | null;
    mpi_y_mm: number | null;
    r50_mm: number | null;
    sd_x_mm: number | null;
    sd_y_mm: number | null;
    enclosing_circle: { x_mm: number; y_mm: number; r_mm: number } | null;
  };
  /** Trace group values from the metric rows (FR-MET-004, docs/11 §4). */
  trace_group: TraceGroupStatistics;
  timing: {
    duration_s: number;
    average_interval_s: number | null;
    interval_stability_pct: number | null;
  } | null;
}

const average = (tenths: number | null | undefined) => (tenths == null ? '--' : (tenths / 10).toFixed(2));
const mm = (value: number | null | undefined) => (value == null ? '--' : value.toFixed(1));
const bucketLabel = (bucket: SessionStatistics['decimal_buckets'][number]) =>
  bucket.to_tenths === null
    ? `${formatScore(bucket.from_tenths)}+`
    : bucket.from_tenths === 0
      ? `<${formatScore(bucket.to_tenths + 1)}`
      : `${formatScore(bucket.from_tenths)}–${formatScore(bucket.to_tenths)}`;

function Bars({
  label,
  rows,
  total,
}: {
  label: string;
  rows: { key: string; label: string; count: number }[];
  total: number;
}) {
  const peak = Math.max(1, ...rows.map((row) => row.count));
  return (
    <figure className={`stats-bars stats-bars-${label.toLowerCase()}`} aria-label={label}>
      <figcaption>{label}</figcaption>
      {rows.map((row) => {
        const share = total ? (100 * row.count) / total : 0;
        return (
          <div
            key={row.key}
            className="stats-bar-row"
            data-bucket={row.key}
            data-count={row.count}
            title={`${row.label}: ${row.count} shot${row.count === 1 ? '' : 's'} (${share.toFixed(0)}%)`}
          >
            <span className="stats-bar-label">{row.label}</span>
            <span className="stats-bar-track">
              <span className="stats-bar-fill" style={{ width: `${(100 * row.count) / peak}%` }} />
            </span>
            <span className="stats-bar-value">{row.count || ''}</span>
          </div>
        );
      })}
    </figure>
  );
}

function TrendChart({
  statistics,
  labels,
  onShot,
}: {
  statistics: SessionStatistics;
  /** The shown number of each trend point (FR-SES-006). */
  labels: string[];
  onShot?: (number: number) => void;
}) {
  const host = useRef<HTMLDivElement>(null);
  const onShotRef = useRef(onShot);
  onShotRef.current = onShot;
  const { points, window: trendWindow } = statistics.trend;
  const labelsKey = labels.join(',');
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
            values: (_plot, values) => values.map((value) => (value / 10).toFixed(1)),
          },
        ],
        series: [
          {
            label: 'Shot',
            value: (_plot: uPlot, value: number | null) =>
              value == null ? '--' : (shown[value - 1] ?? '--'),
          },
          {
            label: 'Score',
            stroke: token('--stats-score'),
            width: 0,
            points: { show: true, size: 6, fill: token('--stats-score') },
            value: (_plot: uPlot, value: number | null) => (value == null ? '--' : formatScore(value)),
          },
          {
            label: `Moving avg (${trendWindow})`,
            stroke: token('--stats-moving'),
            width: 2,
            points: { show: false },
            value: (_plot: uPlot, value: number | null) => average(value),
          },
          {
            label: 'Cumulative avg',
            stroke: token('--stats-cumulative'),
            width: 1.5,
            dash: [4, 4],
            points: { show: false },
            value: (_plot: uPlot, value: number | null) => average(value),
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
        points.map((point) => point.score_tenths),
        points.map((point) => point.moving_avg_tenths),
        points.map((point) => point.cumulative_avg_tenths),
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
  }, [points, trendWindow, labelsKey]);
  return (
    <figure className="stats-trend" aria-label="Score trend" data-trend-points={points.length}>
      <figcaption>
        Score trend
        {statistics.trend.first_half_avg_tenths !== null && (
          <span>
            1st half {average(statistics.trend.first_half_avg_tenths)} · 2nd half{' '}
            {average(statistics.trend.second_half_avg_tenths)}
          </span>
        )}
      </figcaption>
      {points.length ? (
        <div ref={host} className="stats-plot" role="img" aria-label="Score trend plotted data" />
      ) : (
        <p className="stats-empty">No shots yet.</p>
      )}
    </figure>
  );
}

export default function SessionStats({
  shots,
  metrics,
  onShot,
}: {
  shots: Shot[];
  metrics: MetricCollection | null;
  onShot?: (n: number) => void;
}) {
  // Value-equality keys: live parents pass new arrays on every poll.
  const shotsJson = JSON.stringify(
    shots.map(
      ({ number, t_us, x_mm, y_mm, score_int, score_tenths, inner_ten, kind, run, series_index }) => ({
        number,
        t_us,
        x_mm,
        y_mm,
        score_int,
        score_tenths,
        inner_ten,
        kind,
        run,
        series_index,
      }),
    ),
  );
  const rowsJson = metrics ? JSON.stringify(metrics.rows) : '';
  const result = useMemo(() => {
    try {
      return { statistics: JSON.parse(session_statistics_json(shotsJson, rowsJson)) as SessionStatistics };
    } catch (error) {
      return { error: error instanceof Error ? error.message : String(error) };
    }
  }, [shotsJson, rowsJson]);
  const definitions = useMemo(() => new Map(metricDefinitions().map((metric) => [metric.key, metric])), []);
  if (!('statistics' in result) || !result.statistics) {
    return (
      <div className="settings-warning" role="alert">
        Session statistics unavailable: {result.error}
      </div>
    );
  }
  const statistics = result.statistics;
  const score = statistics.score;
  const lowestRing = Math.min(
    7,
    ...statistics.ring_counts.filter((ring) => ring.count).map((ring) => ring.score),
  );
  // The core returns record numbers (keys); the UI shows display labels.
  const label = (number: number) => recordLabel(shots, number);
  const shotButton = (number: number, tenths: number) =>
    onShot ? (
      <button className="stats-link" onClick={() => onShot(number)} title={`Show shot ${label(number)}`}>
        {formatScore(tenths)} <small>#{label(number)}</small>
      </button>
    ) : (
      <>
        {formatScore(tenths)} <small>#{label(number)}</small>
      </>
    );
  const metricRows = statistics.metrics.filter((metric) => definitions.has(metric.key));
  return (
    <section
      className="session-stats"
      aria-label="Session statistics dashboard"
      data-shots={statistics.shots}
    >
      <dl className="stats-tiles">
        <div data-stat="total">
          <dt>Total</dt>
          <dd>
            {formatScore(statistics.total_tenths)} <small>{statistics.total_int} int</small>
          </dd>
        </div>
        <div data-stat="average">
          <dt>Average</dt>
          <dd>
            {average(score?.mean_tenths)} <small>med {average(score?.median_tenths)}</small>
          </dd>
        </div>
        <div data-stat="inner-tens">
          <dt>Inner tens</dt>
          <dd>
            {statistics.inner_tens} <small>/ {statistics.shots}</small>
          </dd>
        </div>
        <div data-stat="best">
          <dt>Best</dt>
          <dd>{score ? shotButton(score.best_shot, score.best_tenths) : '--'}</dd>
        </div>
        <div data-stat="worst">
          <dt>Worst</dt>
          <dd>{score ? shotButton(score.worst_shot, score.worst_tenths) : '--'}</dd>
        </div>
        <div data-stat="score-sd">
          <dt>Score SD</dt>
          <dd>{average(score?.sd_tenths)}</dd>
        </div>
        <div data-stat="group">
          <dt>Group ES / MR</dt>
          <dd>
            {mm(statistics.group.extreme_spread_mm)} <small>/ {mm(statistics.group.mean_radius_mm)} mm</small>
          </dd>
        </div>
        {statistics.timing && (
          <div data-stat="timing">
            <dt>Pace</dt>
            <dd>
              {statistics.timing.average_interval_s == null
                ? '--'
                : `${statistics.timing.average_interval_s.toFixed(1)} s`}{' '}
              <small>{(statistics.timing.duration_s / 60).toFixed(1)} min</small>
            </dd>
          </div>
        )}
      </dl>
      <TraceGroupTiles group={statistics.trace_group} />
      <div className="stats-grid">
        <div className="stats-distributions">
          <Bars
            label="Rings"
            total={statistics.shots}
            rows={statistics.ring_counts
              .filter((ring) => ring.score >= lowestRing)
              .map((ring) => ({ key: String(ring.score), label: String(ring.score), count: ring.count }))}
          />
          <Bars
            label="Decimal"
            total={statistics.shots}
            rows={statistics.decimal_buckets.map((bucket) => ({
              key: String(bucket.from_tenths),
              label: bucketLabel(bucket),
              count: bucket.count,
            }))}
          />
        </div>
        <TrendChart
          statistics={statistics}
          labels={statistics.trend.points.map((point) => recordLabel(shots, point.number, false))}
          onShot={onShot}
        />
      </div>
      <div className="stats-tables">
        <div className="stats-table-scroll">
          <table className="stats-table" aria-label="Series statistics">
            <thead>
              <tr>
                <th>Series</th>
                <th>Shots</th>
                <th>Total</th>
                <th>Int</th>
                <th>Avg</th>
                <th>Best</th>
                <th>Worst</th>
                <th>X</th>
                <th>MPI X/Y mm</th>
                <th>MR mm</th>
              </tr>
            </thead>
            <tbody>
              {statistics.series.map((series) => (
                <tr
                  key={series.number}
                  className={
                    series.number === statistics.best_series && statistics.series.length > 1
                      ? 'stats-best'
                      : series.number === statistics.worst_series && statistics.series.length > 1
                        ? 'stats-worst'
                        : undefined
                  }
                >
                  <td>
                    {series.kind === 'sighter' ? 'S' : ''}
                    {series.series_index ?? series.number}
                    {!series.complete && <small> partial</small>}
                    {series.number === statistics.best_series && statistics.series.length > 1 && (
                      <small> best</small>
                    )}
                    {series.number === statistics.worst_series && statistics.series.length > 1 && (
                      <small> worst</small>
                    )}
                  </td>
                  <td>
                    {label(series.first_shot)}–{label(series.last_shot)}
                  </td>
                  <td>{formatScore(series.total_tenths)}</td>
                  <td>{series.total_int}</td>
                  <td>{average(series.average_tenths)}</td>
                  <td>{formatScore(series.best_tenths)}</td>
                  <td>{formatScore(series.worst_tenths)}</td>
                  <td>{series.inner_tens}</td>
                  <td>
                    {mm(series.mpi_x_mm)} / {mm(series.mpi_y_mm)}
                  </td>
                  <td>{mm(series.mean_radius_mm)}</td>
                </tr>
              ))}
              {statistics.series.length === 0 && (
                <tr>
                  <td colSpan={10}>No shots yet.</td>
                </tr>
              )}
            </tbody>
          </table>
        </div>
        <div className="stats-table-scroll">
          <table className="stats-table" aria-label="Metric averages">
            <thead>
              <tr>
                <th>Metric</th>
                <th>Mean ± SD</th>
                <th>Min – max</th>
                <th>n</th>
              </tr>
            </thead>
            <tbody>
              {metricRows.map((metric) => {
                const definition = definitions.get(metric.key);
                const unit = definition?.unit ?? '';
                return (
                  <tr key={metric.key} data-metric={metric.key}>
                    <td>{definition?.label ?? metric.key}</td>
                    <td>
                      {formatMetric(metric.mean, unit)}
                      {metric.sd !== null && <small> ± {formatMetric(metric.sd, '')}</small>}
                    </td>
                    <td>
                      {formatMetric(metric.min, '')} – {formatMetric(metric.max, '')}
                    </td>
                    <td>{metric.n}</td>
                  </tr>
                );
              })}
              {metricRows.length === 0 && (
                <tr>
                  <td colSpan={4}>{metrics ? 'No metric values.' : 'Metrics loading…'}</td>
                </tr>
              )}
            </tbody>
          </table>
        </div>
      </div>
    </section>
  );
}
