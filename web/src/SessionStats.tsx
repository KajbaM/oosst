import { useEffect, useMemo, useRef, useState } from 'react';
import uPlot from 'uplot';
import 'uplot/dist/uPlot.min.css';
import './SessionStats.css';
import { metric_trend_json, session_statistics_json } from '../pkg/oosst_wasm';
import { MetricAveragesTable, statisticsShotsJson, TraceGroupTiles } from './GroupStatistics';
import { formatScore } from './score';
import { formatTenths, formatTotal, useScoreMode, type ScoreMode } from './scoreMode';
import { formatMetric, metricDefinitions, useAnalysisPreferences } from './analysisPreferences';
import type { MetricCollection } from './analysisPreferences';
import { useAppSetting } from './appSettings';
import { scopeOptions, scopedShots } from './statsScope';
import { namesPhase, recordLabel } from './shotNumbers';
import type { Shot, ShotKind } from './types';
import { t } from './i18n';
import { useCanvasRevision } from './canvasRestore';
import { useShownTheme } from './theme';
import { useLatest } from './useLatest';
import { useChartValue } from './chartChoices';

/** JSON shape of `oosst_core::analysis::TraceGroupAnalysis` (FR-MET-004). */
export interface TraceGroupStatistics {
  shots: number;
  ef_trace: number | null;
  aim_stability_mm: number | null;
  aim_accuracy_mm: number | null;
}

/** `avg_<metric>` and `sd_<metric>` (FR-MET-005). */
export interface MetricAggregate {
  key: string;
  n: number;
  mean: number;
  sd: number | null;
  min: number;
  max: number;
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
    /** The engine run of the series: the series index starts again in each run. */
    run?: number;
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
    ring_counts: { score: number; count: number }[];
    metrics: MetricAggregate[];
  }[];
  /** One entry per engine run (FR-MET-005, FR-MET-007). */
  phases: {
    run: number;
    shots: number;
    total_int: number;
    total_tenths: number;
    average_tenths: number;
    inner_tens: number;
    ring_counts: { score: number; count: number }[];
    metrics: MetricAggregate[];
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
  metrics: MetricAggregate[];
  group: {
    shots: number;
    extreme_spread_mm: number | null;
    mean_radius_mm: number | null;
    mpi_x_mm: number | null;
    mpi_y_mm: number | null;
    r50_mm: number | null;
    sd_x_mm: number | null;
    sd_y_mm: number | null;
    sd_radial_mm?: number | null;
    average_int?: number | null;
    mpi_off_mm?: number | null;
    mpi_dir_deg?: number | null;
    elliptical_factor?: number | null;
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

const NO_TICKS: readonly number[] = [];
const average = (tenths: number | null | undefined) => (tenths == null ? '--' : (tenths / 10).toFixed(2));
const mm = (value: number | null | undefined) => (value == null ? '--' : value.toFixed(1));
const ringsText = (rings: { score: number; count: number }[]) =>
  rings
    .filter((ring) => ring.count > 0)
    .sort((a, b) => b.score - a.score)
    .map((ring) => `${ring.score}:${ring.count}`)
    .join(' ');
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
            title={t(row.count === 1 ? 'stats.bucketOne' : 'stats.bucketMany', {
              label: row.label,
              count: row.count,
              share: share.toFixed(0),
            })}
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

/** One trend of the score or a metric versus the shot (FR-MET-007). */
interface TrendData {
  window: number;
  points: { number: number; series: number; value: number; moving: number; cumulative: number }[];
  first: number | null;
  second: number | null;
  /** Score values are tenths, in this score mode; metric values are shown as they are. */
  score: ScoreMode | null;
  label: string;
}

function TrendChart({
  data,
  labels,
  onShot,
  picker,
}: {
  data: TrendData;
  /** The shown number of each trend point (FR-SES-006). */
  labels: string[];
  onShot?: (number: number) => void;
  picker?: React.ReactNode;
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
  const show = (value: number | null) => (value == null ? '--' : score ? average(value) : value.toFixed(2));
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
            values: (_plot, values) => values.map((value) => (score ? value / 10 : value).toFixed(1)),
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
              value == null ? '--' : score ? formatTenths(value, score) : value.toFixed(2),
          },
          {
            label: t('stats.movingAvg', { trendWindow }),
            stroke: token('--stats-moving'),
            width: 2,
            points: { show: false },
            value: (_plot: uPlot, value: number | null) =>
              value == null ? '--' : score ? average(value) : value.toFixed(2),
          },
          {
            label: t('stats.cumulativeAvg'),
            stroke: token('--stats-cumulative'),
            width: 1.5,
            dash: [4, 4],
            points: { show: false },
            value: (_plot: uPlot, value: number | null) =>
              value == null ? '--' : score ? average(value) : value.toFixed(2),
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

export default function SessionStats({
  shots: allShots,
  metrics,
  onShot,
  ticked = NO_TICKS,
  onScopeShots,
  tiles = true,
}: {
  shots: Shot[];
  metrics: MetricCollection | null;
  onShot?: (n: number) => void;
  /** The shots ticked for the compare: the "Ticked shots" scope. */
  ticked?: readonly number[];
  /** Called with the shots of the scope (the Charts panel, FR-REP-006). */
  onScopeShots?: (shots: Shot[]) => void;
  /**
   * Show the summary tiles under the info panel. The History session page
   * shows each value only in the info panel (FR-PAR-007).
   */
  tiles?: boolean;
}) {
  // The info panel scope (FR-PAR-007): every value uses these shots.
  // The first scope is the result, else the session (FR-SCO-005).
  const [scope, setScope] = useState('');
  const [trendMetric, setTrendMetric] = useChartValue('trend_metric', ['score'], 'score');
  const [preferences] = useAnalysisPreferences();
  const options = scopeOptions(allShots, ticked.length > 0);
  const scopeValue = options.some((option) => option.value === scope) ? scope : options[0].value;
  const shots = scopedShots(allShots, scopeValue, ticked);
  const scopeListener = useLatest(onScopeShots);
  const scopeShotsRef = useLatest(shots);
  // Value-equality keys: live parents pass new arrays on every poll.
  const shotsJson = statisticsShotsJson(shots);
  const rowsJson = metrics ? JSON.stringify(metrics.rows) : '';
  const [scoreMode] = useScoreMode();
  const movingWindow = useAppSetting<number>('analysis.moving_average_window');
  const result = useMemo(() => {
    try {
      const statisticsIn = (mode: ScoreMode) =>
        JSON.parse(
          session_statistics_json(shotsJson, rowsJson, undefined, mode, movingWindow),
        ) as SessionStatistics;
      // Each value follows the score display (FR-SCO-010). The totals with
      // both values and the decimal distribution need the tenths.
      const statistics = statisticsIn(scoreMode);
      return { statistics, decimal: scoreMode === 'decimal' ? statistics : statisticsIn('decimal') };
    } catch (error) {
      return { error: error instanceof Error ? error.message : String(error) };
    }
  }, [shotsJson, rowsJson, scoreMode, movingWindow]);
  const scopeNumbers = shots.map((shot) => shot.number).join(',');
  useEffect(() => {
    scopeListener.current?.(scopeShotsRef.current);
  }, [scopeNumbers, shotsJson, scopeListener, scopeShotsRef]);
  const metricTrend = useMemo(() => {
    if (trendMetric === 'score' || !metrics) return null;
    const inScope = new Set(scopeNumbers.split(',').map(Number));
    const points = metrics.rows
      .filter((row) => inScope.has(row.number))
      .map((row) => {
        const value = row.metrics[trendMetric];
        return [row.number, typeof value === 'number' ? value : null];
      });
    const answer = JSON.parse(metric_trend_json(JSON.stringify(points), movingWindow)) as
      | {
          ok: true;
          result: {
            window: number;
            points: { number: number; value: number; moving_avg: number; cumulative_avg: number }[];
            first_half_mean: number | null;
            second_half_mean: number | null;
          };
        }
      | { ok: false };
    return answer.ok ? answer.result : null;
  }, [trendMetric, metrics, scopeNumbers, movingWindow]);
  if (!('statistics' in result) || !result.statistics) {
    return (
      <div className="settings-warning" role="alert">
        {t('stats.sessionStatisticsUnavailable', { error: result.error })}
      </div>
    );
  }
  const { statistics, decimal } = result;
  const total = { total_tenths: decimal.total_tenths, total_int: statistics.total_int };
  const score = statistics.score;
  const lowestRing = Math.min(
    7,
    ...statistics.ring_counts.filter((ring) => ring.count).map((ring) => ring.score),
  );
  // The core returns record numbers (keys); the UI shows display labels.
  const label = (number: number) => recordLabel(shots, number);
  const shotButton = (number: number, tenths: number) =>
    onShot ? (
      <button
        className="stats-link"
        onClick={() => onShot(number)}
        title={t('stats.showShot', { label: label(number) })}
      >
        {formatTenths(tenths, scoreMode)} <small>#{label(number)}</small>
      </button>
    ) : (
      <>
        {formatTenths(tenths, scoreMode)} <small>#{label(number)}</small>
      </>
    );
  const definitions = metricDefinitions();
  const unitOf = (key: string) => definitions.find((definition) => definition.key === key)?.unit ?? '';
  const visibleMetrics = preferences.visible_metrics.filter((key) =>
    definitions.some((definition) => definition.key === key),
  );
  const meanOf = (aggregates: MetricAggregate[], key: string) =>
    formatMetric(aggregates.find((aggregate) => aggregate.key === key)?.mean, unitOf(key));
  const seriesOf = new Map(statistics.trend.points.map((point) => [point.number, point.series]));
  const trendData: TrendData = metricTrend
    ? {
        window: metricTrend.window,
        points: metricTrend.points.map((point) => ({
          number: point.number,
          series: seriesOf.get(point.number) ?? 0,
          value: point.value,
          moving: point.moving_avg,
          cumulative: point.cumulative_avg,
        })),
        first: metricTrend.first_half_mean,
        second: metricTrend.second_half_mean,
        score: null,
        label: definitions.find((definition) => definition.key === trendMetric)?.label ?? trendMetric,
      }
    : {
        window: statistics.trend.window,
        points: statistics.trend.points.map((point) => ({
          number: point.number,
          series: point.series,
          value: point.score_tenths,
          moving: point.moving_avg_tenths,
          cumulative: point.cumulative_avg_tenths,
        })),
        first: statistics.trend.first_half_avg_tenths,
        second: statistics.trend.second_half_avg_tenths,
        score: scoreMode,
        label: t('stats.score'),
      };
  const group = statistics.group;
  const info: [string, string, React.ReactNode][] = [
    ['n', t('stats.info.n'), String(statistics.shots)],
    ['total', t('stats.info.totals'), `${formatScore(total.total_tenths)} / ${total.total_int}`],
    [
      'average',
      t('stats.info.averages'),
      `${average(decimal.score?.mean_tenths)} / ${group.average_int == null ? '--' : group.average_int.toFixed(2)}`,
    ],
    ['inner_tens', t('stats.innerTens'), String(statistics.inner_tens)],
    ['best', t('stats.info.best'), score ? shotButton(score.best_shot, score.best_tenths) : '--'],
    ['worst', t('stats.info.worst'), score ? shotButton(score.worst_shot, score.worst_tenths) : '--'],
    ['score_sd', t('stats.scoreSd'), average(score?.sd_tenths)],
    ['mpi', t('stats.info.mpi'), `${mm(group.mpi_x_mm)} / ${mm(group.mpi_y_mm)}`],
    [
      'mpi_off',
      t('stats.info.mpiOffset'),
      t('stats.info.offsetValue', {
        offset: mm(group.mpi_off_mm),
        direction: group.mpi_dir_deg == null ? '--' : group.mpi_dir_deg.toFixed(0),
      }),
    ],
    ['es', t('stats.info.es'), mm(group.extreme_spread_mm)],
    ['mr', t('stats.info.mr'), mm(group.mean_radius_mm)],
    ['r50', t('stats.info.r50'), mm(group.r50_mm)],
    ['sd', t('stats.info.sd'), `${mm(group.sd_x_mm)} / ${mm(group.sd_y_mm)} / ${mm(group.sd_radial_mm)}`],
    ['mec', t('stats.info.mec'), mm(group.enclosing_circle?.r_mm)],
    [
      'ef_shots',
      t('stats.info.efShots'),
      group.elliptical_factor == null ? '--' : group.elliptical_factor.toFixed(2),
    ],
    [
      'ef_trace',
      t('stats.info.efTrace'),
      statistics.trace_group.ef_trace == null ? '--' : statistics.trace_group.ef_trace.toFixed(2),
    ],
    ['aim_stability', t('stats.info.aimStability'), mm(statistics.trace_group.aim_stability_mm)],
    ['aim_accuracy', t('stats.info.aimAccuracy'), mm(statistics.trace_group.aim_accuracy_mm)],
    [
      'duration',
      t('stats.info.duration'),
      statistics.timing ? t('stats.info.seconds', { value: statistics.timing.duration_s.toFixed(1) }) : '--',
    ],
    [
      'time_per_shot',
      t('stats.info.timePerShot'),
      statistics.timing?.average_interval_s == null
        ? '--'
        : t('stats.info.seconds', { value: statistics.timing.average_interval_s.toFixed(1) }),
    ],
    [
      'interval_stability',
      t('stats.info.intervalStability'),
      statistics.timing?.interval_stability_pct == null
        ? '--'
        : `${statistics.timing.interval_stability_pct.toFixed(1)} %`,
    ],
  ];
  return (
    <section
      className="session-stats"
      aria-label={t('stats.sessionStatisticsDashboard')}
      data-shots={statistics.shots}
    >
      <div className="stats-scope">
        <label>
          {t('stats.scope')}
          <select value={scopeValue} onChange={(event) => setScope(event.target.value)}>
            {options.map((option) => (
              <option key={option.value} value={option.value}>
                {option.label}
              </option>
            ))}
          </select>
        </label>
      </div>
      {shots.length === 0 && <p className="stats-empty">{t('stats.scope.empty')}</p>}
      <dl className="stats-info" aria-label={t('stats.info')}>
        {info.map(([key, name, value]) => (
          <div key={key} data-info={key}>
            <dt>{name}</dt>
            <dd>{value}</dd>
          </div>
        ))}
      </dl>
      {tiles && (
        <>
          <dl className="stats-tiles">
            <div data-stat="total">
              <dt>{t('stats.total')}</dt>
              <dd>
                {formatTotal(total, scoreMode)}{' '}
                <small>
                  {scoreMode === 'integer'
                    ? t('stats.totalDecimal', { total: formatScore(total.total_tenths) })
                    : t('stats.totalInt', { total_int: total.total_int })}
                </small>
              </dd>
            </div>
            <div data-stat="average">
              <dt>{t('stats.average')}</dt>
              <dd>
                {average(score?.mean_tenths)}{' '}
                <small>{t('stats.med', { average: average(score?.median_tenths) })}</small>
              </dd>
            </div>
            <div data-stat="inner-tens">
              <dt>{t('stats.innerTens')}</dt>
              <dd>
                {statistics.inner_tens} <small>/ {statistics.shots}</small>
              </dd>
            </div>
            <div data-stat="best">
              <dt>{t('stats.best')}</dt>
              <dd>{score ? shotButton(score.best_shot, score.best_tenths) : '--'}</dd>
            </div>
            <div data-stat="worst">
              <dt>{t('stats.worst')}</dt>
              <dd>{score ? shotButton(score.worst_shot, score.worst_tenths) : '--'}</dd>
            </div>
            <div data-stat="score-sd">
              <dt>{t('stats.scoreSd')}</dt>
              <dd>{average(score?.sd_tenths)}</dd>
            </div>
            <div data-stat="group">
              <dt>{t('stats.groupEsMr')}</dt>
              <dd>
                {mm(statistics.group.extreme_spread_mm)}{' '}
                <small>{t('stats.meanRadius', { mm: mm(statistics.group.mean_radius_mm) })}</small>
              </dd>
            </div>
            {statistics.timing && (
              <div data-stat="timing">
                <dt>{t('stats.pace')}</dt>
                <dd>
                  {statistics.timing.average_interval_s == null
                    ? '--'
                    : t('unit.sValue', { value: statistics.timing.average_interval_s.toFixed(1) })}{' '}
                  <small>
                    {t('unit.minValue', { value: (statistics.timing.duration_s / 60).toFixed(1) })}
                  </small>
                </dd>
              </div>
            )}
          </dl>
          <TraceGroupTiles group={statistics.trace_group} />
        </>
      )}
      <div className="stats-grid">
        <div className="stats-distributions">
          <Bars
            label={t('stats.rings')}
            total={statistics.shots}
            rows={statistics.ring_counts
              .filter((ring) => ring.score >= lowestRing)
              .map((ring) => ({ key: String(ring.score), label: String(ring.score), count: ring.count }))}
          />
          <Bars
            label={t('stats.decimal')}
            total={statistics.shots}
            rows={decimal.decimal_buckets.map((bucket) => ({
              key: String(bucket.from_tenths),
              label: bucketLabel(bucket),
              count: bucket.count,
            }))}
          />
        </div>
        <TrendChart
          data={trendData}
          labels={trendData.points.map((point) => recordLabel(shots, point.number, false))}
          onShot={onShot}
          picker={
            <select
              aria-label={t('stats.trendMetric')}
              value={trendMetric}
              onChange={(event) => setTrendMetric(event.target.value)}
            >
              <option value="score">{t('stats.score')}</option>
              {definitions.map((definition) => (
                <option key={definition.key} value={definition.key}>
                  {definition.label}
                </option>
              ))}
            </select>
          }
        />
      </div>
      <div className="stats-tables">
        <div className="stats-table-scroll">
          <table className="stats-table" aria-label={t('stats.seriesStatistics')}>
            <thead>
              <tr>
                <th>{t('stats.series')}</th>
                <th>{t('stats.shots')}</th>
                <th>{t('stats.total')}</th>
                {scoreMode === 'decimal' && <th>{t('stats.intHeading')}</th>}
                <th>{t('stats.avg')}</th>
                <th>{t('stats.best')}</th>
                <th>{t('stats.worst')}</th>
                <th>{t('stats.x')}</th>
                <th>{t('stats.mpiXYMm')}</th>
                <th>{t('stats.mrMm')}</th>
                <th>{t('stats.rings')}</th>
                {visibleMetrics.map((key) => (
                  <th key={key}>{definitions.find((definition) => definition.key === key)?.short ?? key}</th>
                ))}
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
                    {namesPhase(series, statistics.series) && `${(series.run ?? 0) + 1}.`}
                    {series.kind === 'sighter' ? t('stats.sighterPrefix') : ''}
                    {series.series_index ?? series.number}
                    {!series.complete && <small> {t('stats.partial')}</small>}
                    {series.number === statistics.best_series && statistics.series.length > 1 && (
                      <small> {t('stats.bestTag')}</small>
                    )}
                    {series.number === statistics.worst_series && statistics.series.length > 1 && (
                      <small> {t('stats.worstTag')}</small>
                    )}
                  </td>
                  <td>
                    {label(series.first_shot)}–{label(series.last_shot)}
                  </td>
                  <td>{formatTotal(series, scoreMode)}</td>
                  {scoreMode === 'decimal' && <td>{series.total_int}</td>}
                  <td>{average(series.average_tenths)}</td>
                  <td>{formatTenths(series.best_tenths, scoreMode)}</td>
                  <td>{formatTenths(series.worst_tenths, scoreMode)}</td>
                  <td>{series.inner_tens}</td>
                  <td>
                    {mm(series.mpi_x_mm)} / {mm(series.mpi_y_mm)}
                  </td>
                  <td>{mm(series.mean_radius_mm)}</td>
                  <td>{ringsText(series.ring_counts)}</td>
                  {visibleMetrics.map((key) => (
                    <td key={key}>{meanOf(series.metrics, key)}</td>
                  ))}
                </tr>
              ))}
              {statistics.series.length === 0 && (
                <tr>
                  <td colSpan={(scoreMode === 'decimal' ? 11 : 10) + visibleMetrics.length}>
                    {t('stats.noShotsYet')}
                  </td>
                </tr>
              )}
            </tbody>
          </table>
        </div>
        <div className="stats-table-scroll">
          <table className="stats-table" aria-label={t('stats.phaseStatistics')}>
            <thead>
              <tr>
                <th>{t('stats.phase')}</th>
                <th>{t('stats.shots')}</th>
                <th>{t('stats.total')}</th>
                <th>{t('stats.avg')}</th>
                <th>{t('stats.x')}</th>
                <th>{t('stats.rings')}</th>
                {visibleMetrics.map((key) => (
                  <th key={key}>{definitions.find((definition) => definition.key === key)?.short ?? key}</th>
                ))}
              </tr>
            </thead>
            <tbody>
              {statistics.phases.map((phase) => (
                <tr key={phase.run} data-run={phase.run}>
                  <td>{phase.run + 1}</td>
                  <td>{phase.shots}</td>
                  <td>{formatTotal(phase, scoreMode)}</td>
                  <td>{average(phase.average_tenths)}</td>
                  <td>{phase.inner_tens}</td>
                  <td>{ringsText(phase.ring_counts)}</td>
                  {visibleMetrics.map((key) => (
                    <td key={key}>{meanOf(phase.metrics, key)}</td>
                  ))}
                </tr>
              ))}
            </tbody>
          </table>
        </div>
        <MetricAveragesTable metrics={statistics.metrics} loading={!metrics} />
      </div>
    </section>
  );
}
