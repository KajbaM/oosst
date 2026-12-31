import { rank_sessions_json } from '../../pkg/oosst_wasm';
import type { ResultLine } from '../exports';
import { t } from '../i18n';
import { formatTotal, type ScoreMode } from '../scoreMode';
import type { Shot, ShotKind, Totals } from '../types';
import { eventText, type BoardRow } from './boardModel';

/**
 * The ranking of the lanes (FR-HUB-009, docs/12 §7a, docs/13 §5.4). The
 * core decides the places (A2); this module only groups the rows.
 */

/** The step of the core rule that puts a result behind the one before it. */
export type RankStep = 'total' | 'inner_tens' | 'series' | 'shots' | 'decimal_shots';

export interface RankEntry {
  id: string;
  kind: ShotKind;
  shots: Shot[];
}

export interface Place {
  id: string;
  rank: number;
  decided_by: RankStep | null;
}

export interface RankedRow {
  row: BoardRow;
  /** `null` for a lane without a shot, and while the page does not have all its shots. */
  place: Place | null;
}

/** The lanes with one discipline; the simulated sessions are a group of their own. */
export interface RankedGroup {
  discipline: string | null;
  rows: RankedRow[];
}

/** The total with the inner tens of a full-ring score: "571-12x". */
export function rankedTotal(totals: Totals, mode: ScoreMode): string {
  const total = formatTotal(totals, mode);
  return mode === 'integer' ? t('hub.ranking.innerTens', { total, inner: totals.inner_tens }) : total;
}

/** The places of `entries` from the core. */
export function rankEntries(entries: RankEntry[], by: ScoreMode): Place[] {
  const shots = entries.map(({ id, kind, shots: list }) => ({
    id,
    kind,
    shots: list.map(({ number, kind, status, counted_int, counted_tenths, inner_ten }) => ({
      number,
      kind,
      status,
      counted_int,
      counted_tenths,
      inner_ten,
    })),
  }));
  return JSON.parse(rank_sessions_json(JSON.stringify({ by, entries: shots }))) as Place[];
}

/** The page has at least the shots of the shown total: else the place would be wrong. */
const complete = ({ kind, shots, totals }: BoardRow) =>
  shots.filter((shot) => shot.kind === kind).length >= (totals?.shots ?? 0);

/**
 * The rows for the ranking: one group for each discipline in the order of
 * the lanes, the best result first, and the lanes without a place last.
 */
export function rankRows(rows: BoardRow[], by: ScoreMode, rank = rankEntries): RankedGroup[] {
  const groups = new Map<string | null, BoardRow[]>();
  for (const row of rows) {
    const event = eventText(row);
    groups.set(event, [...(groups.get(event) ?? []), row]);
  }
  return [...groups].map(([discipline, members]) => {
    const entries = members.flatMap((row) =>
      row.kind && complete(row) ? [{ id: row.id, kind: row.kind, shots: row.shots }] : [],
    );
    const ranked = (entries.length ? rank(entries, by) : []).flatMap((place) => {
      const row = members.find((member) => member.id === place.id);
      return row ? [{ row, place }] : [];
    });
    const without = members.filter((row) => !row.kind || !complete(row)).map((row) => ({ row, place: null }));
    return { discipline, rows: [...ranked, ...without] };
  });
}

/**
 * [`rankEntries`] that asks the core only after a change. The board reads
 * the lanes 2 times each second, and the shots change much less often.
 */
export function createRanker(): typeof rankEntries {
  const former = new Map<string, { by: ScoreMode; entries: RankEntry[]; places: Place[] }>();
  return (entries, by) => {
    const key = entries.map((entry) => entry.id).join(' ');
    const last = former.get(key);
    if (
      last?.by === by &&
      entries.every(
        (entry, index) =>
          entry.shots === last.entries[index].shots && entry.kind === last.entries[index].kind,
      )
    )
      return last.places;
    const places = rankEntries(entries, by);
    // The groups change rarely; a new set of groups drops the old ones.
    if (former.size > 64) former.clear();
    former.set(key, { by, entries, places });
    return places;
  };
}

/** The rows of the results CSV (FR-HUB-012), in the order of the ranking. */
export function resultLines(rows: BoardRow[], by: ScoreMode, rank = rankEntries): ResultLine[] {
  return rankRows(rows, by, rank).flatMap(({ discipline, rows: members }) =>
    members.map(({ row, place }) => ({
      event: discipline,
      ranked_by: by,
      place: place?.rank ?? null,
      shooter: row.shooter,
      lane: row.lane,
      started_utc: row.startedMs === null ? null : new Date(row.startedMs).toISOString(),
      shots: row.totals?.shots ?? 0,
      total_int: row.totals?.total_int ?? 0,
      total_tenths: row.totals?.total_tenths ?? 0,
      inner_tens: row.totals?.inner_tens ?? 0,
      series_int: row.series.map((item) => item.total_int),
      series_tenths: row.series.map((item) => item.total_tenths),
      session_id: row.sessionId,
    })),
  );
}
