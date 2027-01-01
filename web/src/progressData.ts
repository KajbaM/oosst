/**
 * Inputs of the History progress view (FR-HIST-002…004): the entries of
 * `GET /api/v1/history/progress` (docs/17) for the sessions that pass the
 * History filters.
 */
import { localDay } from './historyScope';
import type { ScoreMode } from './scoreMode';

export interface ProgressEntry {
  id: string;
  title: string;
  date: string;
  /** ISO-8601 UTC start time of the session. */
  started_utc: string;
  shooter_id: string | null;
  discipline_id: string | null;
  preset_id: string | null;
  preset_name: string | null;
  /** `camera` or `simulator`; an older station does not send it. */
  input_mode?: string;
  fire_mode: string | null;
  shots: number;
  /** The shots of the result, without the sighters; an older station does not send it. */
  result_shots?: number;
  total_tenths: number;
  average_tenths: number | null;
  series_tenths: number[];
  /** The same values in whole points (FR-SCO-010). */
  total_int?: number;
  average_int?: number | null;
  series_int?: number[];
  mean_radius_mm: number | null;
  complete: boolean;
  metrics: Record<string, number>;
}

/**
 * The entries with the local calendar day of their start. The answer of
 * the station has the UTC day; the filters of History use the local day.
 */
export function localEntries(entries: ProgressEntry[]): ProgressEntry[] {
  return entries.map((entry) => ({ ...entry, date: localDay(entry.started_utc) }));
}

/** True for a session with the simulator: its shots are no training (FR-HIST-006). */
export const isSimulated = (entry: { input_mode?: string }): boolean => entry.input_mode === 'simulator';

/** True for a session with only sighters: it has no result, so it gives no value and no best. */
export const hasNoResult = (entry: { shots: number; result_shots?: number }): boolean =>
  entry.shots > 0 && entry.result_shots === 0;

/**
 * The sessions that a personal best of `session` compares: the ones of its
 * shooter. A simulated session is no best of real shots, and the reverse
 * (FR-HIST-006).
 */
export function comparableSessions(
  entries: ProgressEntry[],
  session: { shooter_id?: string | null; input_mode?: string },
): ProgressEntry[] {
  return entries.filter(
    (entry) =>
      entry.shooter_id === (session.shooter_id ?? null) && isSimulated(entry) === isSimulated(session),
  );
}

/** The value of `key` per session: `average`, `total`, `mean_radius` or a metric key. */
function valueOf(entry: ProgressEntry, key: string, mode: ScoreMode): number | null {
  // A sum of no shot is 0, and that is not a result.
  if (key === 'total' && (entry.result_shots ?? entry.shots) === 0) return null;
  if (mode === 'integer' && key === 'average') return entry.average_int ?? null;
  if (mode === 'integer' && key === 'total') return entry.total_int ?? null;
  if (key === 'average') return entry.average_tenths == null ? null : entry.average_tenths / 10;
  if (key === 'total') return entry.total_tenths / 10;
  if (key === 'mean_radius') return entry.mean_radius_mm;
  const value = entry.metrics[key];
  return typeof value === 'number' && Number.isFinite(value) ? value : null;
}

/** The progress points of the allowed sessions that have a value. */
export function progressPoints(
  entries: ProgressEntry[],
  allowed: ReadonlySet<string>,
  key: string,
  mode: ScoreMode = 'decimal',
): { date: string; started_utc: string; id: string; value: number }[] {
  return entries.flatMap((entry) => {
    if (!allowed.has(entry.id)) return [];
    const value = valueOf(entry, key, mode);
    return value === null ? [] : [{ date: entry.date, started_utc: entry.started_utc, id: entry.id, value }];
  });
}

/** One point of the progress chart as the core groups it (`oosst-core::progress`). */
export interface ProgressGroup {
  start: string;
  started_utc: string | null;
  n: number;
  mean: number;
}

/**
 * The time (ms) of each group on the date axis (FR-HIST-002 "Time order"):
 * the start time of a session, else the local midnight of the first day of
 * the week or month. The core gives the groups in time order; a time that
 * is not larger than the time before it moves 1 ms after it, so the line
 * never goes back.
 */
export function groupTimes(groups: ProgressGroup[]): number[] {
  const times: number[] = [];
  for (const group of groups) {
    const [year, month, day] = group.start.split('-').map(Number);
    const parsed = group.started_utc ? Date.parse(group.started_utc) : Number.NaN;
    const time = Number.isFinite(parsed) ? parsed : new Date(year, month - 1, day).getTime();
    const previous = times.at(-1);
    times.push(previous !== undefined && time <= previous ? previous + 1 : time);
  }
  return times;
}

/**
 * The month names above the training calendar: the week column (from 1) that
 * has the first day of each month. `days` are `YYYY-MM-DD`, seven per column.
 */
export function monthColumns(days: string[], locale?: string): { month: string; column: number }[] {
  const format = new Intl.DateTimeFormat(locale, { month: 'short' });
  return days.flatMap((day, index) => {
    const [year, month, date] = day.split('-').map(Number);
    if (date !== 1) return [];
    return [{ month: format.format(new Date(year, month - 1, 1)), column: Math.floor(index / 7) + 1 }];
  });
}
