import {
  correlation_json,
  group_summary_json,
  session_statistics_json,
  shot_direction_json,
} from '../../pkg/oosst_wasm';
import { formatMetricValue, metricDefinitions, type MetricValues } from '../analysisPreferences';
import { requestJson } from '../api';
import type { ExportSessionInput } from '../exports';
import { statisticsShotsJson } from '../GroupStatistics';
import { t } from '../i18n';
import { formatShotScore, formatTotal, type ScoreMode } from '../scoreMode';
import type { SessionStatistics } from '../sessionStatistics';
import { isSimulated } from '../progressData';
import { inputText } from '../sessionWords';
import { faceGroups, shotFace } from '../sessionFace';
import {
  countsAsZero,
  resultShots,
  seriesShots,
  seriesTitle,
  sessionStatistics,
  statisticsShots,
} from '../shotNumbers';
import type { PrintTarget } from '../tools/print/drawing';
import type { Shot, Target } from '../types';
import type { ReportFace, ReportInput, ReportShot } from './sessionReport';
import { noCorrelationText } from '../chartNumbers';
import { fixed } from '../decimalText';

/**
 * The report input from the core and the stored session (FR-PAR-015, A2):
 * statistics, groups, trend and correlation come from core calls; this
 * module only formats them.
 */

interface Group {
  mpi_x_mm: number | null;
  mpi_y_mm: number | null;
  extreme_spread_mm: number | null;
  extreme_spread_pair: [number, number] | null;
}

interface Correlation {
  n: number;
  r: number | null;
  slope: number | null;
  intercept: number | null;
}

function coreAnswer<T>(text: string): T | null {
  const parsed = JSON.parse(text) as { ok: true; result: T } | { ok: false };
  return parsed.ok ? parsed.result : null;
}

const mm = (value: number | null | undefined) => (value == null ? '--' : `${value.toFixed(1)} mm`);

/** The total in the score mode, and the other total after it: "95.3 (91)". */
function totalText(shots: Shot[], statistics: SessionStatistics, mode: ScoreMode): string {
  const other = mode === 'integer' ? 'decimal' : 'integer';
  // The integer statistics have no tenths, so the totals come from the decimal statistics.
  const total = mode === 'integer' ? sessionStatistics(shots) : statistics;
  return `${formatTotal(total, mode)} (${formatTotal(total, other)})`;
}

export interface ReportArgs {
  session: ExportSessionInput;
  target: Target;
  rows: { number: number; metrics: MetricValues }[];
  /** The metric columns of the shot tables. */
  metricKeys: string[];
  minN: number;
  version: string;
  /** The scores of the report: the score display of the browser (FR-SCO-010). */
  scoreMode: ScoreMode;
  /** The window of the score trend: `analysis.moving_average_window` (FR-MET-005). */
  trendWindow: number;
}

/** The mark of a shot outside its time window, with 0 when it counts as 0 (docs/12 §3.1). */
const windowMark = (shot: Shot) => (shot.out_of_window ? ` *${countsAsZero(shot) ? ' (0)' : ''}` : '');

export async function reportInput({
  session,
  target,
  rows,
  metricKeys,
  minN,
  version,
  scoreMode,
  trendWindow,
}: ReportArgs): Promise<ReportInput> {
  const { snapshot } = session;
  const statisticsOf = (shots: Shot[]) =>
    JSON.parse(
      session_statistics_json(
        statisticsShotsJson(shots),
        JSON.stringify(rows),
        undefined,
        scoreMode,
        trendWindow,
      ),
    ) as SessionStatistics;
  // The totals, the group and the graphs are the ones of the result (match
  // shots, else practice shots). The series tables also have the sighters.
  const counted = statisticsShots(snapshot.shots);
  const allSeries = statisticsOf(counted);
  const valid = resultShots(snapshot.shots);
  const statistics = statisticsOf(valid);
  const definitions = metricDefinitions();
  const metricsOf = new Map(rows.map((row) => [row.number, row.metrics]));
  const columns = metricKeys
    .map((key) => definitions.find((item) => item.key === key))
    .filter((item) => item !== undefined);

  const reportShot = (shot: Shot): ReportShot => {
    const direction = JSON.parse(shot_direction_json(shot.x_mm, shot.y_mm)) as { clock: number } | null;
    const metrics = metricsOf.get(shot.number) ?? {};
    return {
      number: String(shot.display_number ?? shot.number),
      time: (shot.t_us / 1_000_000).toFixed(1),
      score: formatShotScore(shot, scoreMode) + windowMark(shot),
      late: shot.out_of_window === true,
      direction: direction ? `${direction.clock}${t('unit.h')}` : '--',
      values: columns.map((column) => formatMetricValue(metrics[column.key], column.unit)),
      x_mm: shot.x_mm,
      y_mm: shot.y_mm,
    };
  };

  const reportFace = (face: Target): ReportFace => ({
    target: face as unknown as PrintTarget,
    projectile_mm: face.default_projectile_diameter_mm,
  });
  const faces = faceGroups(target, snapshot.faces, valid).map((face) => {
    const group = JSON.parse(group_summary_json(statisticsShotsJson(face.shots))) as Group;
    return {
      ...reportFace(face.target),
      shots: face.shots.map(reportShot),
      group: {
        mpi:
          group.mpi_x_mm != null && group.mpi_y_mm != null
            ? ([group.mpi_x_mm, group.mpi_y_mm] as [number, number])
            : null,
        spread: group.extreme_spread_pair,
        caption: t('report.groupCaption', {
          mpi:
            group.mpi_x_mm == null ? '--' : `(${fixed(group.mpi_x_mm, 1)}, ${fixed(group.mpi_y_mm ?? 0, 1)})`,
          spread: mm(group.extreme_spread_mm),
        }),
      },
    };
  });
  const phases = snapshot.summary?.phases;
  const series = seriesShots(counted, allSeries).map((members, index) => ({
    title: seriesTitle(allSeries.series[index], allSeries.series, phases),
    total: formatTotal(allSeries.series[index], scoreMode),
    shots: members.map(reportShot),
    face: reportFace(shotFace(target, snapshot.faces, members[0])),
  }));

  const trend = statistics.trend.points;
  const pairs = valid.flatMap((shot) => {
    const value = metricsOf.get(shot.number)?.aiming_time_s;
    return typeof value === 'number' ? [[value, shot.score_tenths / 10] as [number, number]] : [];
  });
  const correlation = coreAnswer<Correlation>(
    correlation_json(
      JSON.stringify(pairs.map((pair) => pair[0])),
      JSON.stringify(pairs.map((pair) => pair[1])),
      minN,
    ),
  );
  const xs = pairs.map((pair) => pair[0]);
  const line =
    correlation?.slope != null && correlation.intercept != null && xs.length
      ? ([Math.min(...xs), Math.max(...xs)].map((x) => [
          x,
          correlation.intercept! + correlation.slope! * x,
        ]) as [number, number][])
      : null;

  let notes: string[] = [];
  try {
    const answer = await requestJson<unknown>(
      `/api/v1/sessions/${encodeURIComponent(snapshot.session_id ?? '')}/annotations`,
    );
    if (Array.isArray(answer))
      notes = answer
        .filter((row): row is { text: string; client_name: string } => typeof row?.text === 'string')
        .map((row) => `${row.client_name}: ${row.text}`);
  } catch {
    notes = [t('report.notesUnavailable')];
  }

  return {
    title: snapshot.title,
    version,
    labels: {
      page: t('report.page'),
      info: t('report.section.info'),
      target: t('report.section.target'),
      outside: t('report.outside'),
      window: t('report.window'),
      series: t('report.section.series'),
      graphs: t('report.section.graphs'),
      trend: t('report.trend'),
      correlation: t('report.correlation'),
      shotNumber: t('report.shotNumber'),
      score: t('report.score'),
      notes: t('report.section.notes'),
      noNotes: t('report.noNotes'),
    },
    info: [
      [t('report.shooter'), session.shooterName ?? snapshot.shooter_id ?? '--'],
      [t('report.date'), new Date(session.started_utc).toLocaleString()],
      [t('report.discipline'), session.disciplineName ?? snapshot.discipline_id ?? '--'],
      [t('report.mode'), snapshot.preset_name ?? snapshot.preset_id ?? '--'],
      // The reader of the report cannot see that the shots are not real (FR-HIST-006).
      ...(isSimulated(snapshot)
        ? [[t('report.input'), inputText(snapshot.input_mode)] as [string, string]]
        : []),
      [t('report.target'), faces.map((face) => face.target.name).join(' · ')],
      [t('report.shots'), String(statistics.shots)],
      [t('report.total'), totalText(valid, statistics, scoreMode)],
      ...allSeries.series.map(
        (item) =>
          [seriesTitle(item, allSeries.series, phases), formatTotal(item, scoreMode)] as [string, string],
      ),
    ],
    faces,
    columns: [
      t('report.col.number'),
      t('report.col.time'),
      t('report.col.score'),
      t('report.col.direction'),
      ...columns.map((column) => column.short ?? column.label),
    ],
    series,
    trend: {
      points: trend.map((point, index) => [index + 1, point.score_tenths / 10]),
      average: trend.map((point, index) => [index + 1, point.moving_avg_tenths / 10]),
      caption: t('report.trendCaption', { window: statistics.trend.window }),
    },
    correlation: {
      points: pairs,
      line,
      caption:
        correlation && correlation.r != null
          ? t('report.correlationCaption', { r: fixed(correlation.r, 3), n: correlation.n })
          : noCorrelationText(pairs.length, minN),
      x: t('report.aimingTime'),
      y: t('report.score'),
    },
    notes,
  };
}
