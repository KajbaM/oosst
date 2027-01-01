import { Fragment, useMemo } from 'react';
import { group_summary_json, session_statistics_json } from '../pkg/oosst_wasm';
import {
  formatMetric,
  formatMetricValue,
  metricDefinitions,
  type MetricCollection,
} from './analysisPreferences';
import { t, tCount } from './i18n';
import type { SessionStatistics, TraceGroupStatistics } from './sessionStatistics';
import { resultShots, seriesShots, seriesTitle, type Phases } from './shotNumbers';
import { shotsOnFace } from './sessionFace';
import type { Shot, Snapshot } from './types';
import { fixed } from './decimalText';

type GroupValues = SessionStatistics['group'];

/** A length in mm with one decimal, or "--" when the core has no value. */
export const formatMm = (value: number | null | undefined) =>
  value == null ? '--' : `${value.toFixed(1)} ${t('stats.unit.mm')}`;

const mm = (value: number | null | undefined) => (value == null ? '--' : fixed(value, 1));

/**
 * The shot fields of the core statistics input, as JSON. Live parents pass
 * new arrays on every poll, so the JSON text is the memo key.
 */
export function statisticsShotsJson(shots: Shot[]): string {
  return JSON.stringify(
    shots.map(
      ({
        number,
        t_us,
        x_mm,
        y_mm,
        score_int,
        score_tenths,
        counted_int,
        counted_tenths,
        inner_ten,
        kind,
        run,
        series_index,
        series_size,
      }) => ({
        number,
        t_us,
        x_mm,
        y_mm,
        score_int,
        score_tenths,
        counted_int,
        counted_tenths,
        inner_ten,
        kind,
        run,
        series_index,
        series_size,
      }),
    ),
  );
}

/**
 * The trace group values of the core (FR-MET-004, docs/11 §4): `ef_trace`,
 * `aim_stability` and `aim_accuracy` of the shots in scope. The UI only
 * formats them (A2).
 */
export function TraceGroupTiles({ group }: { group: TraceGroupStatistics }) {
  return (
    <dl
      className="stats-tiles stats-trace-group"
      aria-label={t('stats.traceGroup.label')}
      data-trace-shots={group.shots}
      title={tCount('stats.traceGroup.shots', group.shots, { count: group.shots })}
    >
      <div data-stat="ef-trace">
        <dt>{t('stats.traceGroup.ef')}</dt>
        <dd>{group.ef_trace == null ? '--' : group.ef_trace.toFixed(2)}</dd>
      </div>
      <div data-stat="aim-stability">
        <dt>{t('stats.traceGroup.stability')}</dt>
        <dd>{formatMm(group.aim_stability_mm)}</dd>
      </div>
      <div data-stat="aim-accuracy">
        <dt>{t('stats.traceGroup.accuracy')}</dt>
        <dd>{formatMm(group.aim_accuracy_mm)}</dd>
      </div>
    </dl>
  );
}

/** Mean, SD and range of each registered per-shot metric (docs/11 §4 `avg_<metric>`). */
export function MetricAveragesTable({
  metrics,
  loading,
}: {
  metrics: SessionStatistics['metrics'];
  /** The metric rows are not loaded yet. */
  loading: boolean;
}) {
  const definitions = useMemo(() => new Map(metricDefinitions().map((metric) => [metric.key, metric])), []);
  const rows = metrics.filter((metric) => definitions.has(metric.key));
  return (
    <div className="stats-table-scroll">
      <table className="stats-table" aria-label={t('stats.metrics.label')}>
        <thead>
          <tr>
            <th>{t('stats.metrics.metric')}</th>
            <th>{t('stats.metrics.mean')}</th>
            <th>{t('stats.metrics.range')}</th>
            <th>{t('stats.metrics.n')}</th>
          </tr>
        </thead>
        <tbody>
          {rows.map((metric) => {
            const definition = definitions.get(metric.key);
            const unit = definition?.unit ?? '';
            return (
              <tr key={metric.key} data-metric={metric.key}>
                <td>{definition?.label ?? metric.key}</td>
                <td>
                  {formatMetric(metric.mean, unit)}
                  {metric.sd !== null && <small> ± {formatMetricValue(metric.sd, unit)}</small>}
                </td>
                <td>
                  {formatMetricValue(metric.min, unit)} – {formatMetricValue(metric.max, unit)}
                </td>
                <td>{metric.n}</td>
              </tr>
            );
          })}
          {rows.length === 0 && (
            <tr>
              <td colSpan={4}>{loading ? t('stats.metrics.loading') : t('stats.metrics.empty')}</td>
            </tr>
          )}
        </tbody>
      </table>
    </div>
  );
}

function GroupRow({
  scope,
  label,
  group,
}: {
  scope: 'series' | 'session';
  label: string;
  group: GroupValues;
}) {
  return (
    <tr data-scope={scope}>
      <td>{label}</td>
      <td data-col="shots">{group.shots}</td>
      <td data-col="mpi">
        {mm(group.mpi_x_mm)} / {mm(group.mpi_y_mm)}
      </td>
      <td data-col="es">{mm(group.extreme_spread_mm)}</td>
      <td data-col="mr">{mm(group.mean_radius_mm)}</td>
      <td data-col="r50">{mm(group.r50_mm)}</td>
      <td data-col="sd">
        {mm(group.sd_x_mm)} / {mm(group.sd_y_mm)}
      </td>
    </tr>
  );
}

/**
 * The statistics of the end-of-session summary (FR-SES-004, docs/12 §7):
 * group statistics per series and for the session, the trace group values
 * and the metric averages. The core computes every value through WASM
 * (A2): the session from `session_statistics_json`, each series from
 * `group_summary_json` over the shots of that core series.
 */
export function SummaryStatistics({
  shots,
  metrics,
  phases,
  faces,
}: {
  shots: Shot[];
  metrics: MetricCollection | null;
  phases: Phases;
  /** The targets of a session with a target swap: each has its own group. */
  faces?: Snapshot['faces'];
}) {
  const shotsJson = statisticsShotsJson(shots);
  // The session row has the result shots, as the totals (FR-SCO-005).
  const counted = resultShots(shots);
  const resultJson = statisticsShotsJson(counted);
  const facesJson = JSON.stringify(
    (faces ?? [])
      .map((face) => ({
        name: face.target.name,
        shots: statisticsShotsJson(shotsOnFace(counted, faces, face.target_id)),
      }))
      .filter((face) => face.shots !== '[]'),
  );
  const rowsJson = metrics ? JSON.stringify(metrics.rows) : '';
  const result = useMemo(() => {
    try {
      const all = JSON.parse(session_statistics_json(shotsJson, rowsJson)) as SessionStatistics;
      const statisticsOf = (json: string) =>
        JSON.parse(session_statistics_json(json, rowsJson)) as SessionStatistics;
      const statistics = statisticsOf(resultJson);
      const used = JSON.parse(facesJson) as { name: string; shots: string }[];
      const groups =
        used.length > 1
          ? used.map((face) => ({ name: face.name, statistics: statisticsOf(face.shots) }))
          : [{ name: null, statistics }];
      const scoped = JSON.parse(shotsJson) as Shot[];
      const series = seriesShots(scoped, all).map(
        (members) => JSON.parse(group_summary_json(JSON.stringify(members))) as GroupValues,
      );
      return { statistics, groups, all: all.series, series };
    } catch (error) {
      return { error: error instanceof Error ? error.message : String(error) };
    }
  }, [shotsJson, resultJson, facesJson, rowsJson]);
  if (!('statistics' in result) || !result.statistics) {
    return (
      <div className="settings-warning" role="alert">
        {t('summary.statistics.error', { message: result.error ?? '' })}
      </div>
    );
  }
  return (
    <section className="session-stats summary-statistics" aria-label={t('summary.statistics.label')}>
      <div className="stats-table-scroll">
        <table className="stats-table" aria-label={t('summary.groups.label')}>
          <thead>
            <tr>
              <th>{t('summary.groups.scope')}</th>
              <th>{t('summary.groups.shots')}</th>
              <th>{t('summary.groups.mpi')}</th>
              <th>{t('summary.groups.es')}</th>
              <th>{t('summary.groups.mr')}</th>
              <th>{t('summary.groups.r50')}</th>
              <th>{t('summary.groups.sd')}</th>
            </tr>
          </thead>
          <tbody>
            {result.series.map((group, index) => (
              <GroupRow
                key={index}
                scope="series"
                label={seriesTitle(result.all[index], result.all, phases)}
                group={group}
              />
            ))}
            {result.groups.map(({ name, statistics }) => (
              <GroupRow
                key={name}
                scope="session"
                label={
                  name === null
                    ? t('summary.groups.session')
                    : t('summary.groups.sessionFace', { target: name })
                }
                group={statistics.group}
              />
            ))}
          </tbody>
        </table>
      </div>
      {result.groups.map(({ name, statistics }) => (
        <Fragment key={name}>
          {name !== null && <p className="stats-empty">{name}</p>}
          <TraceGroupTiles group={statistics.trace_group} />
        </Fragment>
      ))}
      <MetricAveragesTable metrics={result.statistics.metrics} loading={!metrics} />
    </section>
  );
}
