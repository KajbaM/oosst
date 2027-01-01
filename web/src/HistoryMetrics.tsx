import { useMemo } from 'react';
import { formatMetric, metricDefinitions, type MetricValues } from './analysisPreferences';
import { t } from './i18n';
import { brushMetrics, type BrushWindow } from './laneData';
import type { ShotDetail } from './recordedShot';
import type { Target } from './types';
import { fixed } from './decimalText';

const metric = (value: number | null | undefined, unit = ' mm') =>
  value == null ? '--' : `${fixed(value, 2)}${unit}`;

/** The metrics of the selected shot, and what limits them (FR-MET-001). */
export function ShotMetrics({ metrics, visible }: { metrics: MetricValues; visible: readonly string[] }) {
  const columns = metricDefinitions().filter((metric) => visible.includes(metric.key));
  return (
    <>
      {columns.length > 0 && (
        <dl className="analysis-stats" aria-label={t('history.selectedShotMetrics')}>
          {columns.map((metric) => (
            <div key={metric.key}>
              <dt>{metric.label}</dt>
              <dd>{formatMetric(metrics[metric.key], metric.unit)}</dd>
            </div>
          ))}
        </dl>
      )}
      {metrics.low_coverage === true && (
        <div className="calibration-warning" role="status">
          {t('history.lowMetricCoverage', {
            formatMetric: formatMetric(metrics.coverage_pct, '%'),
          })}
        </div>
      )}
      {metrics.recoil === true && columns.some((metric) => metric.analyzer === 'core.follow_through') && (
        <p className="detection-note">{t('history.recoilShot')}</p>
      )}
    </>
  );
}

/** The metrics of the time window that the user selected in the lanes (FR-MET-010). */
export function BrushMetrics({
  shot,
  target,
  settings,
  brush,
  onClear,
}: {
  shot: ShotDetail;
  target: Target | null;
  settings: unknown;
  brush: BrushWindow;
  onClear: () => void;
}) {
  const windowMetrics = useMemo(
    () => target && brushMetrics(shot.points, target, brush, settings),
    [brush, shot, target, settings],
  );
  return (
    <section className="brush-metrics" aria-label={t('lanes.brush')}>
      <header>
        <h3>{t('lanes.brush')}</h3>
        <span>
          {t('lanes.brushRange', {
            from: ((brush.from_us - shot.shot.t_us) / 1_000_000).toFixed(2),
            to: ((brush.to_us - shot.shot.t_us) / 1_000_000).toFixed(2),
          })}
        </span>
        <button className="button button-secondary" onClick={onClear}>
          {t('lanes.clearBrush')}
        </button>
      </header>
      {windowMetrics && windowMetrics.covered_ms > 0 ? (
        <dl className="analysis-stats">
          <div>
            <dt>{t('lanes.meanDistance')}</dt>
            <dd>{formatMetric(windowMetrics.mean_distance_mm, 'mm')}</dd>
          </div>
          <div>
            <dt>{t('lanes.inTen')}</dt>
            <dd>{formatMetric(windowMetrics.p10_pct, '%')}</dd>
          </div>
          <div>
            <dt>{t('lanes.meanSpeed')}</dt>
            <dd>{formatMetric(windowMetrics.speed_mm_s, 'mm/s')}</dd>
          </div>
          <div>
            <dt>{t('lanes.length')}</dt>
            <dd>{formatMetric(windowMetrics.length_mm, 'mm')}</dd>
          </div>
        </dl>
      ) : (
        <p className="history-empty">{t('lanes.noSamples')}</p>
      )}
    </section>
  );
}

/** The recorded samples of the selected shot, and a note when they do not cover the time before it. */
export function TraceQuality({ analysis, raw }: { analysis: ShotDetail['analysis']; raw: boolean }) {
  return (
    <>
      {raw && (
        <dl className="analysis-stats" aria-label={t('history.shotTraceAnalysis')}>
          <div>
            <dt>{t('history.recordedSamples')}</dt>
            <dd>{analysis.samples}</dd>
          </div>
          <div>
            <dt>{t('history.distanceCenter')}</dt>
            <dd>{metric(analysis.distance_mm)}</dd>
          </div>
          <div>
            <dt>{t('history.preShotCoverage1')}</dt>
            <dd>{analysis.pre_shot_coverage_pct.toFixed(1)}%</dd>
          </div>
          <div>
            <dt>{t('history.rawPathLast1')}</dt>
            <dd>{metric(analysis.raw_path_1s_mm)}</dd>
          </div>
          <div>
            <dt>{t('history.rawSpeedLast1')}</dt>
            <dd>{metric(analysis.raw_speed_1s_mm_s, ' mm/s')}</dd>
          </div>
          <div>
            <dt>{t('history.timeWeightedAimX')}</dt>
            <dd>
              {metric(analysis.average_aim_x_mm)} / {metric(analysis.average_aim_y_mm)}
            </dd>
          </div>
          <div>
            <dt>{t('history.releaseDeviation')}</dt>
            <dd>{metric(analysis.release_deviation_mm)}</dd>
          </div>
        </dl>
      )}
      {analysis.pre_shot_coverage_pct < 80 && (
        <div className="calibration-warning" role="status">
          {t('history.limitedPreShotCoverage', {
            pre_shot_coverage_pct: analysis.pre_shot_coverage_pct.toFixed(1),
          })}
        </div>
      )}
    </>
  );
}
