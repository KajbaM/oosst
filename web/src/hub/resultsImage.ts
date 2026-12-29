import {
  COLORS,
  MARGIN,
  drawOrigin,
  footerLine,
  line,
  openImage,
  rounded,
  type ShareFormat,
} from '../share/imageParts';
import { textLines } from '../share/shareImage';

/**
 * The share image of a result list (FR-HUB-018, docs/13 §5.4): the event,
 * the first three places in large rows, also when shooters share a place, and the places after them.
 */

export interface ResultsImage {
  /** The name of the competition, else the event. */
  heading: string;
  /** The event below the name of the competition, or `null`. */
  event: string | null;
  /** The texts beside the mark, for example the day. */
  details: string[];
  /** The ranked rows, the best one first. */
  rows: { place: number; name: string; total: string }[];
  /** The text for `count` rows that the image does not show. */
  more: (count: number) => string;
  tagline: string;
  address: string | null;
}

const LAST_PODIUM_PLACE = 3;
/** A row of the podium is higher than the other rows. */
const PODIUM_FACTOR = 1.45;
const ROW_HEIGHT = { least: 68, most: 112 };
const MORE_HEIGHT = 56;

/**
 * The number of rows that fit into `space` px and the height of a usual
 * row. A short list gets higher rows. A list that is too long keeps the
 * space for the line with the number of the other rows. The first `podium`
 * rows are higher.
 */
export function rowLayout(count: number, podium: number, space: number): { shown: number; height: number } {
  const units = (rows: number) => rows + Math.min(rows, podium) * (PODIUM_FACTOR - 1);
  let shown = count;
  const spaceFor = () => space - (shown < count ? MORE_HEIGHT : 0);
  while (shown > 1 && units(shown) * ROW_HEIGHT.least > spaceFor()) shown -= 1;
  return { shown, height: Math.min(ROW_HEIGHT.most, spaceFor() / Math.max(units(shown), 1)) };
}

/** Draws the complete image. Returns false when the browser has no canvas. */
export function drawResultsImage(
  canvas: HTMLCanvasElement,
  format: ShareFormat,
  content: ResultsImage,
): boolean {
  const page = openImage(canvas, format, content.details);
  if (!page) return false;
  const { context, story, top, right, inner } = page;

  // The heading, in two lines when it is long.
  const size = story ? 76 : 66;
  context.font = `800 ${size}px system-ui, "Segoe UI", Roboto, sans-serif`;
  const lines = textLines(content.heading, (text) => context.measureText(text).width, inner);
  let y = top + (story ? 210 : 180);
  for (const text of lines) {
    line(context, text, MARGIN, y, { size, width: inner, weight: 800, color: COLORS.accent });
    y += size * 1.14;
  }
  if (content.event) {
    line(context, content.event, MARGIN, y - 14, { size: 36, width: inner, weight: 600 });
    y += 56;
  }

  const footer = footerLine(format);
  const start = y - size * 0.5;
  const gap = 10;
  const onPodium = content.rows.filter((row) => row.place <= LAST_PODIUM_PLACE).length;
  const { shown, height } = rowLayout(content.rows.length, onPodium, footer - 60 - start);
  let rowTop = start;
  content.rows.slice(0, shown).forEach((row) => {
    const podium = row.place <= LAST_PODIUM_PLACE;
    const rowHeight = height * (podium ? PODIUM_FACTOR : 1);
    const box = rowHeight - gap;
    rounded(context, MARGIN, rowTop, inner, box, 18);
    context.fillStyle = COLORS.panel;
    context.fill();
    context.strokeStyle = row.place === 1 ? COLORS.accent : COLORS.line;
    context.lineWidth = row.place === 1 ? 4 : 2;
    context.stroke();
    const text = Math.min(box * 0.5, podium ? 62 : 44);
    const base = rowTop + box / 2 + text * 0.36;
    const color = row.place === 1 ? COLORS.accent : COLORS.text;
    line(context, String(row.place), MARGIN + 62, base, {
      size: text,
      width: 80,
      weight: 800,
      color,
      align: 'center',
    });
    const total = line(context, row.total, right - 30, base, {
      size: text,
      width: inner * 0.4,
      weight: 800,
      color,
      align: 'right',
    });
    line(context, row.name, MARGIN + 124, base, {
      size: text,
      width: inner - 124 - total - 60,
      weight: podium ? 700 : 500,
    });
    rowTop += rowHeight;
  });
  if (shown < content.rows.length)
    line(context, content.more(content.rows.length - shown), MARGIN + 124, rowTop + 34, {
      size: 28,
      width: inner - 124,
      color: COLORS.soft,
    });

  drawOrigin(page, footer, content.tagline, content.address);
  return true;
}
