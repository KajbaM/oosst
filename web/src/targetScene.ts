import { layerCanvas } from './canvasRestore';
import type { DisplayPreferences } from './displayPreferences';
import { formatShotScore, type ScoreMode } from './scoreMode';
import {
  LOGICAL_SIZE,
  appendStart,
  drawCentre,
  drawCross,
  drawGroupOverlay,
  drawSegments,
  drawShots,
  drawSighterMark,
  drawTargetFace,
  drawTenGlow,
  prepareCanvas,
  recordFrame,
  toCanvas,
  type GroupGeometry,
  type GroupOverlayKind,
  type InterpolatedStyle,
  type ViewGeometry,
} from './targetRenderer';
import type { OverlayTrace } from './traceOverlay';
import { TraceSegments } from './traceSegments';
import type { AimPoint, LiveMetrics, Shot, Target, TraceRender, TraceState } from './types';

/** The state of the trace. A recorded trace has its segments too, for the ghost and the brush. */
export type SceneTrace = TraceState & Partial<Pick<TraceRender, 'segments'>>;

/** Shot placement correction mode: clicks and drags move `point`. */
export interface Correction {
  shotNumber: number;
  point: AimPoint;
  onPoint: (point: AimPoint) => void;
}

/** All that one frame of the target view shows. */
export interface SceneInput {
  target: Target;
  /** The complete definition: an edited custom target keeps its id. */
  faceDefinition: string;
  /** Changes when the browser lost the content of the canvases. */
  revision: number;
  canvasSize: number;
  zoom: number;
  panX: number;
  panY: number;
  display: DisplayPreferences;
  scoreMode: ScoreMode;
  interpolated: InterpolatedStyle;
  sighter: boolean;
  recorded: boolean;
  showGhost: boolean;
  playhead: number | null;
  trace: SceneTrace | null;
  displayTrace: TraceRender | null;
  /** Overlay traces in place of the single trace (FR-REP-004, FR-PAR-004). */
  traceOverlays: OverlayTrace[] | null;
  brushed: TraceSegments | null;
  shots: Shot[];
  scopedShots: Shot[];
  groupOn: boolean;
  group: GroupGeometry;
  groupShots: Shot[];
  sessionGroup: GroupGeometry;
  overlaySet: ReadonlySet<GroupOverlayKind>;
  live: LiveMetrics | null | undefined;
  correction: Correction | null | undefined;
}

interface Layer {
  canvas: HTMLCanvasElement;
  key: string;
}

interface Frame {
  view: ViewGeometry;
  pixels: number;
  /** Identifies the view of each layer. */
  key: string;
}

/**
 * Draws the target view. It keeps the layers that do not change with each
 * frame (docs/design/13 §10.1): the target face, the trace and the shots.
 */
export class TargetScene {
  private face: Layer | null = null;
  private trace: (Layer & { drawn: TraceSegments }) | null = null;
  private shots: (Layer & { drawn: readonly unknown[] }) | null = null;

  /** Draws one frame. Returns the transform, for the conversion from the canvas to target mm. */
  draw(canvas: HTMLCanvasElement, input: SceneInput): ViewGeometry {
    const started = performance.now();
    const { target, display, displayTrace, traceOverlays, trace } = input;
    const pixels = Math.max(200, Math.round(input.canvasSize * (window.devicePixelRatio || 1)));
    const centerX = LOGICAL_SIZE / 2 + input.panX;
    const centerY = LOGICAL_SIZE / 2 + input.panY;
    const outerDiameter = Math.max(...target.rings.map((ring) => ring.diameter_mm));
    const halfWidth = trace?.canvas_half_width_mm ?? 0;
    const scale = (halfWidth > 0 ? 400 / halfWidth : 520 / outerDiameter) * input.zoom;
    const view: ViewGeometry = { centerX, centerY, scale };
    const frame: Frame = {
      view,
      pixels,
      key: `${input.revision}|${pixels}|${centerX}|${centerY}|${scale}`,
    };

    const face = this.drawFace(frame, input);
    const segments = displayTrace?.segments ?? TraceSegments.EMPTY;
    const { layer, incremental } = this.drawTrace(frame, input, segments);

    if (canvas.width !== pixels) canvas.width = pixels;
    if (canvas.height !== pixels) canvas.height = pixels;
    const context = canvas.getContext('2d');
    if (!context) return view;
    const logical = () => context.setTransform(pixels / LOGICAL_SIZE, 0, 0, pixels / LOGICAL_SIZE, 0, 0);
    const copy = (source: HTMLCanvasElement) => {
      context.setTransform(1, 0, 0, 1, 0, 0);
      context.drawImage(source, 0, 0);
      logical();
    };
    copy(face);
    // The glow goes under the trace, so that it does not hide the trace.
    if (displayTrace?.on_target) drawTenGlow(context, view, target);
    if (traceOverlays) drawOverlayTraces(context, view, traceOverlays, display.line_width);
    else {
      copy(layer);
      drawHeading(context, view, input, segments);
      if (input.brushed?.length) drawBrushed(context, view, input, input.brushed);
    }
    const shots = this.drawShots(frame, input);
    if (shots) copy(shots);
    if (displayTrace?.head) {
      const point = toCanvas(view, displayTrace.head);
      context.beginPath();
      context.arc(point.x, point.y, 3.5, 0, Math.PI * 2);
      context.fillStyle = displayTrace.head_color;
      context.fill();
    }
    const { mpi_x_mm, mpi_y_mm } = input.sessionGroup;
    if (display.show_mpi && mpi_x_mm !== null && mpi_y_mm !== null)
      drawCross(context, toCanvas(view, { x_mm: mpi_x_mm, y_mm: mpi_y_mm }), '#ffd23f', 11);
    if (display.show_aap && input.live) drawAimingPoint(context, view, input.live, input.playhead);
    if (input.correction) drawCorrection(context, view, input, input.correction);
    drawCentre(context, view);
    recordFrame(performance.now() - started, incremental);
    return view;
  }

  /** Static layer: redrawn only when the view or the target changes. */
  private drawFace(frame: Frame, { target, faceDefinition, display, sighter }: SceneInput) {
    const key = `${frame.key}|${faceDefinition}|${display.paper_color}|${display.show_rings}|${display.show_inner_ten}|${display.show_ring_numbers}|${sighter}`;
    if (this.face?.key !== key) {
      const canvas = this.face?.canvas ?? layerCanvas();
      const context = prepareCanvas(canvas, frame.pixels);
      if (context) {
        drawTargetFace(context, target, frame.view, {
          paper: display.paper_color,
          showRings: display.show_rings,
          showInnerTen: display.show_inner_ten,
          showNumbers: display.show_ring_numbers,
        });
        if (sighter) drawSighterMark(context);
      }
      this.face = { canvas, key };
    }
    return this.face.canvas;
  }

  /**
   * Trace layer: appends new segments; redraws only when the drawn trace
   * is not a prefix of the new one (recolouring at the shot, clipping).
   */
  private drawTrace(frame: Frame, input: SceneInput, segments: TraceSegments) {
    const { display, interpolated } = input;
    const ghostSegments =
      input.recorded && input.playhead !== null ? input.trace?.segments : input.displayTrace?.ghost_segments;
    const ghost = (input.showGhost && ghostSegments) || TraceSegments.EMPTY;
    const ghostKey = ghost.length ? `${ghost.fromUs(0)}|${ghost.color(ghost.length - 1)}` : '';
    const key = `${frame.key}|${display.line_width}|${display.fade_colors}|${interpolated}|${ghost.length}|${ghostKey}`;
    const options = segmentOptions(input);
    const last = this.trace;
    const start = last?.key === key ? appendStart(last.drawn, segments) : -1;
    const incremental = start >= 0;
    const canvas = last?.canvas ?? layerCanvas();
    if (incremental) {
      const context = canvas.getContext('2d');
      if (context && start < segments.length)
        drawSegments(context, frame.view, segments.slice(start), options);
    } else {
      const context = prepareCanvas(canvas, frame.pixels);
      if (context) {
        if (ghost.length) {
          context.save();
          context.globalAlpha = 0.3;
          drawSegments(context, frame.view, ghost, options);
          context.restore();
        }
        drawSegments(context, frame.view, segments, options);
      }
    }
    this.trace = { canvas, key, drawn: segments };
    return { layer: canvas, incremental };
  }

  /**
   * Shot layer: a session can have many shots, and a frame of a trace or of
   * a replay changes them only when it passes the time of a shot. The count
   * is sufficient for that: a later playhead only adds shots.
   */
  private drawShots(frame: Frame, input: SceneInput): HTMLCanvasElement | null {
    const { target, display, scoreMode, playhead, scopedShots, groupOn, group, groupShots, overlaySet } =
      input;
    const visible = playhead === null ? scopedShots : scopedShots.filter((shot) => shot.t_us <= playhead);
    if (!visible.length && !groupOn) return null;
    const key = `${frame.key}|${visible.length}|${target.default_projectile_diameter_mm}|${display.show_scores && scoreMode}|${display.shot_marker}|${groupOn}`;
    const drawn = [scopedShots, group, groupShots, overlaySet];
    const last = this.shots;
    if (last?.key === key && last.drawn.every((value, index) => value === drawn[index])) return last.canvas;
    const canvas = last?.canvas ?? layerCanvas();
    const context = prepareCanvas(canvas, frame.pixels);
    if (context) {
      if (groupOn) drawGroupOverlay(context, frame.view, group, groupShots, overlaySet);
      drawShots(context, frame.view, target, visible, {
        highlight: visible.at(-1)?.number,
        label: display.show_scores ? (shot) => formatShotScore(shot, scoreMode) : undefined,
        marker: display.shot_marker,
      });
    }
    this.shots = { canvas, key, drawn };
    return canvas;
  }
}

const segmentOptions = ({ display, interpolated }: SceneInput) => ({
  lineWidth: display.line_width,
  fade: display.fade_colors,
  interpolated,
});

/** Trace heading (FR-SET-006): the newest part of the live trace at double width. */
function drawHeading(
  context: CanvasRenderingContext2D,
  view: ViewGeometry,
  input: SceneInput,
  segments: TraceSegments,
) {
  const { display, recorded, playhead } = input;
  const latestUs = segments.endUs;
  if (display.trace_heading_ms <= 0 || recorded || playhead !== null || latestUs === null) return;
  const heading = segments.endingAfter(latestUs - display.trace_heading_ms * 1000);
  if (heading.length)
    drawSegments(context, view, heading, { ...segmentOptions(input), lineWidth: display.line_width * 2 });
}

/** Overlay traces: one polyline for each shot in its colour, and a dot at its shot. */
function drawOverlayTraces(
  context: CanvasRenderingContext2D,
  view: ViewGeometry,
  overlays: OverlayTrace[],
  lineWidth: number,
) {
  for (const overlay of overlays) {
    context.save();
    context.strokeStyle = overlay.color;
    context.fillStyle = overlay.color;
    context.lineWidth = lineWidth;
    context.lineJoin = 'round';
    context.beginPath();
    overlay.points.forEach((point, index) => {
      const at = toCanvas(view, point);
      if (index === 0 || point.break_before) context.moveTo(at.x, at.y);
      else context.lineTo(at.x, at.y);
    });
    context.stroke();
    const shotAt = toCanvas(view, overlay.shot);
    context.beginPath();
    context.arc(shotAt.x, shotAt.y, 3, 0, Math.PI * 2);
    context.fill();
    context.restore();
  }
}

/** The brushed window (FR-MET-010): a wide white stroke under the trace colours. */
function drawBrushed(
  context: CanvasRenderingContext2D,
  view: ViewGeometry,
  input: SceneInput,
  brushed: TraceSegments,
) {
  const options = segmentOptions(input);
  context.save();
  context.globalAlpha = 0.55;
  drawSegments(context, view, brushed.inColor('#ffffff'), { ...options, lineWidth: options.lineWidth + 3 });
  context.restore();
  drawSegments(context, view, brushed, options);
}

/** The average aiming point (AAP), and at a shot the line from it to the shot. */
function drawAimingPoint(
  context: CanvasRenderingContext2D,
  view: ViewGeometry,
  live: LiveMetrics,
  playhead: number | null,
) {
  if (live.aap_x_mm == null || live.aap_y_mm == null) return;
  if (playhead !== null && playhead < live.reference_t_us) return;
  const aap = toCanvas(view, { x_mm: live.aap_x_mm, y_mm: live.aap_y_mm });
  if (live.at_shot && live.shot_x_mm !== null && live.shot_y_mm !== null) {
    const shot = toCanvas(view, { x_mm: live.shot_x_mm, y_mm: live.shot_y_mm });
    context.save();
    context.setLineDash([5, 4]);
    context.strokeStyle = '#19c3e6';
    context.lineWidth = 1.6;
    context.beginPath();
    context.moveTo(aap.x, aap.y);
    context.lineTo(shot.x, shot.y);
    context.stroke();
    context.restore();
  }
  drawCross(context, aap, '#19c3e6', 8, true);
}

/** The recorded position of the shot, the corrected one, and the line between them. */
function drawCorrection(
  context: CanvasRenderingContext2D,
  view: ViewGeometry,
  { target, shots }: SceneInput,
  correction: Correction,
) {
  const original = shots.find((shot) => shot.number === correction.shotNumber);
  const radius = Math.max(5, (target.default_projectile_diameter_mm * view.scale) / 2);
  const to = toCanvas(view, correction.point);
  context.save();
  if (original) {
    const from = toCanvas(view, original);
    context.setLineDash([4, 3]);
    context.strokeStyle = '#7b8580';
    context.lineWidth = 1.5;
    context.beginPath();
    context.arc(from.x, from.y, radius, 0, Math.PI * 2);
    context.stroke();
    context.setLineDash([]);
    context.strokeStyle = '#19c3e6';
    context.lineWidth = 2;
    context.beginPath();
    context.moveTo(from.x, from.y);
    context.lineTo(to.x, to.y);
    context.stroke();
  }
  context.beginPath();
  context.arc(to.x, to.y, radius, 0, Math.PI * 2);
  context.fillStyle = 'rgba(25, 195, 230, 0.55)';
  context.fill();
  context.strokeStyle = '#ffffff';
  context.lineWidth = 2;
  context.stroke();
  context.restore();
  drawCross(context, to, '#19c3e6', radius + 7);
}
