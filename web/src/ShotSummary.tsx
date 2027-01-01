import { Fragment, memo, useMemo } from 'react';
import { shot_direction_json } from '../pkg/oosst_wasm';
import { formatMetricValue, type MetricCollection } from './analysisPreferences';
import { directionText } from './decimalText';
import { formatShotScore, formatTotal, type ScoreMode } from './scoreMode';
import type { SessionStatistics } from './sessionStatistics';
import { sessionClock } from './sessionWords';
import { t, tCount } from './i18n';
import {
  endsElimination,
  resultShots,
  seriesShots,
  type SeriesStatistics,
  seriesTitle,
  sessionStatistics,
  shotLabel,
  statisticsShots,
  type Phases,
} from './shotNumbers';
import type { Shot } from './types';
import './ShotSummary.css';

export interface ShotDirection {
  direction_deg: number;
  clock: number;
  arrow: string;
  arrow_index: number;
}

/** Direction of a shot from the core (docs/11 `dir`, docs/10 §2). */
export function shotDirection(shot: { x_mm: number; y_mm: number }): ShotDirection | null {
  return JSON.parse(shot_direction_json(shot.x_mm, shot.y_mm)) as ShotDirection | null;
}

/** Score band class of the dot colours (docs/13 §10.2 score zones). */
function scoreBand(scoreInt: number): string {
  return scoreInt >= 10 ? 'band-10' : scoreInt >= 6 ? `band-${scoreInt}` : 'band-low';
}

/**
 * The core statistics of the result shots (FR-SCO-005) and the current
 * series: the core series of the newest shot (FR-SES-007), never a series
 * from the record number. Excluded and unscored shots keep their dot, but
 * they are not in a total (FR-SES-005).
 */
function currentSeries(
  shots: Shot[],
  phases?: Phases,
): {
  stats: SessionStatistics;
  title: string;
  /** The totals of the series; undefined when no shot of it counts. */
  series: SeriesStatistics | undefined;
  seriesShots: Shot[];
} {
  const all = sessionStatistics(shots);
  const index = (all.trend.points.at(-1)?.series ?? 0) - 1;
  const members = seriesShots(shots, all)[index] ?? [];
  return {
    stats: sessionStatistics(resultShots(shots)),
    title: all.series[index]
      ? seriesTitle(all.series[index], all.series, phases, false)
      : t('shot.firstSeries'),
    series: sessionStatistics(statisticsShots(members)).series[0],
    seriesShots: members,
  };
}

interface Props {
  shots: Shot[];
  /** The phases of the session summary, for the phase number of a series. */
  phases?: Phases;
  metrics: MetricCollection | null;
  mode: ScoreMode;
  /** Match shot numbers with an elimination point after them (FR-MOD-006). */
  eliminationPoints?: number[];
}

const NO_POINTS: number[] = [];

/**
 * Last-shot card and series strip (FR-LIVE-003, docs/13 §5.1): the score
 * with the X badge, the direction arrow and clock position, the key metrics
 * T, 10.0, S1 and DA, and the current series as dots coloured by score.
 */
const ShotSummary = memo(function ShotSummary({
  shots,
  phases,
  metrics,
  mode,
  eliminationPoints = NO_POINTS,
}: Props) {
  const { stats, title, series, seriesShots } = useMemo(() => currentSeries(shots, phases), [shots, phases]);
  const last = shots.at(-1);
  const direction = last ? shotDirection(last) : null;
  const row = last ? metrics?.rows.find((candidate) => candidate.number === last.number)?.metrics : undefined;
  const keyMetrics = [
    { key: 'aiming_time_s', label: t('shot.t'), unit: 's' },
    { key: 'p10_0', label: '10.0', unit: '%' },
    { key: 's1_mm_s', label: t('shot.s1'), unit: 'mm/s' },
    { key: 'da_mm', label: t('shot.da'), unit: 'mm' },
  ];
  return (
    <section className="shot-summary" aria-label={t('shot.lastShotSeries')}>
      <div className="last-shot-card" aria-label={t('shot.lastShot')}>
        <span className="last-shot-score" data-score={last ? formatShotScore(last, mode) : ''}>
          {last ? formatShotScore(last, mode) : '--'}
        </span>
        <span className="last-shot-meta">
          <span className="last-shot-number">{last ? `#${shotLabel(last)}` : t('shot.noShot')}</span>
          {last?.inner_ten && <span className="x-badge">{t('shot.x')}</span>}
          {last?.pos_approx && (
            <span className="approx-mark" title={t('shot.approxTitle')}>
              {t('shot.approxMark')}
            </span>
          )}
          {direction && (
            <span
              className="last-shot-direction"
              title={t('shot.directionOClock', {
                direction_deg: directionText(direction.direction_deg),
                clock: direction.clock,
              })}
              data-arrow-index={direction.arrow_index}
            >
              <span className="direction-arrow" aria-hidden="true">
                {direction.arrow}
              </span>
              {direction.clock}
              {t('unit.h')}
            </span>
          )}
        </span>
        <dl className="last-shot-metrics">
          {keyMetrics.map((metric) => (
            <div key={metric.key}>
              <dt>{metric.label}</dt>
              <dd data-metric={metric.key}>{formatMetricValue(row?.[metric.key], metric.unit)}</dd>
            </div>
          ))}
        </dl>
      </div>
      <div className="series-strip" aria-label={t('shot.seriesStrip')}>
        <span className="series-title">{title}</span>
        {/* One dot per shot of the core series; the planned size is not known here. */}
        <span
          className="series-dots"
          aria-label={tCount('shot.seriesShots', seriesShots.length, {
            count: seriesShots.length,
          })}
        >
          {seriesShots.map((shot) => (
            <Fragment key={shot.number}>
              <i
                className={`series-dot ${scoreBand(shot.score_int)}`}
                title={`${shotLabel(shot, false)}: ${formatShotScore(shot, mode)}`}
              />
              {endsElimination(shot, eliminationPoints) && (
                <i
                  className="elimination-marker"
                  role="img"
                  aria-label={t('elimination.marker', { number: shot.display_number ?? 0 })}
                  title={t('elimination.marker', { number: shot.display_number ?? 0 })}
                />
              )}
            </Fragment>
          ))}
        </span>
        <span className="series-count">{seriesShots.length}</span>
        <dl className="series-totals">
          <div>
            <dt>{t('shot.seriesHeading')}</dt>
            <dd data-total="series">{series ? formatTotal(series, mode) : '--'}</dd>
          </div>
          <div>
            <dt>{t('shot.total')}</dt>
            <dd data-total="session">{stats.shots ? formatTotal(stats, mode) : '--'}</dd>
          </div>
          <div>
            <dt>{t('shot.avg')}</dt>
            <dd data-total="average">
              {stats.score
                ? mode === 'integer'
                  ? stats.score.mean_int.toFixed(2)
                  : (stats.score.mean_tenths / 10).toFixed(2)
                : '--'}
            </dd>
          </div>
          <div>
            <dt>{t('shot.x')}</dt>
            <dd data-total="inner">{stats.inner_tens}</dd>
          </div>
        </dl>
      </div>
    </section>
  );
});

export default ShotSummary;

interface DistanceProps {
  shots: Shot[];
  /** The phases of the session summary, for the phase number of a series. */
  phases?: Phases;
  mode: ScoreMode;
  elapsedUs: number;
}

/** Distance mode panel (FR-LIVE-004): giant last score, series total and timer. */
export function DistancePanel({ shots, phases, mode, elapsedUs }: DistanceProps) {
  const { stats, title, series } = useMemo(() => currentSeries(shots, phases), [shots, phases]);
  const last = shots.at(-1);
  const direction = last ? shotDirection(last) : null;
  return (
    <section className="distance-panel" aria-label={t('shot.distanceView')}>
      <div className="distance-score" data-score={last ? formatShotScore(last, mode) : ''}>
        {last ? formatShotScore(last, mode) : '--'}
        {direction && (
          <span className="distance-arrow" aria-hidden="true">
            {direction.arrow}
          </span>
        )}
      </div>
      <dl className="distance-figures">
        <div>
          <dt>{title}</dt>
          <dd>{series ? formatTotal(series, mode) : '--'}</dd>
        </div>
        <div>
          <dt>{t('shot.total')}</dt>
          <dd>{stats.shots ? formatTotal(stats, mode) : '--'}</dd>
        </div>
        <div>
          <dt>{t('shot.time')}</dt>
          <dd>{sessionClock(elapsedUs)}</dd>
        </div>
      </dl>
    </section>
  );
}
