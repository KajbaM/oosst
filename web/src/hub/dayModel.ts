import type { ScoreMode } from '../scoreMode';
import type { SessionSummary, Shot } from '../types';
import { eventText, headline, type BoardRow } from './boardModel';
import { rankRows, type rankEntries } from './ranking';

/**
 * The results of all sessions of one day (FR-HUB-011, docs/13 §5.4): the
 * sessions in the library of the hub and the present sessions of the lanes.
 */

/** A session of `GET /api/v1/history/results` (docs/17 §4.5). */
export interface StoredResult {
  id: string;
  title: string;
  status: string;
  started_utc: string;
  lane: { name: string | null; number: number | null } | null;
  shooter_id: string | null;
  shooter_name: string | null;
  discipline_id: string | null;
  preset_name: string | null;
  /** `camera` or `simulator` (FR-HUB-026). */
  input_mode?: string;
  summary: SessionSummary | null;
  /** Only the fields that the ranking reads. */
  shots: Shot[];
}

export interface DayResults {
  sessions: StoredResult[];
  /** The sessions whose data cannot be read (A10). */
  unreadable: number;
}

/** The local day of `time` as the value of a date input. */
export function dayOf(time: Date): string {
  const two = (value: number) => String(value).padStart(2, '0');
  return `${time.getFullYear()}-${two(time.getMonth() + 1)}-${two(time.getDate())}`;
}

/** The route of the results of the local day `day`, or null for a day that is not complete. */
export function dayPath(day: string): string | null {
  const parts = /^(\d{4})-(\d{2})-(\d{2})$/.exec(day)?.slice(1).map(Number);
  if (!parts) return null;
  const [year, month, date] = parts;
  // The next midnight, not 24 h: a day can have 23 or 25 hours.
  const [from, to] = [new Date(year, month - 1, date), new Date(year, month - 1, date + 1)];
  if (from.getFullYear() !== year) return null;
  return `/api/v1/history/results?${new URLSearchParams({ from: from.toISOString(), to: to.toISOString() })}`;
}

function storedRow(session: StoredResult, disciplines: ReadonlyMap<string, string>): BoardRow {
  return {
    id: session.id,
    lane: session.lane?.number ?? null,
    name: session.lane?.name ?? '',
    sessionId: session.id,
    active: false,
    shooterId: session.shooter_id,
    shooter: session.shooter_name,
    mode: session.preset_name,
    discipline: (session.discipline_id && disciplines.get(session.discipline_id)) || null,
    simulated: session.input_mode === 'simulator',
    ...headline(session.summary),
    oldSinceMs: null,
    shots: session.shots,
    startedMs: Date.parse(session.started_utc),
  };
}

/** The event of a row: the discipline and the session mode. A final is not in the ranking of a qualification. */
const eventOf = ({ discipline, mode }: BoardRow): string | null =>
  [...new Set([discipline, mode])].filter(Boolean).join(' · ') || null;

/**
 * Joins the stored sessions with the present sessions of the lanes. The hub
 * copies a session some seconds after its end, so the joiner keeps an ended
 * session of a lane that it saw before the end. A session belongs to the day
 * on which the joiner saw it first: after midnight, a lane still shows its
 * last session of the day before. A session without a scored shot has no row.
 */
export function createDayJoiner() {
  /** The day of each session of a lane that the joiner saw before the end. */
  const seen = new Map<string, string>();
  return (
    stored: StoredResult[],
    lanes: BoardRow[],
    disciplines: ReadonlyMap<string, string>,
    day: string,
  ): BoardRow[] => {
    const known = new Set(stored.map((session) => session.id));
    const live = lanes.filter(({ sessionId, active }) => {
      if (!sessionId || known.has(sessionId)) return false;
      if (active && !seen.has(sessionId)) seen.set(sessionId, day);
      return seen.get(sessionId) === day;
    });
    return [...live, ...stored.map((session) => storedRow(session, disciplines))]
      .filter((row) => row.kind)
      .map((row) => ({ ...row, discipline: eventOf(row) }));
  };
}

/** The rows with only the best result of each shooter in each event. */
export function bestRows(rows: BoardRow[], by: ScoreMode, rank?: typeof rankEntries): BoardRow[] {
  const seen = new Set<string>();
  return rankRows(rows, by, rank)
    .flatMap((group) => group.rows.map(({ row }) => row))
    .filter((row) => {
      const { shooterId } = row;
      const key = JSON.stringify([eventText(row), shooterId]);
      if (!shooterId || !seen.has(key)) {
        seen.add(key);
        return true;
      }
      return false;
    });
}
