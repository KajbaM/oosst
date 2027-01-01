import { window_metrics_json } from '../pkg/oosst_wasm';
import type { TimelinePoint } from './analysisPreferences';
import { ringReferenceDistances } from './coach/ringReference';
import { t } from './i18n';

/**
 * Lane data of the generic timeline-lane component (FR-EXT-004, docs/18
 * X6) and the History shot lanes (FR-REP-003, docs/13 §6.2). The x values
 * are seconds relative to the shot.
 */
export interface LaneSeries {
  label: string;
  color: string;
  x: number[];
  y: (number | null)[];
}

export interface Lane {
  id: string;
  label: string;
  unit: string;
  series: LaneSeries[];
  /** Horizontal reference lines (for example ring distances). */
  references: { value: number; label: string }[];
  /** Vertical markers (for example the shot or a sound decision). */
  markers: { x: number; label: string }[];
  /** A message instead of a plot when the lane has no data. */
  empty: string | null;
}

/** A time range in seconds relative to the shot. */
export type Range = [number, number];

/** The audio of a stored shot (`audio` of the shot detail, docs/17). */
export interface ShotAudio {
  envelope: { t_us: number; level_dbfs: number }[];
  events: { t_us: number; decision: string; reason: string | null }[];
}

export interface BrushWindow {
  from_us: number;
  to_us: number;
}

/** Window metrics from the core (`metrics::window_metrics`, FR-MET-010). */
export interface WindowMetrics {
  covered_ms: number;
  mean_distance_mm: number | null;
  p10_pct: number | null;
  speed_mm_s: number | null;
  length_mm: number | null;
}

const COLORS = {
  distance: 'var(--series-teal)',
  x: 'var(--series-blue)',
  y: 'var(--series-amber)',
  speed: 'var(--series-blue)',
  rawSpeed: 'var(--series-raw)',
  audio: 'var(--series-violet)',
};

/** Series from the timeline points; a break inserts a gap (`null`). */
function timelineSeries(
  timeline: TimelinePoint[],
  shotUs: number,
  label: string,
  color: string,
  value: (point: TimelinePoint) => number | null,
): LaneSeries {
  const series: LaneSeries = { label, color, x: [], y: [] };
  for (const [index, point] of timeline.entries()) {
    const x = (point.t_us - shotUs) / 1_000_000;
    if (index > 0 && point.break_before) {
      series.x.push(x);
      series.y.push(null);
    }
    series.x.push(x);
    series.y.push(value(point));
  }
  return series;
}

function lane(id: string, label: string, unit: string, series: LaneSeries[]): Lane {
  return { id, label, unit, series, references: [], markers: [], empty: null };
}

/** The four History shot lanes (docs/13 §6.2). */
export function historyLanes({
  timeline,
  audio,
  shotUs,
  target,
  projectileMm,
}: {
  timeline: TimelinePoint[];
  audio: ShotAudio | null;
  shotUs: number;
  target: object | null;
  projectileMm: number;
}): Lane[] {
  const shotMarker = { x: 0, label: t('lanes.shot') };
  const distance = lane('distance', t('analysis.distanceCenter'), 'mm', [
    timelineSeries(timeline, shotUs, t('analysis.distance'), COLORS.distance, (p) => p.distance_mm),
  ]);
  distance.references = ringReferenceDistances(target, projectileMm).map((reference) => ({
    value: reference.distance_mm,
    label: String(reference.score),
  }));
  distance.markers = [shotMarker];
  const xy = lane('xy', t('analysis.xYPosition'), 'mm', [
    timelineSeries(timeline, shotUs, t('analysis.x'), COLORS.x, (p) => p.x_mm),
    timelineSeries(timeline, shotUs, t('analysis.y'), COLORS.y, (p) => p.y_mm),
  ]);
  xy.markers = [shotMarker];
  const speed = lane('speed', t('analysis.speed'), 'mm/s', [
    timelineSeries(timeline, shotUs, t('analysis.speedSmoothed'), COLORS.speed, (p) => p.speed_smooth_mm_s),
    timelineSeries(timeline, shotUs, t('analysis.rawSampleSpeed'), COLORS.rawSpeed, (p) => p.speed_mm_s),
  ]);
  speed.markers = [shotMarker];
  const sound = lane('audio', t('lanes.audio'), 'dBFS', [
    {
      label: t('lanes.audioLevel'),
      color: COLORS.audio,
      x: (audio?.envelope ?? []).map((p) => (p.t_us - shotUs) / 1_000_000),
      y: (audio?.envelope ?? []).map((p) => p.level_dbfs),
    },
  ]);
  sound.markers = (audio?.events ?? []).map((event) => ({
    x: (event.t_us - shotUs) / 1_000_000,
    label: event.decision === 'accepted' ? t('lanes.accepted') : (event.reason ?? event.decision),
  }));
  sound.empty = audio === null ? t('lanes.noAudio') : null;
  return [distance, xy, speed, sound];
}

/** The time range that holds every lane value. */
export function fullRange(lanes: Lane[]): Range {
  let low = Infinity;
  let high = -Infinity;
  for (const lane of lanes)
    for (const series of lane.series)
      for (const x of series.x) {
        low = Math.min(low, x);
        high = Math.max(high, x);
      }
  return Number.isFinite(low) && Number.isFinite(high) && high > low ? [low, high] : [-1, 1];
}

function clamp(range: Range, full: Range): Range {
  const span = Math.min(range[1] - range[0], full[1] - full[0]);
  const start = Math.min(Math.max(range[0], full[0]), full[1] - span);
  return [start, start + span];
}

/** Scales the range by `factor` around `center` (< 1 zooms in). */
export function zoomRange(range: Range, factor: number, center: number, full: Range): Range {
  const span = (range[1] - range[0]) * factor;
  if (span >= full[1] - full[0]) return full;
  const ratio = (center - range[0]) / (range[1] - range[0]);
  return clamp([center - span * ratio, center - span * ratio + span], full);
}

/**
 * The centre of a zoom with the buttons: the shot (time 0) while it is in the
 * range, else the middle. A zoom then keeps the shot and the hold in view.
 */
export function buttonZoomCenter([from, to]: Range): number {
  return from <= 0 && to >= 0 ? 0 : (from + to) / 2;
}

/** Moves the range by `fraction` of its span (positive moves right). */
export function panRange(range: Range, fraction: number, full: Range): Range {
  const offset = (range[1] - range[0]) * fraction;
  return clamp([range[0] + offset, range[1] + offset], full);
}

/**
 * The core window metrics of the brushed window (FR-MET-010). `settings` is
 * the `metric_settings` object of the session; without it the core uses the
 * defaults of the schema.
 */
export function brushMetrics(
  points: object[],
  target: object,
  brush: BrushWindow,
  settings?: unknown,
): WindowMetrics | null {
  const answer = JSON.parse(
    window_metrics_json(
      JSON.stringify(points),
      JSON.stringify(target),
      brush.from_us,
      brush.to_us,
      settings ? JSON.stringify(settings) : '',
    ),
  ) as { ok: true; result: WindowMetrics } | { ok: false; message: string };
  return answer.ok ? answer.result : null;
}
