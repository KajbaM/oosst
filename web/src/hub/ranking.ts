import { rank_sessions_json } from '../../pkg/oosst_wasm';
import type { ScoreMode } from '../scoreMode';
import type { Shot, ShotKind } from '../types';
import type { BoardRow } from './boardModel';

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
  /** `null` for a lane without a shot. */
  place: Place | null;
}

/** The lanes with one discipline. */
export interface RankedGroup {
  discipline: string | null;
  rows: RankedRow[];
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

/**
 * The rows for the ranking: one group for each discipline in the order of
 * the lanes, the best result first, and the lanes without a shot last.
 */
export function rankRows(rows: BoardRow[], by: ScoreMode, rank = rankEntries): RankedGroup[] {
  const groups = new Map<string | null, BoardRow[]>();
  for (const row of rows) groups.set(row.discipline, [...(groups.get(row.discipline) ?? []), row]);
  return [...groups].map(([discipline, members]) => {
    const entries = members.flatMap(({ stationId, kind, shots }) =>
      kind ? [{ id: stationId, kind, shots }] : [],
    );
    const ranked = (entries.length ? rank(entries, by) : []).flatMap((place) => {
      const row = members.find((member) => member.stationId === place.id);
      return row ? [{ row, place }] : [];
    });
    const without = members.filter((row) => !row.kind).map((row) => ({ row, place: null }));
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
