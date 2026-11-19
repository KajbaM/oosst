/**
 * The 5 s scrolling envelope plot of the Microphone page (FR-SHOT-013,
 * docs/09 §9). The station sends the `audio.env.v1` levels in dBFS
 * (`GET /api/v1/audio/envelope`). This module keeps them in a ring buffer
 * and draws them on a canvas. It has no React and no network code.
 */
import { candidateTitle, type SoundEvent } from './audioDetection';

/** The time span of the plot. */
export const ENVELOPE_WINDOW_US = 5_000_000;
/** 5 s of `audio.env.v1` records at 500 Hz, with a margin. */
export const ENVELOPE_CAPACITY = 2_600;

/** One envelope record: time on the station audio clock (µs) and dBFS. */
export type EnvelopePoint = [number, number];

/** A fixed-size ring of envelope records in time order. */
export class EnvelopeRing {
  private readonly times: Float64Array;
  private readonly levels: Float64Array;
  private start = 0;
  private count = 0;

  constructor(readonly capacity: number = ENVELOPE_CAPACITY) {
    this.times = new Float64Array(capacity);
    this.levels = new Float64Array(capacity);
  }

  get size(): number {
    return this.count;
  }

  /** The time of the newest record, or null when the ring is empty. */
  get latestUs(): number | null {
    return this.count ? this.times[(this.start + this.count - 1) % this.capacity] : null;
  }

  /**
   * Adds the records that are newer than the newest record. Two polls can
   * overlap, so an older or equal time is ignored. A full ring drops its
   * oldest record.
   */
  push(points: EnvelopePoint[]): void {
    for (const [time, level] of points) {
      const latest = this.latestUs;
      if (latest !== null && time <= latest) continue;
      const index = (this.start + this.count) % this.capacity;
      this.times[index] = time;
      this.levels[index] = level;
      if (this.count < this.capacity) this.count += 1;
      else this.start = (this.start + 1) % this.capacity;
    }
  }

  /** The records at or after `fromUs`, oldest first. */
  points(fromUs = -Infinity): EnvelopePoint[] {
    const result: EnvelopePoint[] = [];
    for (let k = 0; k < this.count; k += 1) {
      const index = (this.start + k) % this.capacity;
      if (this.times[index] >= fromUs) result.push([this.times[index], this.levels[index]]);
    }
    return result;
  }

  clear(): void {
    this.start = 0;
    this.count = 0;
  }
}

/** The x position of a time: the window `endUs − windowUs … endUs` spans the width. */
export function plotX(timeUs: number, endUs: number, windowUs: number, width: number): number {
  return width * (1 - (endUs - timeUs) / windowUs);
}

/** The y position of a level: `max` dBFS at the top, `min` dBFS at the bottom. */
export function plotY(dbfs: number, min: number, max: number, height: number): number {
  const clamped = Math.max(min, Math.min(max, dbfs));
  return height * (1 - (clamped - min) / (max - min));
}

/** A candidate onset in the plot (left in percent of the width). */
export interface EnvelopeMarker {
  key: string;
  left: number;
  accepted: boolean;
  title: string;
}

/** The candidates whose onsets are in the plot window, oldest first. */
export function candidateMarkers(
  events: SoundEvent[] | undefined,
  endUs: number | null,
  windowUs: number,
): EnvelopeMarker[] {
  if (endUs === null) return [];
  return (events ?? [])
    .filter(
      (event): event is SoundEvent & { onset_us: number } =>
        typeof event.onset_us === 'number' && event.onset_us >= endUs - windowUs && event.onset_us <= endUs,
    )
    .sort((a, b) => a.onset_us - b.onset_us)
    .map((event) => ({
      key: String(event.id ?? event.onset_us),
      // 0.01 % steps: enough for a marker, and free of float noise.
      left: Math.round(plotX(event.onset_us, endUs, windowUs, 10_000)) / 100,
      accepted: event.accepted,
      title: candidateTitle(event),
    }));
}

/** The canvas colours. The component reads them from CSS custom properties. */
export interface EnvelopeColors {
  envelope: string;
  noiseFloor: string;
  threshold: string;
  trigger: string;
  peakHold: string;
  accepted: string;
  rejected: string;
}

/** The level lines in dBFS. A missing value draws no line. */
export interface EnvelopeLevels {
  noiseFloor?: number;
  threshold?: number;
  trigger?: number;
  peakHold?: number;
}

export interface EnvelopeFrame {
  points: EnvelopePoint[];
  endUs: number | null;
  windowUs: number;
  min: number;
  max: number;
  width: number;
  height: number;
  levels: EnvelopeLevels;
  candidates: EnvelopeMarker[];
  colors: EnvelopeColors;
}

const LEVEL_LINES: [keyof EnvelopeLevels, keyof EnvelopeColors, string][] = [
  ['noiseFloor', 'noiseFloor', 'noise_floor'],
  ['threshold', 'threshold', 'threshold'],
  ['trigger', 'trigger', 'trigger'],
  ['peakHold', 'peakHold', 'peak_hold'],
];

/**
 * Draws one frame: the envelope, the level lines and a vertical line at
 * each candidate onset. Returns the names of the drawn parts.
 */
export function drawEnvelope(context: CanvasRenderingContext2D, frame: EnvelopeFrame): string[] {
  const { width, height, min, max } = frame;
  const drawn: string[] = [];
  context.clearRect(0, 0, width, height);
  const visible =
    frame.endUs === null ? [] : frame.points.filter(([time]) => time >= frame.endUs! - frame.windowUs);
  if (frame.endUs !== null && visible.length > 1) {
    context.setLineDash([]);
    context.lineWidth = 1;
    context.strokeStyle = frame.colors.envelope;
    context.beginPath();
    visible.forEach(([time, level], index) => {
      const x = plotX(time, frame.endUs!, frame.windowUs, width);
      const y = plotY(level, min, max, height);
      if (index === 0) context.moveTo(x, y);
      else context.lineTo(x, y);
    });
    context.stroke();
    drawn.push('envelope');
  }
  for (const [level, color, name] of LEVEL_LINES) {
    const value = frame.levels[level];
    if (value === undefined || !Number.isFinite(value) || value < min) continue;
    const y = Math.round(plotY(value, min, max, height)) + 0.5;
    context.setLineDash(level === 'threshold' ? [] : [4, 3]);
    context.lineWidth = 1;
    context.strokeStyle = frame.colors[color];
    context.beginPath();
    context.moveTo(0, y);
    context.lineTo(width, y);
    context.stroke();
    drawn.push(name);
  }
  if (frame.candidates.length) {
    context.setLineDash([]);
    context.lineWidth = 2;
    for (const marker of frame.candidates) {
      const x = Math.round((marker.left / 100) * width);
      context.strokeStyle = marker.accepted ? frame.colors.accepted : frame.colors.rejected;
      context.beginPath();
      context.moveTo(x, 0);
      context.lineTo(x, height);
      context.stroke();
    }
    drawn.push('candidates');
  }
  return drawn;
}
