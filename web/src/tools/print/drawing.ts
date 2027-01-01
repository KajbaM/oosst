import { print_layout_json } from '../../../pkg/oosst_wasm';
import { t } from '../../i18n';
import type { ToolAnswer } from '../toolsModel';
import { wrapText } from './pdfText';

/**
 * The drawing list of the target print tool (FR-TOOL-001, FR-PAR-010,
 * docs/13 §9, §10.1). Geometry comes only from the target definition. All
 * values are printed mm, y down. `svgWriter` and `pdfWriter` write the same
 * list, so the SVG and the PDF have the same geometry.
 */

export type Color = 'black' | 'white' | 'grey';

export type Primitive =
  | { kind: 'circle'; cx: number; cy: number; r: number; fill?: Color; stroke?: Color; width?: number }
  | {
      kind: 'line';
      x1: number;
      y1: number;
      x2: number;
      y2: number;
      stroke: Color;
      width: number;
      ruler?: boolean;
      tick?: boolean;
    }
  | { kind: 'rect'; x: number; y: number; w: number; h: number; fill?: Color; stroke?: Color; width?: number }
  | { kind: 'text'; x: number; y: number; size: number; text: string; fill: Color }
  | { kind: 'clip'; x: number; y: number; w: number; h: number; children: Primitive[] };

export interface PrintPage {
  width_mm: number;
  height_mm: number;
  primitives: Primitive[];
}

/** The target fields of the print (`GET /api/v1/targets/{id}`). */
export interface PrintTarget {
  id: string;
  name: string;
  card: { width_mm: number; height_mm: number };
  black: { diameter_mm: number };
  rings: { score: number; diameter_mm: number }[];
  ring_line_width_mm: number;
  white_center_dot: boolean;
  white_aiming_lines?: { length_mm: number; width_mm: number } | null;
}

export type PrintStyle = 'plain_black' | 'full';
export type PrintPaperChoice = 'a4' | 'a3' | 'letter' | { custom: { width_mm: number; height_mm: number } };

export interface PrintOptions {
  k: number;
  style: PrintStyle;
  outerRings: boolean;
  paper: PrintPaperChoice;
  copies: 'one' | 'fill';
  rulerMeasuredMm: number;
  footer: {
    discipline: string;
    /** Null when the user entered k directly. */
    distanceM: number | null;
    eyeOffsetM: number | null;
    date: string;
    version: string;
  };
}

interface Point {
  x_mm: number;
  y_mm: number;
}
interface Rect {
  x_mm: number;
  y_mm: number;
  width_mm: number;
  height_mm: number;
}

/** The core page layout (`geometry::reduced::print_layout`). */
export interface PrintLayout {
  page_width_mm: number;
  page_height_mm: number;
  landscape: boolean;
  factor: number;
  card_width_mm: number;
  card_height_mm: number;
  area: Rect;
  band: Rect;
  columns: number;
  rows: number;
  overlap_mm: number;
  alignment_marks: Point[];
  true_ruler_mm: number;
  nominal_ruler_mm: number;
  sheets: { row: number; column: number; cards: Point[]; clip: Rect; rulers: boolean }[];
}

/** The narrowest printed line (docs/13 §10.1). */
export const MIN_LINE_MM = 0.1;
const EPS = 1e-6;
const OUTLINE_MM = 0.1;
const MARK_MM = 5;
const CROSS_MM = 3;
/** The text size of the footer. */
const FOOTER_MM = 2.5;

/** The page layout from the core. */
export function layoutFor(target: PrintTarget, options: PrintOptions): ToolAnswer<PrintLayout> {
  const answer = JSON.parse(
    print_layout_json(
      JSON.stringify({
        card_width_mm: target.card.width_mm,
        card_height_mm: target.card.height_mm,
        k: options.k,
        ruler_measured_mm: options.rulerMeasuredMm,
        paper: options.paper,
        copies: options.copies,
      }),
    ),
  ) as { ok: true; result: PrintLayout } | { ok: false; field: string | null; message: string };
  return answer;
}

/**
 * The card in card coordinates: origin at the top-left corner, `scale`
 * printed mm per nominal mm (k times the printer correction).
 */
export function cardPrimitives(
  target: PrintTarget,
  { style, outerRings, scale }: { style: PrintStyle; outerRings: boolean; scale: number },
): Primitive[] {
  const width = target.card.width_mm * scale;
  const height = target.card.height_mm * scale;
  const cx = width / 2;
  const cy = height / 2;
  const black = target.black.diameter_mm;
  const lineWidth = Math.max(target.ring_line_width_mm * scale, MIN_LINE_MM);
  const out: Primitive[] = [
    { kind: 'rect', x: 0, y: 0, w: width, h: height, fill: 'white', stroke: 'grey', width: OUTLINE_MM },
  ];

  // Centre marks on the four card edges, never inside the black.
  const room = ((Math.min(target.card.width_mm, target.card.height_mm) - black) / 2) * scale;
  const mark = Math.min(MARK_MM, room * 0.6);
  out.push(
    { kind: 'line', x1: cx, y1: 0, x2: cx, y2: mark, stroke: 'black', width: MIN_LINE_MM * 2 },
    { kind: 'line', x1: cx, y1: height, x2: cx, y2: height - mark, stroke: 'black', width: MIN_LINE_MM * 2 },
    { kind: 'line', x1: 0, y1: cy, x2: mark, y2: cy, stroke: 'black', width: MIN_LINE_MM * 2 },
    { kind: 'line', x1: width, y1: cy, x2: width - mark, y2: cy, stroke: 'black', width: MIN_LINE_MM * 2 },
  );

  const rings = [...target.rings].sort((a, b) => b.diameter_mm - a.diameter_mm);
  const ringLine = (diameter: number, stroke: Color): Primitive => ({
    kind: 'circle',
    cx,
    cy,
    r: (diameter * scale) / 2,
    stroke,
    width: lineWidth,
  });
  const outside = rings.filter((ring) => ring.diameter_mm > black + EPS);
  out.push({ kind: 'circle', cx, cy, r: (black * scale) / 2, fill: 'black' });

  if (style === 'plain_black') {
    if (outerRings) out.push(...outside.map((ring) => ringLine(ring.diameter_mm, 'black')));
    return out;
  }

  // Full official target: the white parts, then every ring line; white
  // inside the black area.
  const ten = rings.find((ring) => ring.score === 10);
  if (target.white_center_dot && ten)
    out.push({ kind: 'circle', cx, cy, r: (ten.diameter_mm * scale) / 2, fill: 'white' });
  const aiming = target.white_aiming_lines;
  if (aiming) {
    // Horizontal, left and right of the centre, ending at the black edge.
    const length = aiming.length_mm * scale;
    const thick = aiming.width_mm * scale;
    const edge = (black * scale) / 2;
    out.push(
      { kind: 'rect', x: cx - edge, y: cy - thick / 2, w: length, h: thick, fill: 'white' },
      { kind: 'rect', x: cx + edge - length, y: cy - thick / 2, w: length, h: thick, fill: 'white' },
    );
  }
  out.push(
    ...rings.map((ring) => ringLine(ring.diameter_mm, ring.diameter_mm < black - EPS ? 'white' : 'black')),
  );
  return out;
}

function translate(item: Primitive, dx: number, dy: number): Primitive {
  switch (item.kind) {
    case 'circle':
      return { ...item, cx: item.cx + dx, cy: item.cy + dy };
    case 'line':
      return { ...item, x1: item.x1 + dx, y1: item.y1 + dy, x2: item.x2 + dx, y2: item.y2 + dy };
    case 'rect':
    case 'text':
      return { ...item, x: item.x + dx, y: item.y + dy };
    case 'clip':
      return {
        ...item,
        x: item.x + dx,
        y: item.y + dy,
        children: item.children.map((c) => translate(c, dx, dy)),
      };
  }
}

/** A ruler of `length` mm with a tick at each tenth, and its label. */
function ruler(x: number, y: number, length: number, label: string): Primitive[] {
  const out: Primitive[] = [
    { kind: 'line', x1: x, y1: y, x2: x + length, y2: y, stroke: 'black', width: 0.2, ruler: true },
  ];
  for (let i = 0; i <= 10; i += 1) {
    const tickX = x + (length * i) / 10;
    const tall = i % 5 === 0 ? 3 : 2;
    out.push({
      kind: 'line',
      x1: tickX,
      y1: y,
      x2: tickX,
      y2: y + tall,
      stroke: 'black',
      width: 0.15,
      tick: true,
    });
  }
  out.push({ kind: 'text', x: x + length + 3, y: y + 2.5, size: 2.8, text: label, fill: 'black' });
  return out;
}

/** The footer text of a print. */
export function footerText(target: PrintTarget, options: PrintOptions, layout: PrintLayout): string {
  const { footer } = options;
  const correction = (layout.factor - 1) * 100;
  const values = {
    target: target.name,
    discipline: footer.discipline,
    k: options.k.toFixed(4),
    correction: `${correction >= 0 ? '+' : '-'}${Math.abs(correction).toFixed(2)}`,
    date: footer.date,
    version: footer.version,
  };
  return footer.distanceM === null
    ? t('print.footerManual', values)
    : t('print.footer', {
        ...values,
        distance: footer.distanceM.toFixed(2),
        offset: (footer.eyeOffsetM ?? 0).toFixed(2),
      });
}

/** The pages of a print: one per sheet of the layout. */
export function printPages(target: PrintTarget, options: PrintOptions, layout: PrintLayout): PrintPage[] {
  const scale = options.k * layout.factor;
  const card = cardPrimitives(target, { style: options.style, outerRings: options.outerRings, scale });
  const footer = footerText(target, options, layout);
  const tiled = layout.sheets.length > 1;
  return layout.sheets.map((sheet) => {
    const children: Primitive[] = [];
    for (const origin of sheet.cards) {
      children.push(...card.map((item) => translate(item, origin.x_mm, origin.y_mm)));
      for (const mark of layout.alignment_marks) {
        const x = origin.x_mm + mark.x_mm;
        const y = origin.y_mm + mark.y_mm;
        children.push(
          { kind: 'line', x1: x - CROSS_MM, y1: y, x2: x + CROSS_MM, y2: y, stroke: 'grey', width: 0.2 },
          { kind: 'line', x1: x, y1: y - CROSS_MM, x2: x, y2: y + CROSS_MM, stroke: 'grey', width: 0.2 },
        );
      }
    }
    const clip = sheet.clip;
    const primitives: Primitive[] = [
      { kind: 'clip', x: clip.x_mm, y: clip.y_mm, w: clip.width_mm, h: clip.height_mm, children },
    ];
    const band = layout.band;
    if (sheet.rulers) {
      primitives.push(
        ...ruler(band.x_mm, band.y_mm + 2, layout.true_ruler_mm, t('print.trueRuler')),
        ...ruler(band.x_mm, band.y_mm + 11, layout.nominal_ruler_mm, t('print.nominalRuler')),
      );
    }
    const lines = [footer, t('print.actualSize')].flatMap((text) => wrapText(text, FOOTER_MM, band.width_mm));
    if (tiled)
      lines.unshift(
        t('print.tile', { row: sheet.row, column: sheet.column, rows: layout.rows, columns: layout.columns }),
      );
    // More lines than three are smaller, so that they stay in the band.
    const shrink = Math.min(1, 3 / lines.length);
    lines.forEach((text, index) =>
      primitives.push({
        kind: 'text',
        x: band.x_mm,
        y: band.y_mm + 20 + index * 3.3 * shrink,
        size: FOOTER_MM * shrink,
        text,
        fill: 'black',
      }),
    );
    return { width_mm: layout.page_width_mm, height_mm: layout.page_height_mm, primitives };
  });
}

/** `item` moved by (dx, dy) mm on the page. */
export function shiftPrimitive(item: Primitive, dx: number, dy: number): Primitive {
  switch (item.kind) {
    case 'circle':
      return { ...item, cx: item.cx + dx, cy: item.cy + dy };
    case 'line':
      return { ...item, x1: item.x1 + dx, y1: item.y1 + dy, x2: item.x2 + dx, y2: item.y2 + dy };
    case 'rect':
    case 'text':
      return { ...item, x: item.x + dx, y: item.y + dy };
    case 'clip':
      return {
        ...item,
        x: item.x + dx,
        y: item.y + dy,
        children: item.children.map((child) => shiftPrimitive(child, dx, dy)),
      };
  }
}
