import { memo, useMemo } from 'react';
import { session_statistics_json, shot_direction_json } from '../pkg/oosst_wasm';
import { formatMetricValue, type MetricCollection } from './analysisPreferences';
import { formatShotScore, formatTotal, type ScoreMode } from './scoreMode';
import type { SessionStatistics } from './SessionStats';
import type { Shot } from './types';
import './ShotSummary.css';

/** Shots per series (the core `DEFAULT_SERIES_SIZE`). */
const SERIES_SIZE = 10;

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

function statistics(shots: Shot[]): SessionStatistics {
  return JSON.parse(session_statistics_json(JSON.stringify(shots), '', SERIES_SIZE)) as SessionStatistics;
}

interface Props {
  shots: Shot[];
  metrics: MetricCollection | null;
  mode: ScoreMode;
}

/**
 * Last-shot card and series strip (FR-LIVE-003, docs/13 §5.1): the score
 * with the X badge, the direction arrow and clock position, the key metrics
 * T, 10.0, S1 and DA, and the current series as dots coloured by score.
 */
const ShotSummary = memo(function ShotSummary({ shots, metrics, mode }: Props) {
  const stats = useMemo(() => statistics(shots), [shots]);
  const last = shots.at(-1);
  const direction = last ? shotDirection(last) : null;
  const row = last ? metrics?.rows.find((candidate) => candidate.number === last.number)?.metrics : undefined;
  const seriesIndex = last ? Math.floor((last.number - 1) / SERIES_SIZE) : 0;
  const series = stats.series[seriesIndex];
  const seriesShots = shots.filter((shot) => Math.floor((shot.number - 1) / SERIES_SIZE) === seriesIndex);
  const keyMetrics = [
    { key: 'aiming_time_s', label: 'T', unit: 's' },
    { key: 'p10_0', label: '10.0', unit: '%' },
    { key: 's1_mm_s', label: 'S1', unit: 'mm/s' },
    { key: 'da_mm', label: 'DA', unit: 'mm' },
  ];
  return (
    <section className="shot-summary" aria-label="Last shot and series">
      <div className="last-shot-card" aria-label="Last shot">
        <span className="last-shot-score" data-score={last ? formatShotScore(last, mode) : ''}>
          {last ? formatShotScore(last, mode) : '--'}
        </span>
        <span className="last-shot-meta">
          <span className="last-shot-number">{last ? `#${last.number}` : 'No shot'}</span>
          {last?.inner_ten && <span className="x-badge">X</span>}
          {direction && (
            <span
              className="last-shot-direction"
              title={`Direction ${direction.direction_deg.toFixed(0)}°, ${direction.clock} o'clock`}
              data-arrow-index={direction.arrow_index}
            >
              <span className="direction-arrow" aria-hidden="true">
                {direction.arrow}
              </span>
              {direction.clock}h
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
      <div className="series-strip" aria-label="Series strip">
        <span className="series-title">Series {seriesIndex + 1}</span>
        <span className="series-dots" aria-label={`${seriesShots.length} of ${SERIES_SIZE} shots`}>
          {Array.from({ length: SERIES_SIZE }, (_, index) => {
            const shot = seriesShots[index];
            return (
              <i
                key={index}
                className={shot ? `series-dot ${scoreBand(shot.score_int)}` : 'series-dot empty'}
                title={shot ? `${shot.number}: ${formatShotScore(shot, mode)}` : undefined}
              />
            );
          })}
        </span>
        <span className="series-count">
          {seriesShots.length}/{SERIES_SIZE}
        </span>
        <dl className="series-totals">
          <div>
            <dt>Series</dt>
            <dd data-total="series">{series ? formatTotal(series, mode) : '--'}</dd>
          </div>
          <div>
            <dt>Total</dt>
            <dd data-total="session">{stats.shots ? formatTotal(stats, mode) : '--'}</dd>
          </div>
          <div>
            <dt>Avg</dt>
            <dd data-total="average">
              {stats.score
                ? mode === 'integer'
                  ? stats.score.mean_int.toFixed(2)
                  : (stats.score.mean_tenths / 10).toFixed(2)
                : '--'}
            </dd>
          </div>
          <div>
            <dt>X</dt>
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
  mode: ScoreMode;
  elapsedUs: number;
}

/** Distance mode panel (FR-LIVE-004): giant last score, series total and timer. */
export function DistancePanel({ shots, mode, elapsedUs }: DistanceProps) {
  const stats = useMemo(() => statistics(shots), [shots]);
  const last = shots.at(-1);
  const series = last ? stats.series[Math.floor((last.number - 1) / SERIES_SIZE)] : undefined;
  const direction = last ? shotDirection(last) : null;
  const seconds = Math.floor(elapsedUs / 1_000_000);
  return (
    <section className="distance-panel" aria-label="Distance view">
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
          <dt>Series {last ? Math.floor((last.number - 1) / SERIES_SIZE) + 1 : 1}</dt>
          <dd>{series ? formatTotal(series, mode) : '--'}</dd>
        </div>
        <div>
          <dt>Total</dt>
          <dd>{stats.shots ? formatTotal(stats, mode) : '--'}</dd>
        </div>
        <div>
          <dt>Time</dt>
          <dd>
            {String(Math.floor(seconds / 60)).padStart(2, '0')}:{String(seconds % 60).padStart(2, '0')}
          </dd>
        </div>
      </dl>
    </section>
  );
}
