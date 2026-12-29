import { headlineKind } from '../SessionRuntime';
import type { Shot, ShotKind, Totals } from '../types';
import type { HubStation, LaneState, TileState } from './hubModel';

/**
 * The rows of the results board of the hub (FR-HUB-006, docs/13 §5.4).
 * The totals come from the summary of the core in the station snapshot
 * (A2): the board only selects and formats them.
 */

/** The state of a lane with the connection state of its tile. */
export type BoardLane = LaneState & { state: TileState };

/** One row of the results board. */
export interface BoardRow {
  stationId: string;
  lane: number;
  name: string;
  shooter: string | null;
  discipline: string | null;
  /** The totals of the headline shot kind, or null without shots. */
  totals: Totals | null;
  /** The totals of each series of the headline shot kind, in order. */
  series: Totals[];
  /**
   * The client time (ms) of the last data of a lane that is not connected,
   * or null. The values of the row are then old.
   */
  oldSinceMs: number | null;
  /** The headline shot kind, or null without shots. */
  kind: ShotKind | null;
  /** All shots of the session, for the ranking (FR-HUB-009). */
  shots: Shot[];
}

/** The board row of `station` with its lane state. */
export function boardRow(
  station: HubStation,
  lane: BoardLane | undefined,
  disciplines: ReadonlyMap<string, string>,
): BoardRow {
  const summary = lane?.summary ?? null;
  const kind = headlineKind(summary);
  const totals = kind && summary ? summary.by_kind[kind] : undefined;
  const series =
    kind && summary
      ? summary.series
          .filter((item) => item.kind === kind)
          .sort((a, b) => a.run - b.run || a.series_index - b.series_index)
          .map((item) => item.totals)
      : [];
  const disciplineId = lane?.disciplineId ?? null;
  return {
    stationId: station.station_id,
    lane: station.lane,
    name: station.name,
    shooter: lane?.shooterName ?? null,
    discipline: (disciplineId && disciplines.get(disciplineId)) || lane?.presetName || null,
    totals: totals ?? null,
    series,
    oldSinceMs: lane && lane.state !== 'connected' ? lane.lastDataMs : null,
    kind,
    shots: lane?.shots ?? [],
  };
}
