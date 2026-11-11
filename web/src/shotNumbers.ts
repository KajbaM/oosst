/**
 * Shot numbers and series in the views (FR-SES-006, FR-SES-007). Views
 * show the display number of the session actor and key rows, links and
 * commands by the stable record number. Series come from the core.
 */
import { session_statistics_json } from '../pkg/oosst_wasm';
import { t } from './i18n';
import type { SessionStatistics } from './SessionStats';
import type { Shot } from './types';

export type SeriesStatistics = SessionStatistics['series'][number];

/**
 * The displayed shot number: renumbered by the station (docs/12 §4). The
 * record `number` stays the key of rows, links and commands (FR-SES-006).
 * `pad` adds the leading zero of the shot table.
 */
export function shotLabel(shot: Shot, pad = true): string {
  if (shot.status === 'deleted') return '—';
  const number = String(shot.display_number ?? shot.number);
  const text = pad ? number.padStart(2, '0') : number;
  return shot.kind === 'sighter' ? `S${text}` : text;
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
  statistics.trend.points.forEach((point, index) => {
    const shot = shots[index];
    if (shot) groups[point.series - 1]?.push(shot);
  });
  return groups;
}

/** The title of a series: "Series 2", or "Sighter series 1" for sighters. */
export function seriesTitle(series: SeriesStatistics): string {
  const index = series.series_index ?? series.number;
  return series.kind === 'sighter' ? `Sighter series ${index}` : `Series ${index}`;
}
