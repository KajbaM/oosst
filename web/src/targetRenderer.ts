import { innerTenRadius, ringNumbers } from './ringNumbers';
import { shotLabel } from './shotNumbers';
import { SEGMENT_STRIDE, type TraceSegments } from './traceSegments';
import type { AimPoint, Shot, Target } from './types';

/**
 * Framework-agnostic target canvas drawing (docs/13 §10.1, AGENTS.md §5):
 * React components host the canvases; this module draws. Geometry comes
 * only from the target definition. Drawing uses 800 logical units.
 */
export const LOGICAL_SIZE = 800;

export interface ViewGeometry {
  centerX: number;
  centerY: number;
  /** Logical units per nominal mm. */
  scale: number;
}

export type InterpolatedStyle = 'hidden' | 'dashed' | 'solid';

export function toCanvas(geometry: ViewGeometry, { x_mm, y_mm }: AimPoint) {
  return { x: geometry.centerX + x_mm * geometry.scale, y: geometry.centerY - y_mm * geometry.scale };
}

/** Prepares `canvas` for `pixels` device pixels and the logical transform. */
export function prepareCanvas(canvas: HTMLCanvasElement, pixels: number): CanvasRenderingContext2D | null {
  if (canvas.width !== pixels) canvas.width = pixels;
  if (canvas.height !== pixels) canvas.height = pixels;
  const context = canvas.getContext('2d');
  if (!context) return null;
  context.setTransform(1, 0, 0, 1, 0, 0);
  context.clearRect(0, 0, pixels, pixels);
  context.setTransform(pixels / LOGICAL_SIZE, 0, 0, pixels / LOGICAL_SIZE, 0, 0);
  return context;
}

/** What the face shows (docs/13 §10.1). The colours of the lines keep the trace readable. */
export interface FaceOptions {
  paper: string;
  /** Ring lines and white aiming lines (`display.show_rings`). */
  showRings: boolean;
  /** `display.show_inner_ten`. */
  showInnerTen: boolean;
  /** `display.show_ring_numbers`. */
  showNumbers: boolean;
}

const BLACK = '#171a18';
const LINE_ON_PAPER = '#323733';
/** A white printed line, dimmed so that the trace stands out. */
const LINE_ON_BLACK = '#7f8883';
const RING_STROKE = 1.4;

/** The static target layer: paper, card, black, rings, inner ten and numbers. */
export function drawTargetFace(
  context: CanvasRenderingContext2D,
  target: Target,
  geometry: ViewGeometry,
  options: FaceOptions,
) {
  const { centerX, centerY, scale } = geometry;
  const cardRadius = (Math.min(target.card.width_mm, target.card.height_mm) * scale) / 2;
  const blackRadius = (target.black.diameter_mm * scale) / 2;
  context.fillStyle = options.paper;
  context.fillRect(0, 0, LOGICAL_SIZE, LOGICAL_SIZE);
  context.fillRect(
    centerX - cardRadius - 44,
    centerY - cardRadius - 44,
    (cardRadius + 44) * 2,
    (cardRadius + 44) * 2,
  );
  context.fillStyle = BLACK;
  context.beginPath();
  context.arc(centerX, centerY, blackRadius, 0, Math.PI * 2);
  context.fill();
  const circle = (radius: number) => {
    context.strokeStyle = radius < blackRadius ? LINE_ON_BLACK : LINE_ON_PAPER;
    context.beginPath();
    context.arc(centerX, centerY, radius, 0, Math.PI * 2);
    context.stroke();
  };
  if (options.showRings) {
    const aiming = target.white_aiming_lines;
    if (aiming) {
      // From the edge of the black to the centre, as on the printed target.
      const length = aiming.length_mm * scale;
      const width = aiming.width_mm * scale;
      context.fillStyle = options.paper;
      context.fillRect(centerX - blackRadius, centerY - width / 2, length, width);
      context.fillRect(centerX + blackRadius - length, centerY - width / 2, length, width);
    }
    const { ring_line_width_mm: printed = 0 } = target;
    context.lineWidth = Math.max(RING_STROKE, printed * scale);
    for (const ring of [...target.rings].sort((a, b) => b.diameter_mm - a.diameter_mm))
      circle((ring.diameter_mm * scale) / 2);
  }
  // The white centre dot comes from the definition (`white_center_dot`,
  // docs/07 §3), with the 10-ring diameter as in the target print tool, so a
  // custom target draws as defined.
  const ten = target.rings.find((ring) => ring.score === 10);
  if (target.white_center_dot && ten) {
    context.fillStyle = options.paper;
    context.beginPath();
    context.arc(centerX, centerY, (ten.diameter_mm * scale) / 2, 0, Math.PI * 2);
    context.fill();
  }
  const innerTen = options.showInnerTen ? innerTenRadius(target) : null;
  if (innerTen !== null) {
    context.lineWidth = RING_STROKE;
    context.setLineDash([5, 4]);
    circle(innerTen * scale);
    context.setLineDash([]);
  }
  if (options.showNumbers) {
    context.textAlign = 'center';
    context.textBaseline = 'middle';
    for (const number of ringNumbers(target, scale, options.showInnerTen)) {
      context.fillStyle = number.onBlack ? LINE_ON_BLACK : LINE_ON_PAPER;
      context.font = `${number.size}px sans-serif`;
      context.fillText(String(number.score), centerX + number.x, centerY + number.y);
    }
  }
}

/** Length of the two sides of the sighter mark at the corner, logical units. */
export const SIGHTER_MARK = 104;

/**
 * The sighter mark (FR-LIVE-010): a triangle in the top right corner, as on
 * an electronic target. It inverts the face below it, so it is black on the
 * paper and white on the black, also when an edge of the black crosses it.
 */
export function drawSighterMark(context: CanvasRenderingContext2D) {
  context.save();
  context.globalCompositeOperation = 'difference';
  context.fillStyle = '#ffffff';
  context.beginPath();
  context.moveTo(LOGICAL_SIZE - SIGHTER_MARK, 0);
  context.lineTo(LOGICAL_SIZE, 0);
  context.lineTo(LOGICAL_SIZE, SIGHTER_MARK);
  context.closePath();
  context.fill();
  context.restore();
}

/** Trace segments; interpolated pieces are dashed, solid or hidden. */
export function drawSegments(
  context: CanvasRenderingContext2D,
  geometry: ViewGeometry,
  segments: TraceSegments,
  options: { lineWidth: number; fade: boolean; interpolated: InterpolatedStyle },
) {
  const { centerX, centerY, scale } = geometry;
  const { numbers, length } = segments;
  context.lineWidth = options.lineWidth;
  context.lineCap = 'round';
  context.lineJoin = 'round';
  // The canvas reads the text of a colour at each change, so a colour that
  // stays the same is set once.
  let stroke = '';
  for (let index = 0; index < length; index += 1) {
    const interpolated = segments.interpolated(index);
    if (interpolated && options.interpolated === 'hidden') continue;
    const at = index * SEGMENT_STRIDE;
    const fromX = centerX + numbers[at] * scale;
    const fromY = centerY - numbers[at + 1] * scale;
    const toX = centerX + numbers[at + 3] * scale;
    const toY = centerY - numbers[at + 4] * scale;
    context.beginPath();
    context.moveTo(fromX, fromY);
    context.lineTo(toX, toY);
    const color = segments.color(index);
    const endColor = segments.endColor(index);
    if (options.fade && color !== endColor) {
      const gradient = context.createLinearGradient(fromX, fromY, toX, toY);
      gradient.addColorStop(0, color);
      gradient.addColorStop(1, endColor);
      context.strokeStyle = gradient;
      stroke = '';
    } else if (color !== stroke) {
      context.strokeStyle = color;
      stroke = color;
    }
    const dashed = interpolated && options.interpolated === 'dashed';
    if (dashed) {
      context.setLineDash([options.lineWidth * 1.6, options.lineWidth * 2.2]);
      context.lineCap = 'butt';
    }
    context.stroke();
    if (dashed) {
      context.setLineDash([]);
      context.lineCap = 'round';
    }
  }
}

export function drawCross(
  context: CanvasRenderingContext2D,
  point: { x: number; y: number },
  color: string,
  arm: number,
  diagonal = false,
) {
  context.save();
  context.lineCap = 'round';
  for (const [stroke, width] of [
    ['rgba(12,15,13,0.85)', 4.5],
    [color, 2.2],
  ] as const) {
    context.beginPath();
    if (diagonal) {
      context.moveTo(point.x - arm, point.y - arm);
      context.lineTo(point.x + arm, point.y + arm);
      context.moveTo(point.x - arm, point.y + arm);
      context.lineTo(point.x + arm, point.y - arm);
    } else {
      context.moveTo(point.x - arm, point.y);
      context.lineTo(point.x + arm, point.y);
      context.moveTo(point.x, point.y - arm);
      context.lineTo(point.x, point.y + arm);
    }
    context.strokeStyle = stroke;
    context.lineWidth = width;
    context.stroke();
  }
  context.restore();
}

/** Radius of a `fixed_px` shot marker; the number inside stays readable (docs/21 A-DISP-2). */
export const FIXED_MARKER_PX = 8;

/**
 * Shot markers with the number inside (docs/13 §10.1): at true calibre, or
 * with the fixed radius `FIXED_MARKER_PX` (`display.shot_marker`, FR-SET-006).
 */
export function drawShots(
  context: CanvasRenderingContext2D,
  geometry: ViewGeometry,
  target: Target,
  shots: Shot[],
  options: {
    highlight: number | null | undefined;
    label?: (shot: Shot) => string | null;
    marker?: 'true_calibre' | 'fixed_px';
  },
) {
  const radius =
    options.marker === 'fixed_px'
      ? FIXED_MARKER_PX
      : (target.default_projectile_diameter_mm * geometry.scale) / 2;
  for (const shot of shots) {
    const point = toCanvas(geometry, shot);
    context.beginPath();
    context.arc(point.x, point.y, radius, 0, Math.PI * 2);
    context.fillStyle = shot.number === options.highlight ? '#f07145' : '#7b8580';
    context.fill();
    context.strokeStyle = '#fff8ee';
    context.lineWidth = 1.5;
    context.stroke();
    context.fillStyle = '#ffffff';
    context.font = `${radius >= 10 ? 12 : 11}px sans-serif`;
    context.textAlign = 'center';
    context.textBaseline = 'middle';
    context.fillText(shotLabel(shot, false), point.x, point.y);
    const label = options.label?.(shot);
    if (label) {
      context.font = '12px sans-serif';
      context.textAlign = 'left';
      const labelX = point.x + radius + 5;
      const width = context.measureText(label).width + 8;
      context.fillStyle = 'rgba(20,25,22,0.85)';
      context.fillRect(labelX - 3, point.y - 9, width, 18);
      context.fillStyle = '#ffffff';
      context.fillText(label, labelX, point.y);
    }
  }
}

export type GroupOverlayKind = 'mpi' | 'enclosing_circle' | 'extreme_spread' | 'r50';

/** Group geometry from the core (`group_summary_json`). */
export interface GroupGeometry {
  shots: number;
  mpi_x_mm: number | null;
  mpi_y_mm: number | null;
  r50_mm: number | null;
  extreme_spread_mm: number | null;
  extreme_spread_pair: [number, number] | null;
  enclosing_circle: { x_mm: number; y_mm: number; r_mm: number } | null;
  mean_radius_mm: number | null;
}

export const OVERLAY_COLORS: Record<GroupOverlayKind, string> = {
  mpi: '#ffd23f',
  enclosing_circle: '#19c3e6',
  extreme_spread: '#f07145',
  r50: '#b48cff',
};

/** Composite overlays (FR-COACH-003): MPI cross, enclosing circle, ES line, R50 circle. */
export function drawGroupOverlay(
  context: CanvasRenderingContext2D,
  geometry: ViewGeometry,
  group: GroupGeometry,
  shots: AimPoint[],
  overlays: ReadonlySet<GroupOverlayKind>,
) {
  if (!group.shots) return;
  context.save();
  context.lineWidth = 1.8;
  if (overlays.has('enclosing_circle') && group.enclosing_circle && group.enclosing_circle.r_mm > 0) {
    const center = toCanvas(geometry, group.enclosing_circle);
    context.strokeStyle = OVERLAY_COLORS.enclosing_circle;
    context.beginPath();
    context.arc(center.x, center.y, group.enclosing_circle.r_mm * geometry.scale, 0, Math.PI * 2);
    context.stroke();
  }
  if (overlays.has('r50') && group.r50_mm && group.mpi_x_mm !== null && group.mpi_y_mm !== null) {
    const center = toCanvas(geometry, { x_mm: group.mpi_x_mm, y_mm: group.mpi_y_mm });
    context.strokeStyle = OVERLAY_COLORS.r50;
    context.setLineDash([6, 4]);
    context.beginPath();
    context.arc(center.x, center.y, group.r50_mm * geometry.scale, 0, Math.PI * 2);
    context.stroke();
    context.setLineDash([]);
  }
  if (overlays.has('extreme_spread') && group.extreme_spread_pair) {
    const [first, second] = group.extreme_spread_pair.map((index) => shots[index]);
    if (first && second) {
      const from = toCanvas(geometry, first);
      const to = toCanvas(geometry, second);
      context.strokeStyle = OVERLAY_COLORS.extreme_spread;
      context.beginPath();
      context.moveTo(from.x, from.y);
      context.lineTo(to.x, to.y);
      context.stroke();
    }
  }
  context.restore();
  if (overlays.has('mpi') && group.mpi_x_mm !== null && group.mpi_y_mm !== null) {
    drawCross(
      context,
      toCanvas(geometry, { x_mm: group.mpi_x_mm, y_mm: group.mpi_y_mm }),
      OVERLAY_COLORS.mpi,
      11,
    );
  }
}

/** Colour of the on-target glow (FR-LIVE-002). */
export const GLOW_COLOR = '#8dffae';

/**
 * On-target glow (FR-LIVE-002, docs/13 §5.1): a light ring with a soft
 * halo on the 10 ring. The core decides when the aim point is in the 10.0 zone.
 */
export function drawTenGlow(context: CanvasRenderingContext2D, geometry: ViewGeometry, target: Target) {
  const ten = target.rings.find((ring) => ring.score === 10);
  if (!ten) return;
  const radius = (ten.diameter_mm * geometry.scale) / 2;
  context.save();
  context.beginPath();
  context.arc(geometry.centerX, geometry.centerY, radius, 0, Math.PI * 2);
  context.globalAlpha = 0.18;
  context.fillStyle = GLOW_COLOR;
  context.fill();
  context.globalAlpha = 1;
  context.shadowColor = GLOW_COLOR;
  context.shadowBlur = 14;
  context.strokeStyle = GLOW_COLOR;
  context.lineWidth = 5;
  context.stroke();
  context.restore();
}

/** Centre cross of the target. */
export function drawCentre(context: CanvasRenderingContext2D, geometry: ViewGeometry) {
  context.beginPath();
  context.moveTo(geometry.centerX - 9, geometry.centerY);
  context.lineTo(geometry.centerX + 9, geometry.centerY);
  context.moveTo(geometry.centerX, geometry.centerY - 9);
  context.lineTo(geometry.centerX, geometry.centerY + 9);
  context.strokeStyle = '#80c94e';
  context.lineWidth = 1.5;
  context.stroke();
}

/**
 * Number of leading segments of `next` already drawn from `drawn`: the
 * trace layer appends only the rest (docs/13 §10.1). Returns -1 when the
 * drawn trace is not a prefix (recolouring, clipping, a new episode).
 */
export function appendStart(drawn: TraceSegments, next: TraceSegments): number {
  if (!drawn.length) return 0;
  if (next.length < drawn.length) return -1;
  // The newest drawn segment may have been extended (replay head); compare
  // the first and the second-newest-but-complete segments.
  return drawn.same(0, next) && drawn.same(drawn.length - 1, next) ? drawn.length : -1;
}

/** Per-frame rendering cost (NFR-PERF-005), exposed for the performance test. */
export interface RenderStats {
  frames: number;
  full: number;
  incremental: number;
  draw_ms: number[];
}

export function renderStats(): RenderStats {
  const host = window as unknown as { __oosstRender?: RenderStats };
  host.__oosstRender ??= { frames: 0, full: 0, incremental: 0, draw_ms: [] };
  return host.__oosstRender;
}

export function recordFrame(ms: number, incremental: boolean) {
  const stats = renderStats();
  stats.frames += 1;
  if (incremental) stats.incremental += 1;
  else stats.full += 1;
  stats.draw_ms.push(ms);
  if (stats.draw_ms.length > 600) stats.draw_ms.shift();
}
