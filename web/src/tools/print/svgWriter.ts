import type { Color, Primitive, PrintPage } from './drawing';

/**
 * Writes one page of the drawing list as SVG in true mm (FR-TOOL-001): the
 * `width` and `height` are in `mm`, and one user unit is 1 mm.
 */

const COLORS: Record<Color, string> = { black: '#000000', white: '#ffffff', grey: '#999999' };

const num = (value: number) => String(Number(value.toFixed(4)));

function escape(text: string): string {
  return text.replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;').replace(/"/g, '&quot;');
}

function paint(fill?: Color, stroke?: Color, width?: number): string {
  const parts = [`fill="${fill ? COLORS[fill] : 'none'}"`];
  if (stroke) parts.push(`stroke="${COLORS[stroke]}"`, `stroke-width="${num(width ?? 0.1)}"`);
  return parts.join(' ');
}

function element(item: Primitive, clips: string[]): string {
  switch (item.kind) {
    case 'circle':
      return `<circle cx="${num(item.cx)}" cy="${num(item.cy)}" r="${num(item.r)}" ${paint(item.fill, item.stroke, item.width)}/>`;
    case 'line':
      return `<line x1="${num(item.x1)}" y1="${num(item.y1)}" x2="${num(item.x2)}" y2="${num(item.y2)}" ${paint(undefined, item.stroke, item.width)}/>`;
    case 'rect':
      return `<rect x="${num(item.x)}" y="${num(item.y)}" width="${num(item.w)}" height="${num(item.h)}" ${paint(item.fill, item.stroke, item.width)}/>`;
    case 'text':
      return `<text x="${num(item.x)}" y="${num(item.y)}" font-family="Helvetica, Arial, sans-serif" font-size="${num(item.size)}" fill="${COLORS[item.fill]}">${escape(item.text)}</text>`;
    case 'clip': {
      const id = `clip${clips.length}`;
      clips.push(
        `<clipPath id="${id}"><rect x="${num(item.x)}" y="${num(item.y)}" width="${num(item.w)}" height="${num(item.h)}"/></clipPath>`,
      );
      return `<g clip-path="url(#${id})">${item.children.map((child) => element(child, clips)).join('')}</g>`;
    }
  }
}

/** The SVG document of one page. */
export function svgDocument(page: PrintPage): string {
  const clips: string[] = [];
  const body = page.primitives.map((item) => element(item, clips)).join('\n');
  const width = num(page.width_mm);
  const height = num(page.height_mm);
  return [
    '<?xml version="1.0" encoding="UTF-8"?>',
    `<svg xmlns="http://www.w3.org/2000/svg" width="${width}mm" height="${height}mm" viewBox="0 0 ${width} ${height}">`,
    `<defs>${clips.join('')}</defs>`,
    `<rect x="0" y="0" width="${width}" height="${height}" fill="#ffffff"/>`,
    body,
    '</svg>',
    '',
  ].join('\n');
}
