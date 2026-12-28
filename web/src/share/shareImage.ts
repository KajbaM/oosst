import {
  LOGICAL_SIZE,
  drawSegments,
  drawTargetFace,
  prepareCanvas,
  type ViewGeometry,
} from '../targetRenderer';
import type { TraceSegments } from '../traceSegments';
import type { Shot, Target } from '../types';

/**
 * The share image (FR-REP-010, docs/13 §6.5): the headline of the session,
 * the target with the best shot, the other highlights and the OOSST mark.
 * The image has one look, also when the page has the light theme.
 */

export type ShareFormat = 'portrait' | 'story';
export const SHARE_WIDTH = 1080;
export const SHARE_HEIGHT: Record<ShareFormat, number> = { portrait: 1350, story: 1920 };

export interface ComparisonBanner {
  value: string;
  label: string;
  note: string;
  /** The scores of the competition and of the session on the scale, from 0 to 1. */
  marks: number[];
  mark: number;
  /** The labels below the scale. The first ones are more important. */
  labels: { text: string; position: number }[];
  /** A record: the scale is a bar from zero. */
  bar: boolean;
}

export interface ShareContent {
  headline: { value: string; label: string };
  facts: { value: string; label: string }[];
  /** The banner of the comparison with international results, or `null` (FR-REP-011). */
  comparison: ComparisonBanner | null;
  /** The session name on the target, or `null`. */
  title: string | null;
  /** The line below the mark, for example the discipline and the date. */
  details: string[];
  name: string | null;
  tagline: string;
  /** The address of the project, without the scheme. */
  address: string | null;
  target: Target;
  /** The shots on the target; `best` has the accent colour. */
  shots: Shot[];
  best: number;
  caption: string;
  /** The trace of the best shot, or `null` for an image of all shots. */
  trace: { segments: TraceSegments; radiusMm: number } | null;
}

const COLORS = {
  top: '#1b2a1c',
  bottom: '#0b0f0c',
  panel: '#161d18',
  line: '#33422f',
  text: '#f3f6f0',
  soft: '#a9b5a4',
  accent: '#8ed35b',
  best: '#f07145',
  other: 'rgba(142, 211, 91, 0.72)',
  chip: 'rgba(11, 15, 12, 0.86)',
};
const MARGIN = 72;

type Context = CanvasRenderingContext2D;

function rounded(context: Context, x: number, y: number, width: number, height: number, radius: number) {
  context.beginPath();
  context.moveTo(x + radius, y);
  context.arcTo(x + width, y, x + width, y + height, radius);
  context.arcTo(x + width, y + height, x, y + height, radius);
  context.arcTo(x, y + height, x, y, radius);
  context.arcTo(x, y, x + width, y, radius);
  context.closePath();
}

/** Writes `text` in one line. A text that is too long gets a smaller font. */
function line(
  context: Context,
  text: string,
  x: number,
  y: number,
  options: { size: number; width: number; weight?: number; color?: string; align?: CanvasTextAlign },
): number {
  const { width, weight = 400, color = COLORS.text, align = 'left' } = options;
  let { size } = options;
  const font = () => `${weight} ${size}px system-ui, "Segoe UI", Roboto, sans-serif`;
  context.font = font();
  const measured = context.measureText(text).width;
  if (measured > width) {
    size = Math.max(14, Math.floor((size * width) / measured));
    context.font = font();
  }
  context.fillStyle = color;
  context.textAlign = align;
  context.textBaseline = 'alphabetic';
  context.fillText(text, x, y);
  return Math.min(measured, width);
}

/** A label with a round background on the target. */
function chip(context: Context, text: string, x: number, y: number, width: number, dot: string | null) {
  const start = dot ? 48 : 24;
  context.font = '700 30px system-ui, "Segoe UI", Roboto, sans-serif';
  const textWidth = Math.min(context.measureText(text).width, width - start - 24);
  rounded(context, x, y, textWidth + start + 24, 58, 29);
  context.fillStyle = COLORS.chip;
  context.fill();
  if (dot) {
    context.beginPath();
    context.arc(x + 28, y + 29, 9, 0, Math.PI * 2);
    context.fillStyle = dot;
    context.fill();
  }
  line(context, text, x + start, y + 39, { size: 30, width: textWidth, weight: 700 });
}

/** The mark of the top bar: the crosshair in its square (`favicon.svg`). */
function mark(context: Context, x: number, y: number, size: number) {
  context.save();
  context.translate(x, y);
  context.scale(size / 24, size / 24);
  context.fillStyle = COLORS.bottom;
  context.strokeStyle = COLORS.accent;
  context.lineWidth = 0.9;
  rounded(context, 0, 0, 24, 24, 4);
  context.fill();
  context.stroke();
  context.lineWidth = 1.7;
  context.lineCap = 'round';
  context.beginPath();
  context.arc(12, 12, 7, 0, Math.PI * 2);
  for (const [fromX, fromY, toX, toY] of [
    [19, 12, 16, 12],
    [8, 12, 5, 12],
    [12, 8, 12, 5],
    [12, 19, 12, 16],
  ]) {
    context.moveTo(fromX, fromY);
    context.lineTo(toX, toY);
  }
  context.stroke();
  context.restore();
}

const BANNER_HEIGHT = 158;
/** The line of the labels below the scale. */
const LABELS_HEIGHT = 26;
const bannerHeight = (content: ComparisonBanner | null) =>
  BANNER_HEIGHT + (content?.labels.length ? LABELS_HEIGHT : 0);

/**
 * The start of each label below the scale, so that no label covers another
 * one: a label moves away from the more important ones, or it is left out.
 */
export function labelStarts(
  labels: { width: number; center: number }[],
  from: number,
  to: number,
  gap = 16,
): (number | null)[] {
  const placed: { start: number; end: number }[] = [];
  return labels.map(({ width, center }) => {
    const inside = (start: number) => Math.min(Math.max(start, from), to - width);
    const free = (start: number) =>
      start >= from &&
      start + width <= to &&
      placed.every((other) => start >= other.end + gap || start + width + gap <= other.start);
    const wanted = inside(center - width / 2);
    // Beside the label in the way, but its mark must stay above the label.
    const start = [wanted, ...placed.flatMap(({ start, end }) => [start - gap - width, end + gap])]
      .filter((x) => free(x) && Math.abs(x - wanted) <= width)
      .sort((a, b) => Math.abs(a - wanted) - Math.abs(b - wanted))[0];
    if (start === undefined) return null;
    placed.push({ start, end: start + width });
    return start;
  });
}

/**
 * A text that is too wide for one line, in two lines. The break is at the
 * space that gives the shortest longer line. A break after a comma reads
 * better, so it counts as 20 % shorter.
 */
export function textLines(text: string, widthOf: (text: string) => number, width: number): string[] {
  if (widthOf(text) <= width) return [text];
  const words = text.split(' ');
  const splits = words
    .slice(1)
    .map((_, index) => [words.slice(0, index + 1).join(' '), words.slice(index + 1).join(' ')]);
  const longer = (lines: string[]) =>
    Math.max(...lines.map(widthOf)) * (lines.length > 1 && lines[0].endsWith(',') ? 0.8 : 1);
  return splits.reduce((best, lines) => (longer(lines) < longer(best) ? lines : best), [text]);
}

/** The comparison: the place or the percent, its words, and the scale of the scores. */
function banner(context: Context, content: ComparisonBanner, x: number, y: number, width: number) {
  rounded(context, x, y, width, bannerHeight(content), 20);
  context.fillStyle = COLORS.panel;
  context.fill();
  context.strokeStyle = COLORS.accent;
  context.lineWidth = 2;
  context.stroke();
  const left = x + 28;
  const inner = width - 56;
  const valueWidth = line(context, content.value, left, y + 70, {
    size: 50,
    width: inner * 0.45,
    weight: 800,
    color: COLORS.accent,
  });
  const textX = left + valueWidth + 28;
  const textWidth = x + width - 28 - textX;
  context.font = '700 30px system-ui, "Segoe UI", Roboto, sans-serif';
  const widthOf = (text: string) => context.measureText(text).width;
  const lines = textLines(content.label, widthOf, textWidth);
  // Both lines have the size that fits the longer one.
  const size = Math.floor(
    Math.min(lines.length > 1 ? 28 : 30, (30 * textWidth) / Math.max(...lines.map(widthOf))),
  );
  lines.forEach((text, index) =>
    line(context, text, textX, y + (lines.length > 1 ? 36 : 46) + index * 31, {
      size,
      width: textWidth,
      weight: 700,
    }),
  );
  line(context, content.note, textX, y + (lines.length > 1 ? 95 : 80), {
    size: 23,
    width: textWidth,
    color: COLORS.soft,
  });

  const scaleY = y + 124;
  const at = (position: number) => left + position * inner;
  context.lineCap = 'round';
  const stroke = (from: number, to: number, color: string, lineWidth: number) => {
    context.beginPath();
    context.moveTo(at(from), scaleY);
    context.lineTo(at(to), scaleY);
    context.strokeStyle = color;
    context.lineWidth = lineWidth;
    context.stroke();
  };
  stroke(0, 1, COLORS.line, content.bar ? 14 : 4);
  if (content.bar) stroke(0, content.mark, COLORS.accent, 14);
  context.fillStyle = content.bar ? COLORS.text : COLORS.soft;
  // Equal scores of the competition have one line.
  for (const position of content.marks) context.fillRect(at(position) - 2, scaleY - 13, 4, 26);
  context.beginPath();
  context.arc(at(content.mark), scaleY, 13, 0, Math.PI * 2);
  context.fillStyle = COLORS.best;
  context.fill();
  context.strokeStyle = COLORS.text;
  context.lineWidth = 3;
  context.stroke();
  context.lineCap = 'butt';

  context.font = '400 20px system-ui, "Segoe UI", Roboto, sans-serif';
  const labels = content.labels.map(({ text, position }) => ({
    text,
    width: context.measureText(text).width,
    center: at(position),
  }));
  labelStarts(labels, left, left + inner).forEach((start, index) => {
    const { text, width } = labels[index];
    if (start !== null)
      line(context, text, start, scaleY + 38, { size: 20, width: width + 1, color: COLORS.soft });
  });
}

type Picture = Pick<ShareContent, 'target' | 'shots' | 'trace'>;

/** The radius of the view, mm: the trace or the shots with a margin. */
function viewRadiusMm({ target, shots, trace }: Picture): number {
  const reach = Math.max(trace?.radiusMm ?? 0, ...shots.map((shot) => Math.hypot(shot.x_mm, shot.y_mm)));
  // The edge of the black is always visible, so each shooter knows the target.
  const least = (target.black.diameter_mm / 2) * 1.1;
  const most = Math.max(...target.rings.map((ring) => ring.diameter_mm)) / 2;
  return Math.min(Math.max(reach * 1.15, least), Math.max(most, least));
}

/**
 * The scale of the square picture, logical units per mm. The panel cuts the
 * picture to `visible` of its `pixels` in one direction, and the radius of
 * the view fits into this part.
 */
export function pictureScale(content: Picture, pixels: number, visible: number): number {
  return ((LOGICAL_SIZE / 2) * visible) / pixels / viewRadiusMm(content);
}

/**
 * Draws the target with the shots and the trace on a square canvas of its
 * own. The panel cuts the square to `visible` of its `pixels` in one direction.
 */
function targetPicture(content: ShareContent, pixels: number, visible: number): HTMLCanvasElement {
  const canvas = document.createElement('canvas');
  const context = prepareCanvas(canvas, pixels);
  if (!context) return canvas;
  const { target, shots, best, trace } = content;
  const geometry: ViewGeometry = {
    centerX: LOGICAL_SIZE / 2,
    centerY: LOGICAL_SIZE / 2,
    scale: pictureScale(content, pixels, visible),
  };
  drawTargetFace(context, target, geometry, {
    paper: '#f4f1e6',
    showRings: true,
    showInnerTen: true,
    showNumbers: true,
  });
  if (trace)
    drawSegments(context, geometry, trace.segments, { lineWidth: 5, fade: true, interpolated: 'solid' });
  const radius = Math.max(9, (target.default_projectile_diameter_mm * geometry.scale) / 2);
  // The best shot is last, so no other shot hides it.
  const sorted = [...shots].sort((a, b) => Number(a.number === best) - Number(b.number === best));
  for (const shot of sorted) {
    context.beginPath();
    context.arc(
      geometry.centerX + shot.x_mm * geometry.scale,
      geometry.centerY - shot.y_mm * geometry.scale,
      radius,
      0,
      Math.PI * 2,
    );
    context.globalAlpha = shot.number === best ? 0.92 : 1;
    context.fillStyle = shot.number === best ? COLORS.best : COLORS.other;
    context.fill();
    context.globalAlpha = 1;
    context.strokeStyle = shot.number === best ? '#ffffff' : 'rgba(255, 255, 255, 0.65)';
    context.lineWidth = shot.number === best ? 3.5 : 1.5;
    context.stroke();
  }
  return canvas;
}

/** Draws the complete image. Returns false when the browser has no canvas. */
export function drawShareImage(
  canvas: HTMLCanvasElement,
  format: ShareFormat,
  content: ShareContent,
): boolean {
  const height = SHARE_HEIGHT[format];
  canvas.width = SHARE_WIDTH;
  canvas.height = height;
  const context = canvas.getContext('2d');
  if (!context) return false;
  const story = format === 'story';
  const inner = SHARE_WIDTH - 2 * MARGIN;

  const background = context.createLinearGradient(0, 0, SHARE_WIDTH * 0.4, height);
  background.addColorStop(0, COLORS.top);
  background.addColorStop(0.55, COLORS.bottom);
  context.fillStyle = background;
  context.fillRect(0, 0, SHARE_WIDTH, height);

  // The mark and the details. A story keeps the top free for the buttons of the app.
  const top = story ? 190 : 56;
  mark(context, MARGIN, top, 68);
  const nameWidth = line(context, 'OOSST', MARGIN + 88, top + 50, { size: 46, width: 300, weight: 800 });
  const right = SHARE_WIDTH - MARGIN;
  const detailWidth = inner - 88 - nameWidth - 40;
  const details = [content.name, ...content.details].filter((text): text is string => Boolean(text));
  const first = details.shift();
  if (first)
    line(context, first, right, top + 28, { size: 28, width: detailWidth, weight: 600, align: 'right' });
  if (details.length)
    line(context, details.join(' · '), right, top + 64, {
      size: 24,
      width: detailWidth,
      color: COLORS.soft,
      align: 'right',
    });

  // The headline.
  const headline = top + (story ? 300 : 240);
  const valueSize = story ? 210 : 164;
  const valueWidth = line(context, content.headline.value, MARGIN - 6, headline, {
    size: valueSize,
    width: inner * 0.62,
    weight: 800,
    color: COLORS.accent,
  });
  const labelX = MARGIN + valueWidth + 28;
  const words = content.headline.label.split(' ');
  // Two lines beside the number, with a similar length.
  let cut = words.length;
  if (words.length > 1) {
    const longest = (index: number) =>
      Math.max(words.slice(0, index).join(' ').length, words.slice(index).join(' ').length);
    cut = words
      .map((_, index) => index)
      .slice(1)
      .reduce((a, b) => (longest(b) < longest(a) ? b : a), 1);
  }
  const lines = [words.slice(0, cut).join(' '), words.slice(cut).join(' ')].filter(Boolean);
  const labelSize = story ? 62 : 52;
  lines.forEach((text, index) =>
    line(context, text, labelX, headline - (lines.length - 1 - index) * (labelSize * 1.12) - 6, {
      size: labelSize,
      width: right - labelX,
      weight: 700,
    }),
  );

  // The target.
  const gap = 18;
  const tileHeight = 132;
  // At most four tiles in a row; the target gives the space for the second row.
  const rows = Math.ceil(content.facts.length / 4);
  const tilesHeight = rows * (tileHeight + gap) - (rows ? gap : 0);
  const footer = height - (story ? 220 : 54);
  const tilesTop = footer - 66 - tilesHeight;
  const panelTop = headline + (story ? 60 : 40);
  const bannerTop = tilesTop - (rows ? gap : 0) - bannerHeight(content.comparison);
  const panelHeight = (content.comparison ? bannerTop : tilesTop) - 28 - panelTop;
  const side = Math.max(inner, panelHeight);
  context.save();
  rounded(context, MARGIN, panelTop, inner, panelHeight, 28);
  context.clip();
  context.drawImage(
    targetPicture(content, side, Math.min(inner, panelHeight)),
    MARGIN - (side - inner) / 2,
    panelTop - (side - panelHeight) / 2,
    side,
    side,
  );
  context.restore();
  context.strokeStyle = COLORS.line;
  context.lineWidth = 3;
  rounded(context, MARGIN, panelTop, inner, panelHeight, 28);
  context.stroke();
  if (content.title) chip(context, content.title, MARGIN + 20, panelTop + 20, inner - 40, null);
  // The dot has the colour of the shots that the text names.
  const dot = content.trace || content.shots.length === 1 ? COLORS.best : COLORS.accent;
  chip(context, content.caption, MARGIN + 20, panelTop + panelHeight - 78, inner - 40, dot);

  if (content.comparison) banner(context, content.comparison, MARGIN, bannerTop, inner);

  // The other highlights. The first row has the larger number of tiles.
  const perRow = Math.ceil(content.facts.length / Math.max(rows, 1));
  content.facts.forEach((fact, index) => {
    const row = Math.floor(index / perRow);
    const inRow = Math.min(perRow, content.facts.length - row * perRow);
    const tile = (inner - gap * (inRow - 1)) / inRow;
    const x = MARGIN + (index % perRow) * (tile + gap);
    const y = tilesTop + row * (tileHeight + gap);
    rounded(context, x, y, tile, tileHeight, 20);
    context.fillStyle = COLORS.panel;
    context.fill();
    context.strokeStyle = COLORS.line;
    context.lineWidth = 2;
    context.stroke();
    const options = { width: tile - 28, align: 'center' as const };
    line(context, fact.value, x + tile / 2, y + 68, { ...options, size: 54, weight: 800 });
    line(context, fact.label, x + tile / 2, y + 108, { ...options, size: 25, color: COLORS.soft });
  });

  // The origin of the image.
  const addressWidth = content.address
    ? line(context, content.address, right, footer, {
        size: 26,
        width: inner / 2,
        weight: 700,
        color: COLORS.accent,
        align: 'right',
      })
    : 0;
  line(context, content.tagline, MARGIN, footer, {
    size: 26,
    width: inner - addressWidth - 30,
    color: COLORS.soft,
  });
  return true;
}
