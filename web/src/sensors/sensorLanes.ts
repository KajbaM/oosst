import { stream_series_json } from '../../pkg/oosst_wasm';
import { RequestError, stationFetch, requestJson } from '../api';
import { t } from '../i18n';
import type { Lane } from '../laneData';
import { useLoad } from '../useLoad';
import { sensorKind, sensorLabel, sensorUnit } from './sensorKinds';

/** One row of `GET /api/v1/sessions/{id}/streams` (docs/17 §4.6). */
export interface StoredStream {
  id: string;
  kind: string;
  rate_hz: number | null;
  meta: unknown;
  source: { name?: unknown } | null;
  clock: { quality?: unknown } | null;
}

/** The lane values of the core (`stream::series`). */
interface Series {
  t_us: number[];
  channels: { name: string; unit: string; values: (number | null)[] }[];
}

/** Most points of a lane. A longer range shows the smallest and the largest values. */
const LANE_POINTS = 4000;
const COLORS = ['var(--series-violet)', 'var(--series-teal)', 'var(--series-amber)'];

/** A time range of the session, µs. */
export interface LaneRange {
  shotUs: number;
  fromUs: number;
  toUs: number;
}

/**
 * The lanes of one stored sensor stream (FR-SEN-010): one lane for each
 * unit, because a lane has one axis. `chunks` is the answer of the chunks
 * route. `named` adds the name of the device.
 */
export function streamLanes(
  stream: StoredStream,
  chunks: Uint8Array,
  { shotUs, fromUs, toUs }: LaneRange,
  named: boolean,
): Lane[] {
  const answer = JSON.parse(
    stream_series_json(
      stream.kind,
      stream.rate_hz,
      JSON.stringify(stream.meta ?? {}),
      chunks,
      fromUs,
      toUs,
      LANE_POINTS,
    ),
  ) as { ok: true; result: Series } | { ok: false; message: string };
  const channels = answer.ok
    ? answer.result.channels
    : (sensorKind(stream.kind)?.channels ?? [])
        .filter((channel) => channel.tags.includes('plot'))
        .map(({ name, unit }) => ({ name, unit, values: [] }));
  const x = answer.ok ? answer.result.t_us.map((t_us) => (t_us - shotUs) / 1_000_000) : [];
  const device = typeof stream.source?.name === 'string' ? stream.source.name : '';
  return [...new Set(channels.map((channel) => channel.unit))].map((unit) => {
    let label = sensorLabel(stream.kind, unit);
    if (named && device) label = t('sensor.laneOfDevice', { label, device });
    if (stream.clock?.quality === 'coarse') label = t('sensor.laneCoarse', { label });
    return {
      id: `sensor:${stream.id}:${unit}`,
      label,
      unit: sensorUnit(stream.kind, unit),
      series: channels
        .filter((channel) => channel.unit === unit)
        .map((channel, index) => ({
          label: channel.name,
          color: COLORS[index % COLORS.length],
          x,
          y: channel.values,
        })),
      references: [],
      markers: [{ x: 0, label: t('lanes.shot') }],
      empty: answer.ok ? null : t('sensor.laneError', { message: answer.message }),
    };
  });
}

async function readChunks(path: string, signal: AbortSignal): Promise<Uint8Array> {
  const response = await stationFetch(path, { signal });
  if (!response.ok)
    throw new RequestError(
      (await response.text()) || t('station.requestFailed', { status: response.status }),
    );
  return new Uint8Array(await response.arrayBuffer());
}

/**
 * The sensor lanes of a shot (FR-SEN-010), and the error of the last read.
 * A session without a sensor stream gives no lane. `range` is the time range
 * of the aim lanes.
 */
export function useSensorLanes(sessionId: string | null, range: LaneRange | null) {
  const session = sessionId === null ? null : `/api/v1/sessions/${encodeURIComponent(sessionId)}/streams`;
  const streams = useLoad<StoredStream[]>(session, {
    read: async (path, signal) =>
      (await requestJson<StoredStream[]>(path, { signal })).filter((row) => sensorKind(row.kind)),
  });
  const stored = streams.data ?? [];
  const query = range && `t_from_us=${range.fromUs}&t_to_us=${range.toUs}`;
  const path = session && query && stored.length ? `${session}?${query}&shot=${range.shotUs}` : null;
  const lanes = useLoad<Lane[]>(path, {
    revision: stored.map((row) => row.id).join(' '),
    read: async (_path, signal) => {
      if (!range) return [];
      const chunks = await Promise.all(
        stored.map((row) => readChunks(`${session}/${encodeURIComponent(row.id)}/chunks?${query}`, signal)),
      );
      return stored.flatMap((row, index) =>
        streamLanes(row, chunks[index], range, stored.filter((other) => other.kind === row.kind).length > 1),
      );
    },
  });
  return { lanes: lanes.data ?? NO_LANES, error: streams.error ?? lanes.error };
}

const NO_LANES: Lane[] = [];
