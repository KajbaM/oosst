import {
  cardPrimitives,
  shiftPrimitive,
  type Primitive,
  type PrintPage,
  type PrintTarget,
} from '../tools/print/drawing';
import { shortText, textWidth, wrapText } from '../tools/print/pdfText';

/**
 * PDF session report pages (FR-PAR-015, docs/13 §8). A pure builder: the
 * input has the numbers from the core and the stored session; this module
 * only lays them out as the drawing list of the print tool (greyscale,
 * Helvetica). `pdfDocument` writes the pages.
 */

export type ReportSection = 'info' | 'target' | 'series' | 'graphs' | 'notes';
export const REPORT_SECTIONS: ReportSection[] = ['info', 'target', 'series', 'graphs', 'notes'];

export interface ReportShot {
  number: string;
  time: string;
  /** The score, with `*` for a shot outside its time window. */
  score: string;
  /** The shot is outside its time window. */
  late?: boolean;
  direction: string;
  values: string[];
  x_mm: number;
  y_mm: number;
}

export interface ReportFace {
  target: PrintTarget;
  projectile_mm: number;
}

export interface ReportInput {
  title: string;
  version: string;
  labels: Record<string, string>;
  info: [string, string][];
  /** The target faces with their shots; a session has more than one after a target swap. */
  faces: (ReportFace & {
    shots: ReportShot[];
    group: { mpi: [number, number] | null; spread: [number, number] | null; caption: string };
  })[];
  columns: string[];
  series: { title: string; total: string; shots: ReportShot[]; face: ReportFace }[];
  trend: { points: [number, number][]; average: [number, number][]; caption: string };
  correlation: {
    points: [number, number][];
    line: [number, number][] | null;
    caption: string;
    x: string;
    y: string;
  };
  notes: string[];
}

const PAGE = { width_mm: 210, height_mm: 297 };
const MARGIN = 15;
const FOOTER = 10;
const FOOTER_TEXT = 2.4;
const LINE = 4.2;
const TEXT = 3;
const WIDTH = PAGE.width_mm - 2 * MARGIN;

/** Pages with a cursor; a block that does not fit starts a new page. */
class Layout {
  pages: PrintPage[] = [];
  private current: Primitive[] = [];
  y = MARGIN;

  constructor(private footer: (page: number) => string) {
    this.newPage();
  }

  newPage() {
    if (this.pages.length) this.finish();
    this.current = [];
    this.pages.push({ ...PAGE, primitives: this.current });
    this.y = MARGIN;
  }

  private finish() {
    const index = this.pages.length;
    this.current.push({
      kind: 'text',
      x: MARGIN,
      y: PAGE.height_mm - MARGIN / 2,
      size: FOOTER_TEXT,
      text: this.footer(index),
      fill: 'grey',
    });
  }

  done(): PrintPage[] {
    this.finish();
    return this.pages;
  }

  /** Makes room for `height` mm. */
  need(height: number) {
    if (this.y + height > PAGE.height_mm - MARGIN - FOOTER) this.newPage();
  }

  add(item: Primitive) {
    this.current.push(item);
  }

  /** Adds `text` with a line break at the right margin. */
  text(text: string, x = MARGIN, size = TEXT, fill: 'black' | 'grey' = 'black') {
    for (const line of wrapText(text, size, MARGIN + WIDTH - x)) {
      this.need(LINE);
      this.add({ kind: 'text', x, y: this.y + size * 0.8, size, text: line, fill });
      this.y += Math.max(LINE, size * 1.4);
    }
  }

  heading(text: string) {
    this.need(LINE * 3);
    this.y += LINE / 2;
    this.text(text, MARGIN, 4.4);
    this.add({
      kind: 'line',
      x1: MARGIN,
      y1: this.y - 1,
      x2: MARGIN + WIDTH,
      y2: this.y - 1,
      stroke: 'grey',
      width: 0.2,
    });
  }
}

/**
 * A target with shots, scaled to a square of `size` mm at (x, y). A shot far
 * from the card is not in the square; `outside` is the number of these shots.
 */
function targetBlock(
  { target, projectile_mm }: ReportFace,
  shots: ReportShot[],
  x: number,
  y: number,
  size: number,
  group?: ReportInput['faces'][number]['group'],
): { items: Primitive[]; outside: number } {
  const card = Math.max(target.card.width_mm, target.card.height_mm);
  const scale = size / card;
  const face = cardPrimitives(target, { style: 'full', outerRings: true, scale });
  const at = (mx: number, my: number): [number, number] => [
    x + (target.card.width_mm * scale) / 2 + mx * scale,
    y + (target.card.height_mm * scale) / 2 - my * scale,
  ];
  const out = face.map((item) => shiftPrimitive(item, x, y));
  let outside = 0;
  const r = Math.max((projectile_mm * scale) / 2, 0.6);
  for (const shot of shots) {
    const [cx, cy] = at(shot.x_mm, shot.y_mm);
    if (cx < x || cx > x + size || cy < y || cy > y + size) outside += 1;
    out.push({ kind: 'circle', cx, cy, r, fill: 'grey', stroke: 'black', width: 0.15 });
  }
  if (group?.spread) {
    const [a, b] = group.spread.map((index) => shots[index]).filter(Boolean);
    if (a && b) {
      const [x1, y1] = at(a.x_mm, a.y_mm);
      const [x2, y2] = at(b.x_mm, b.y_mm);
      out.push({ kind: 'line', x1, y1, x2, y2, stroke: 'grey', width: 0.3 });
    }
  }
  if (group?.mpi) {
    const [cx, cy] = at(group.mpi[0], group.mpi[1]);
    out.push({ kind: 'line', x1: cx - 2, y1: cy, x2: cx + 2, y2: cy, stroke: 'black', width: 0.3 });
    out.push({ kind: 'line', x1: cx, y1: cy - 2, x2: cx, y2: cy + 2, stroke: 'black', width: 0.3 });
  }
  return { items: [{ kind: 'clip', x, y, w: size, h: size, children: out }], outside };
}

/** The space between two table columns. */
const COLUMN_GAP = 2;
const TABLE_TEXT = 2.6;

/**
 * The columns of each table part, with the first column in each part: the
 * columns that do not fit in the page width go to the next part.
 */
function tableParts(header: string[], rows: string[][]): { column: number; width: number }[][] {
  const widths = header.map(
    (title, index) =>
      Math.max(
        ...[title, ...rows.map((cells) => cells[index] ?? '')].map((cell) => textWidth(cell, TABLE_TEXT)),
      ) + COLUMN_GAP,
  );
  const parts: number[][] = [[]];
  let used = widths[0];
  for (let column = 1; column < header.length; column += 1) {
    const part = parts[parts.length - 1];
    if (used + widths[column] > WIDTH && part.length) {
      parts.push([column]);
      used = widths[0] + widths[column];
    } else {
      part.push(column);
      used += widths[column];
    }
  }
  return parts.map((part) => {
    const columns = [0, ...part];
    const equal = WIDTH / columns.length;
    if (columns.every((column) => widths[column] <= equal))
      return columns.map((column) => ({ column, width: equal }));
    const free = WIDTH - columns.reduce((sum, column) => sum + widths[column], 0);
    const extra = Math.max(0, free / columns.length);
    return columns.map((column) => ({ column, width: widths[column] + extra }));
  });
}

function table(layout: Layout, header: string[], rows: string[][]) {
  const height = LINE * 0.85;
  tableParts(header, rows).forEach((part, index) => {
    const row = (cells: string[], fill: 'black' | 'grey') => {
      let x = MARGIN;
      for (const { column, width } of part) {
        layout.add({ kind: 'text', x, y: layout.y + 2.4, size: TABLE_TEXT, text: cells[column] ?? '', fill });
        x += width;
      }
      layout.y += height;
    };
    if (index > 0) layout.y += LINE / 2;
    layout.need(height * 2);
    row(header, 'grey');
    for (const cells of rows) {
      // A table that continues on a new page repeats its header.
      const page = layout.pages.length;
      layout.need(height);
      if (layout.pages.length !== page) row(header, 'grey');
      row(cells, 'black');
    }
  });
}

/** A plot box with points, lines and a caption. */
function plot(
  layout: Layout,
  title: string,
  series: { points: [number, number][]; dots: boolean; dashed?: boolean }[],
  caption: string,
  axes: [string, string],
) {
  const height = 55;
  layout.need(height + LINE * 3);
  layout.text(title, MARGIN, 3.4);
  const box = { x: MARGIN + 10, y: layout.y, w: WIDTH - 10, h: height };
  layout.add({ kind: 'rect', x: box.x, y: box.y, w: box.w, h: box.h, stroke: 'grey', width: 0.2 });
  const all = series.flatMap((item) => item.points);
  if (all.length) {
    const xs = all.map((point) => point[0]);
    const ys = all.map((point) => point[1]);
    const [x0, x1] = [Math.min(...xs), Math.max(...xs)];
    const [y0, y1] = [Math.min(...ys), Math.max(...ys)];
    const px = (value: number) => box.x + 2 + ((value - x0) / (x1 - x0 || 1)) * (box.w - 4);
    const py = (value: number) => box.y + box.h - 2 - ((value - y0) / (y1 - y0 || 1)) * (box.h - 4);
    layout.add({ kind: 'text', x: MARGIN, y: box.y + 3, size: 2.4, text: format(y1), fill: 'grey' });
    layout.add({ kind: 'text', x: MARGIN, y: box.y + box.h, size: 2.4, text: format(y0), fill: 'grey' });
    layout.add({ kind: 'text', x: box.x, y: box.y + box.h + 3, size: 2.4, text: format(x0), fill: 'grey' });
    layout.add({
      kind: 'text',
      x: box.x + box.w - 8,
      y: box.y + box.h + 3,
      size: 2.4,
      text: format(x1),
      fill: 'grey',
    });
    for (const item of series) {
      item.points.forEach((point, index) => {
        if (item.dots) {
          layout.add({ kind: 'circle', cx: px(point[0]), cy: py(point[1]), r: 0.6, fill: 'black' });
        } else if (index > 0 && !(item.dashed && index % 2 === 1)) {
          const previous = item.points[index - 1];
          layout.add({
            kind: 'line',
            x1: px(previous[0]),
            y1: py(previous[1]),
            x2: px(point[0]),
            y2: py(point[1]),
            stroke: item.dashed ? 'grey' : 'black',
            width: 0.3,
          });
        }
      });
    }
  }
  layout.y += height + LINE;
  layout.text(`${axes[0]} / ${axes[1]} · ${caption}`, MARGIN, 2.6, 'grey');
}

const format = (value: number) => String(Number(value.toFixed(2)));

/** The report pages of the selected sections (FR-PAR-015). */
export function reportPages(input: ReportInput, sections: ReadonlySet<ReportSection>): PrintPage[] {
  const L = input.labels;
  const layout = new Layout((page) => {
    // A long title does not push the page number off the paper.
    const end = ` · ${L.page} ${page} · OOSST ${input.version}`;
    return shortText(input.title, FOOTER_TEXT, WIDTH - textWidth(end, FOOTER_TEXT)) + end;
  });
  layout.text(input.title, MARGIN, 6);
  layout.y += 2;
  if (sections.has('info')) {
    layout.heading(L.info);
    // The names of the series of a match with stages are long.
    const keys = Math.max(...input.info.map(([key]) => textWidth(key, TEXT))) + COLUMN_GAP;
    const x = MARGIN + Math.min(Math.max(keys, 45), WIDTH / 2);
    for (const [key, value] of input.info) {
      const left = wrapText(key, TEXT, x - MARGIN - COLUMN_GAP);
      const right = wrapText(value, TEXT, MARGIN + WIDTH - x);
      for (let line = 0; line < Math.max(left.length, right.length); line += 1) {
        layout.need(LINE);
        const y = layout.y + 2.4;
        if (left[line])
          layout.add({ kind: 'text', x: MARGIN, y, size: TEXT, text: left[line], fill: 'grey' });
        if (right[line]) layout.add({ kind: 'text', x, y, size: TEXT, text: right[line], fill: 'black' });
        layout.y += LINE;
      }
    }
  }
  if (sections.has('target')) {
    layout.heading(L.target);
    const size = 120;
    for (const face of input.faces) {
      layout.need(size + LINE * 3);
      const x = MARGIN + (WIDTH - size) / 2;
      const block = targetBlock(face, face.shots, x, layout.y, size, face.group);
      block.items.forEach((item) => layout.add(item));
      layout.y += size + 2;
      const name = input.faces.length > 1 ? `${face.target.name} · ` : '';
      layout.text(`${name}${face.group.caption}`, MARGIN, 2.8, 'grey');
      if (block.outside) layout.text(`${L.outside}: ${block.outside}`, MARGIN, 2.8, 'grey');
    }
  }
  if (sections.has('series')) {
    layout.heading(L.series);
    for (const series of input.series) {
      const size = 45;
      layout.need(size + LINE * 5);
      layout.text(`${series.title} · ${series.total}`, MARGIN, 3.4);
      const block = targetBlock(series.face, series.shots, MARGIN, layout.y, size);
      block.items.forEach((item) => layout.add(item));
      layout.y += size + 2;
      if (block.outside) layout.text(`${L.outside}: ${block.outside}`, MARGIN, 2.8, 'grey');
      table(
        layout,
        input.columns,
        series.shots.map((shot) => [shot.number, shot.time, shot.score, shot.direction, ...shot.values]),
      );
      if (series.shots.some((shot) => shot.late)) layout.text(L.window, MARGIN, 2.6, 'grey');
      layout.y += LINE / 2;
    }
  }
  if (sections.has('graphs')) {
    layout.heading(L.graphs);
    plot(
      layout,
      L.trend,
      [
        { points: input.trend.points, dots: true },
        { points: input.trend.average, dots: false, dashed: true },
      ],
      input.trend.caption,
      [L.shotNumber, L.score],
    );
    plot(
      layout,
      L.correlation,
      [
        { points: input.correlation.points, dots: true },
        ...(input.correlation.line ? [{ points: input.correlation.line, dots: false }] : []),
      ],
      input.correlation.caption,
      [input.correlation.x, input.correlation.y],
    );
  }
  if (sections.has('notes')) {
    layout.heading(L.notes);
    if (input.notes.length === 0) layout.text(L.noNotes, MARGIN, TEXT, 'grey');
    for (const note of input.notes) layout.text(note);
  }
  return layout.done();
}
