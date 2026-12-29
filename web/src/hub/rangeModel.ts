/**
 * The model of the range commands of the hub (FR-HUB-005, docs/17 §4.9
 * `POST /api/v1/hub/range/command`). The functions are pure, so the tests
 * need no hub.
 */

/** The session commands that the hub sends to the selected lanes. */
export const RANGE_COMMANDS = [
  'session.new',
  'session.start',
  'session.phase.next',
  'session.pause',
  'session.resume',
  'session.end',
] as const;

export type RangeCommandName = (typeof RANGE_COMMANDS)[number];

/** A selected lane with its session, for the start list (FR-HUB-008). */
export interface RangeLane {
  stationId: string;
  lane: number;
  name: string;
  sessionId: string | null;
  /** The shooter of the session of the lane. */
  shooterName: string | null;
}

/** A name that the user typed while the lane had the session `sessionId`. */
export interface TypedName {
  sessionId: string | null;
  name: string;
}

/**
 * The shown name of each lane (FR-HUB-008): the typed name, else the
 * shooter of the last session of the lane. A typed name ends with the next
 * session of the lane, so the field then shows who shoots there.
 */
export function shooterNames(lanes: RangeLane[], typed: ReadonlyMap<string, TypedName>): Map<string, string> {
  return new Map(
    lanes.map((lane) => {
      const own = typed.get(lane.stationId);
      return [lane.stationId, own && own.sessionId === lane.sessionId ? own.name : (lane.shooterName ?? '')];
    }),
  );
}

/** The result of one lane. */
export interface LaneResult {
  station_id: string;
  ok: boolean;
  /** The HTTP status of the station, or null when the hub did not send. */
  status: number | null;
  error: { code: string; message: string } | null;
}

/** The answer of one range command. */
export interface RangeResult {
  name: string;
  applied: number;
  /** The upper limit of the time between the lane starts, in ms. */
  spreadMs: number | null;
  lanes: LaneResult[];
}

function isObject(value: unknown): value is Record<string, unknown> {
  return typeof value === 'object' && value !== null && !Array.isArray(value);
}

function laneOf(value: unknown): LaneResult | null {
  if (!isObject(value) || typeof value.station_id !== 'string') return null;
  const error = isObject(value.error)
    ? {
        code: typeof value.error.code === 'string' ? value.error.code : 'station_error',
        message: typeof value.error.message === 'string' ? value.error.message : '',
      }
    : null;
  return {
    station_id: value.station_id,
    ok: value.ok === true,
    status: typeof value.status === 'number' ? value.status : null,
    error,
  };
}

/** The range answer, or null when it is not a range answer. */
export function parseRangeAnswer(answer: unknown): RangeResult | null {
  if (!isObject(answer) || typeof answer.name !== 'string' || !Array.isArray(answer.lanes)) return null;
  const lanes = answer.lanes.map(laneOf).filter((lane): lane is LaneResult => lane !== null);
  return {
    name: answer.name,
    applied: typeof answer.applied === 'number' ? answer.applied : lanes.filter((lane) => lane.ok).length,
    spreadMs: typeof answer.spread_us === 'number' ? answer.spread_us / 1000 : null,
    lanes,
  };
}

/**
 * The request body of a range command. A new session uses the camera of
 * each lane, and the shooter of each lane that has a name.
 */
export function rangeBody(
  name: RangeCommandName,
  stationIds: string[],
  preset: { id: string; name: string } | null,
  names: ReadonlyMap<string, string> = new Map(),
): Record<string, unknown> {
  if (name === 'session.new') {
    const shooters = [...names].filter(([id, shooter]) => stationIds.includes(id) && shooter.trim());
    return {
      station_ids: stationIds,
      name,
      args: preset
        ? { title: preset.name, preset: preset.id, input_mode: 'camera' }
        : { input_mode: 'camera' },
      ...(shooters.length > 0 && { shooters: Object.fromEntries(shooters) }),
    };
  }
  return { station_ids: stationIds, name };
}

/** The refusal reason of each lane that did not apply the command. */
export function refusals(result: RangeResult): Map<string, string> {
  const reasons = new Map<string, string>();
  for (const lane of result.lanes) {
    if (!lane.ok) reasons.set(lane.station_id, lane.error?.message || lane.error?.code || '');
  }
  return reasons;
}

/** The selection after a new station list: only listed, paired stations stay selected. */
export function keepSelection(selected: ReadonlySet<string>, paired: string[]): Set<string> {
  const listed = new Set(paired);
  return new Set([...selected].filter((id) => listed.has(id)));
}
