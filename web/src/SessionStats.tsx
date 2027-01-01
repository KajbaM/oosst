import { useEffect, useMemo, useState } from 'react';
import 'uplot/dist/uPlot.min.css';
import './SessionStats.css';
import { metric_trend_json, session_statistics_json } from '../pkg/oosst_wasm';
import { MetricAveragesTable, statisticsShotsJson, TraceGroupTiles } from './GroupStatistics';
import { formatScore } from './score';
import { formatTenths, formatTotal, useScoreMode, type ScoreMode } from './scoreMode';
import { formatMetric, metricDefinitions, shownValue, useAnalysisPreferences } from './analysisPreferences';
import type { MetricCollection } from './analysisPreferences';
import { useAppSetting } from './appSettings';
import { scopeOptions, scopedShots } from './statsScope';
import { namesPhase, phaseText, recordLabel } from './shotNumbers';
import { formatDuration } from './diagnostics';
import { average, seriesMark, type MetricAggregate, type SessionStatistics } from './sessionStatistics';
import StatsTrend, { type TrendData } from './StatsTrend';
import { groupScope } from './sessionFace';
import type { SessionSummary, Shot, Snapshot } from './types';
import { t } from './i18n';
import { useLatest } from './useLatest';
import { useChartValue } from './chartChoices';
import { directionText, fixed } from './decimalText';

const NO_TICKS: readonly number[] = [];
const NO_PHASES: SessionSummary['phases'] = [];
const mm = (value: number | null | undefined) => (value == null ? '--' : fixed(value, 1));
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

/** The values of the info panel that the summary tiles show. */
const IN_TILES = new Set([
  'n',
  'total',
  'average',
  'inner_tens',
  'best',
  'worst',
  'score_sd',
  'es',
  'mr',
  'ef_trace',
  'aim_stability',
  'aim_accuracy',
  'duration',
  'time_per_shot',
]);

export default function SessionStats({
  shots: allShots,
  metrics,
  onShot,
  ticked = NO_TICKS,
  onScopeShots,
  tiles = true,
  phases = NO_PHASES,
  faces,
}: {
  shots: Shot[];
  metrics: MetricCollection | null;
  onShot?: (n: number) => void;
  /** The shots ticked for the compare: the "Ticked shots" scope. */
  ticked?: readonly number[];
  /** Called with the shots of the scope (the Charts panel, FR-REP-006). */
  onScopeShots?: (shots: Shot[]) => void;
  /**
   * Show the summary tiles above the info panel, which then has only the
   * other values. The History session page has no tiles (FR-PAR-007).
   */
  tiles?: boolean;
  /** The phases of the session summary, for their names. */
  phases?: SessionSummary['phases'];
  /** The targets of a session with a target swap. */
  faces?: Snapshot['faces'];
}) {
  // The info panel scope (FR-PAR-007): every value uses these shots.
  // The first scope is the result, else the session (FR-SCO-005).
  const [scope, setScope] = useState('');
  const [trendMetric, setTrendMetric] = useChartValue('trend_metric', ['score'], 'score');
  const [preferences] = useAnalysisPreferences();
  const options = scopeOptions(allShots, ticked.length > 0, phases);
  const scopeValue = options.some((option) => option.value === scope) ? scope : options[0].value;
  const shots = scopedShots(allShots, scopeValue, ticked);
  // The positions on two targets do not make one group (FR-MET-004).
  const faceName = groupScope(shots, faces).name;
  const scopeListener = useLatest(onScopeShots);
  const scopeShotsRef = useLatest(shots);
  // Value-equality keys: live parents pass new arrays on every poll.
  const shotsJson = statisticsShotsJson(shots);
  const groupJson = statisticsShotsJson(groupScope(shots, faces).shots);
  const rowsJson = metrics ? JSON.stringify(metrics.rows) : '';
  const [scoreMode] = useScoreMode();
  const movingWindow = useAppSetting<number>('analysis.moving_average_window');
  const result = useMemo(() => {
    try {
      const statisticsIn = (json: string, mode: ScoreMode) =>
        JSON.parse(
          session_statistics_json(json, rowsJson, undefined, mode, movingWindow),
        ) as SessionStatistics;
      // Each value follows the score display (FR-SCO-010). The totals with
      // both values and the decimal distribution need the tenths.
      const statistics = statisticsIn(shotsJson, scoreMode);
      return {
        statistics,
        decimal: scoreMode === 'decimal' ? statistics : statisticsIn(shotsJson, 'decimal'),
        face: groupJson === shotsJson ? statistics : statisticsIn(groupJson, scoreMode),
      };
    } catch (error) {
      return { error: error instanceof Error ? error.message : String(error) };
    }
  }, [shotsJson, groupJson, rowsJson, scoreMode, movingWindow]);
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
    const answer = JSON.parse(metric_trend_json(JSON.stringify(points), movingWindow, trendMetric)) as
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
  const { statistics, decimal, face } = result;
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
  // The chart shows no unit, so a metric in tenths must show as a score.
  const trendUnit = unitOf(trendMetric);
  const half = (mean: number | null) => (mean === null ? null : shownValue(mean, trendUnit));
  const trendData: TrendData = metricTrend
    ? {
        window: metricTrend.window,
        points: metricTrend.points.map((point) => ({
          number: point.number,
          series: seriesOf.get(point.number) ?? 0,
          value: shownValue(point.value, trendUnit),
          moving: shownValue(point.moving_avg, trendUnit),
          cumulative: shownValue(point.cumulative_avg, trendUnit),
        })),
        first: half(metricTrend.first_half_mean),
        second: half(metricTrend.second_half_mean),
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
  const group = face.group;
  const traceGroup = face.trace_group;
  const info: [string, string, React.ReactNode][] = [
    ['n', t('stats.info.n'), String(statistics.shots)],
    ['total', t('stats.info.totals'), `${formatScore(total.total_tenths)} / ${total.total_int}`],
    [
      'average',
      t('stats.info.averages'),
      `${average(decimal.score?.mean_tenths)} / ${statistics.group.average_int == null ? '--' : statistics.group.average_int.toFixed(2)}`,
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
        direction: group.mpi_dir_deg == null ? '--' : directionText(group.mpi_dir_deg),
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
      traceGroup.ef_trace == null ? '--' : traceGroup.ef_trace.toFixed(2),
    ],
    ['aim_stability', t('stats.info.aimStability'), mm(traceGroup.aim_stability_mm)],
    ['aim_accuracy', t('stats.info.aimAccuracy'), mm(traceGroup.aim_accuracy_mm)],
    [
      'duration',
      t('stats.info.duration'),
      !statistics.timing
        ? '--'
        : statistics.timing.duration_s < 60
          ? t('stats.info.seconds', { value: statistics.timing.duration_s.toFixed(1) })
          : formatDuration(statistics.timing.duration_s),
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
      {faceName && <p className="stats-empty">{t('stats.scope.oneFace', { target: faceName })}</p>}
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
                {mm(group.extreme_spread_mm)}{' '}
                <small>{t('stats.meanRadius', { mm: mm(group.mean_radius_mm) })}</small>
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
          <TraceGroupTiles group={traceGroup} />
        </>
      )}
      <dl className="stats-info" aria-label={t('stats.info')}>
        {info
          .filter(([key]) => !tiles || !IN_TILES.has(key))
          .map(([key, name, value]) => (
            <div key={key} data-info={key}>
              <dt>{name}</dt>
              <dd>{value}</dd>
            </div>
          ))}
      </dl>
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
        <StatsTrend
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
                    { best: 'stats-best', worst: 'stats-worst', none: undefined }[
                      seriesMark(series.number, statistics) ?? 'none'
                    ]
                  }
                >
                  <td>
                    {namesPhase(series, statistics.series) && `${(series.run ?? 0) + 1}.`}
                    {series.kind === 'sighter' ? t('stats.sighterPrefix') : ''}
                    {series.series_index ?? series.number}
                    {!series.complete && <small> {t('stats.partial')}</small>}
                    {seriesMark(series.number, statistics) === 'best' && <small> {t('stats.bestTag')}</small>}
                    {seriesMark(series.number, statistics) === 'worst' && (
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
                  <td>{phaseText(phase.run, phases)}</td>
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
