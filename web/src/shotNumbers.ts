/**
 * Shot numbers and series in the views (FR-SES-006, FR-SES-007). Views
 * show the display number of the session actor and key rows, links and
 * commands by the stable record number. Series come from the core.
 */
import { result_shot_kind, session_statistics_json, shot_counts_in_statistics } from '../pkg/oosst_wasm';
import { t } from './i18n';
import type { SessionStatistics } from './sessionStatistics';
import type { SessionSummary, Shot } from './types';

export type SeriesStatistics = SessionStatistics['series'][number];

/**
 * True for the match shot after which the core emitted an elimination
 * point (FR-MOD-006). `points` holds the match shot numbers of the
 * session snapshot.
 */
export function endsElimination(shot: Shot, points: readonly number[]): boolean {
  return (
    shot.kind === 'match' &&
    shot.status !== 'deleted' &&
    shot.display_number != null &&
    points.includes(shot.display_number)
  );
}

/**
 * The shots that count in totals and statistics (FR-SES-005). The core
 * rule decides: deleted, unscored and excluded shots do not count. They
 * stay in the shot list.
 */
export function statisticsShots(shots: Shot[]): Shot[] {
  return shots.filter((shot) => shot_counts_in_statistics(shot.status ?? 'valid'));
}

/**
 * The shots of the result of a session (FR-SCO-005): its match shots, else
 * its practice shots. The core rule decides. Sighters are not in the
 * result; a session with only sighters shows its sighters.
 */
export function resultShots(shots: Shot[]): Shot[] {
  const valid = statisticsShots(shots).filter((shot) => shot.kind !== 'calibration');
  const kindOf = (shot: Shot) => shot.kind ?? 'practice';
  const kind = result_shot_kind(JSON.stringify(valid.map(kindOf)));
  return kind ? valid.filter((shot) => kindOf(shot) === kind) : valid;
}

/**
 * The displayed shot number: renumbered by the station (docs/12 §4). The
 * record `number` stays the key of rows, links and commands (FR-SES-006).
 * `pad` adds the leading zero of the shot table.
 */
export function shotLabel(shot: Shot, pad = true): string {
  if (shot.status === 'deleted') return '—';
  const number = String(shot.display_number ?? shot.number);
  const text = pad ? number.padStart(2, '0') : number;
  return shot.kind === 'sighter' ? t('shot.sighterNumber', { text }) : text;
}

/** The label of the shot with record number `number` in `shots`, else the number. */
export function recordLabel(shots: Shot[], number: number, pad = true): string {
  const shot = shots.find((candidate) => candidate.number === number);
  return shot ? shotLabel(shot, pad) : String(number);
}

/** Session time of a shot as mm:ss.s. */
export function shotTime(tUs: number): string {
  const tenths = Math.floor(tUs / 100_000);
  const seconds = Math.floor(tenths / 10);
  const minutes = String(Math.floor(seconds / 60)).padStart(2, '0');
  return `${minutes}:${String(seconds % 60).padStart(2, '0')}.${tenths % 10}`;
}

/**
 * The accessible name of a shot row (FR-SES-006): "shot 3", or for a
 * deleted row, which has no display number, "deleted shot at 00:12.3".
 */
export function shotName(shot: Shot): string {
  return shot.status === 'deleted'
    ? t('shot.deletedName', { time: shotTime(shot.t_us) })
    : t('shot.name', { label: shotLabel(shot, false) });
}

/**
 * Core statistics of `shots` in shot order (FR-MET-005). Series follow the
 * session actor's `series_index`; shots without it use the core default
 * series size (FR-SES-007, A3).
 */
export function sessionStatistics(shots: Shot[]): SessionStatistics {
  return JSON.parse(session_statistics_json(JSON.stringify(shots), '')) as SessionStatistics;
}

/**
 * The shots of each core series, in series order. The core gives the
 * series of each shot (`trend.points[].series`), so the UI never derives
 * a series from the record number (A2).
 */
export function seriesShots(shots: Shot[], statistics: SessionStatistics): Shot[][] {
  const groups = statistics.series.map((): Shot[] => []);
  // By record number: the statistics leave out the calibration shots.
  const byNumber = new Map(shots.map((shot) => [shot.number, shot]));
  statistics.trend.points.forEach((point) => {
    const shot = byNumber.get(point.number);
    if (shot) groups[point.series - 1]?.push(shot);
  });
  return groups;
}

/**
 * True when more than one phase run of `all` has a series of this kind. The
 * series index starts again in each run, so it does not name one series.
 */
export function namesPhase(series: SeriesStatistics, all: SeriesStatistics[]): boolean {
  return all.some((other) => other.kind === series.kind && (other.run ?? 0) !== (series.run ?? 0));
}

/** The phases that the session started, in time order. A target change is not in the list. */
export type Phases = Pick<SessionSummary['phases'][number], 'run' | 'label'>[];

/**
 * The number of the phase of the engine run `run`, from 1. The engine counts
 * the break of a target change as a run, but it is not a phase of the
 * preset. So the number is the position in `phases`. A session without a
 * summary has only the run.
 */
export function phaseNumber(run: number, phases: Phases): number {
  const index = phases.findIndex((phase) => phase.run === run);
  return (index < 0 ? run : index) + 1;
}

/**
 * The number and the name of the phase of the engine run `run`, for example
 * "2 (Match)". Two phases of a session can have the same name. A session
 * without a summary has only the number.
 */
export function phaseText(run: number, phases: Phases): string {
  const label = phases.find((phase) => phase.run === run)?.label;
  const number = phaseNumber(run, phases);
  return label ? t('stats.phaseName', { phase: number, label }) : String(number);
}

/**
 * The title of a series: "Series 2", or "Sighter series 1" for sighters.
 * With series of the same kind in more phases of `all`, the title has the
 * phase too: "Phase 3, Match series 1". With the `phases` of the session
 * summary, it has the name of the phase: "Phase 3 (Precision stage), Match series 1".
 * `named` false leaves out the name, for a place with little space.
 */
export function seriesTitle(
  series: SeriesStatistics,
  all: SeriesStatistics[],
  phases: Phases = [],
  named = true,
): string {
  const index = series.series_index ?? series.number;
  if (namesPhase(series, all))
    return t('stats.scope.series', {
      phase: named ? phaseText(series.run ?? 0, phases) : phaseNumber(series.run ?? 0, phases),
      kind: t(`shot.kind.${series.kind ?? 'practice'}`),
      index,
    });
  return series.kind === 'sighter' ? t('shot.sighterSeries', { index }) : t('shot.series', { index });
}

/**
 * The record number of the previous (`-1`) or next (`1`) shot for the
 * History replay (FR-REP-002). The order is the time order of the valid
 * shots; deleted shots are skipped. With no current shot, Next gives the
 * first shot. Returns null at the ends.
 */
export function adjacentShot(shots: Shot[], current: number | null, direction: -1 | 1): number | null {
  const order = [...shots].sort((a, b) => a.t_us - b.t_us || a.number - b.number);
  const index = order.findIndex((shot) => shot.number === current);
  if (index < 0 && direction === -1) return null;
  for (let at = index + direction; at >= 0 && at < order.length; at += direction)
    if (order[at].status !== 'deleted') return order[at].number;
  return null;
}

/** The policy `zero` took the score of a shot out of the totals (docs/12 §3.1). */
export const countsAsZero = (shot: Shot) => shot.counted_tenths === 0 && shot.score_tenths > 0;
