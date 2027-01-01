import { headlineKind } from '../SessionRuntime';
import { inputText } from '../sessionWords';
import type { SessionSummary, Shot, ShotKind, Totals } from '../types';
import type { HubStation, LaneState, TileState } from './hubModel';

/**
 * The rows of the results board of the hub (FR-HUB-006, docs/13 §5.4).
 * The totals come from the summary of the core in the station snapshot
 * (A2): the board only selects and formats them.
 */

/** The state of a lane with the connection state of its tile. */
export type BoardLane = LaneState & { state: TileState };

/** One row of the results board: the present session of a lane, or a stored session (FR-HUB-011). */
export interface BoardRow {
  /** The station id, or the session id of a stored session. */
  id: string;
  /** The lane number; null for a stored session without one. */
  lane: number | null;
  name: string;
  sessionId: string | null;
  /** The session is not ended. */
  active: boolean;
  shooterId: string | null;
  shooter: string | null;
  /** The name of the session mode (preset). */
  mode: string | null;
  discipline: string | null;
  /** The session uses the simulator: its shots are not real (FR-HUB-026). */
  simulated: boolean;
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
  /** The start time (Unix ms) of a stored session. */
  startedMs: number | null;
}

/**
 * The event of a row. A simulated session is in its own event, so it does
 * not take a place from real shots (FR-HUB-026).
 */
export const eventText = ({ discipline, simulated }: BoardRow): string | null =>
  [discipline, simulated && inputText('simulator')].filter(Boolean).join(' · ') || null;

/** The headline kind of `summary` with its totals and series; `next` is the kind of the next shot. */
export function headline(
  summary: SessionSummary | null | undefined,
  next?: ShotKind | null,
): Pick<BoardRow, 'kind' | 'totals' | 'series'> {
  const kind = headlineKind(summary, next);
  if (!kind || !summary) return { kind: null, totals: null, series: [] };
  return {
    kind,
    totals: summary.by_kind[kind] ?? null,
    series: summary.series
      .filter((item) => item.kind === kind)
      .sort((a, b) => a.run - b.run || a.series_index - b.series_index)
      .map((item) => item.totals),
  };
}

const ACTIVE: ReadonlySet<string | null> = new Set(['created', 'running', 'paused']);

/** The board row of `station` with its lane state. */
export function boardRow(
  station: HubStation,
  lane: BoardLane | undefined,
  disciplines: ReadonlyMap<string, string>,
): BoardRow {
  const disciplineId = lane?.disciplineId ?? null;
  return {
    id: station.station_id,
    lane: station.lane,
    name: station.name,
    sessionId: lane?.sessionId ?? null,
    active: ACTIVE.has(lane?.sessionStatus ?? null),
    shooterId: lane?.shooterId ?? null,
    shooter: lane?.shooterName ?? null,
    mode: lane?.presetName ?? null,
    discipline: (disciplineId && disciplines.get(disciplineId)) || lane?.presetName || null,
    // A lane without a session has the simulator as its input.
    simulated: Boolean(lane?.sessionId && lane.simulated),
    ...headline(lane?.summary, lane?.shotKind),
    oldSinceMs: lane && lane.state !== 'connected' ? lane.lastDataMs : null,
    shots: lane?.shots ?? [],
    startedMs: null,
  };
}
