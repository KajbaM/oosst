/// <reference types="node" />
import { readdirSync, readFileSync } from 'node:fs';
import { dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { beforeAll, describe, expect, it } from 'vitest';
import { initSync } from '../../../pkg/oosst_wasm';
import {
  cardPrimitives,
  layoutFor,
  printPages,
  type Primitive,
  type PrintOptions,
  type PrintTarget,
} from './drawing';
import { textWidth } from './pdfText';
import { pdfDocument } from './pdfWriter';
import { svgDocument } from './svgWriter';

const here = dirname(fileURLToPath(import.meta.url));
const targetsDir = resolve(here, '../../../../data/targets');
const target = (id: string) =>
  JSON.parse(readFileSync(resolve(targetsDir, `${id}.json`), 'utf8')) as PrintTarget;
const allTargets = readdirSync(targetsDir).map((name) => target(name.replace(/\.json$/, '')));

beforeAll(() => {
  initSync({ module: readFileSync(resolve(here, '../../../pkg/oosst_wasm_bg.wasm')) });
});

const options = (overrides: Partial<PrintOptions> = {}): PrintOptions => ({
  k: 0.5,
  style: 'plain_black',
  outerRings: true,
  paper: 'a4',
  copies: 'one',
  rulerMeasuredMm: 100,
  footer: {
    discipline: '10 m Air Pistol',
    distanceM: 5,
    eyeOffsetM: 0.7,
    date: '2026-11-19',
    version: '0.1.0',
  },
  ...overrides,
});

const circles = (primitives: Primitive[]) =>
  primitives.filter((item): item is Extract<Primitive, { kind: 'circle' }> => item.kind === 'circle');

/** True when the primitive has a point strictly inside the circle of radius r around (cx, cy). */
function inside(item: Primitive, cx: number, cy: number, r: number): boolean {
  const near = (x: number, y: number) => Math.hypot(x - cx, y - cy) < r - 1e-6;
  switch (item.kind) {
    case 'circle':
      return item.r < r - 1e-6 && near(item.cx, item.cy);
    case 'line':
      return (
        near(item.x1, item.y1) ||
        near(item.x2, item.y2) ||
        near((item.x1 + item.x2) / 2, (item.y1 + item.y2) / 2)
      );
    case 'rect':
      return near(item.x + item.w / 2, item.y + item.h / 2) && item.w < 2 * r;
    case 'text':
      return near(item.x, item.y);
    case 'clip':
      return item.children.some((child) => inside(child, cx, cy, r));
  }
}

describe('FR-PAR-010 FR-TOOL-001 drawing list', () => {
  it('fr_par_010 the plain style has one filled black disc and nothing inside it, for each target', () => {
    for (const item of allTargets) {
      for (const outerRings of [true, false]) {
        const primitives = cardPrimitives(item, { style: 'plain_black', outerRings, scale: 0.5 });
        const cx = (item.card.width_mm * 0.5) / 2;
        const cy = (item.card.height_mm * 0.5) / 2;
        const r = (item.black.diameter_mm * 0.5) / 2;
        const discs = circles(primitives).filter((c) => c.fill === 'black');
        expect(discs, item.id).toHaveLength(1);
        expect(discs[0].r).toBeCloseTo(r, 9);
        expect(
          primitives.filter((p) => p !== discs[0] && inside(p, cx, cy, r)),
          item.id,
        ).toEqual([]);
      }
    }
  });

  it('fr_par_010 the outer-ring option draws only the rings outside the black', () => {
    const ap = target('issf_10m_air_pistol');
    const on = circles(cardPrimitives(ap, { style: 'plain_black', outerRings: true, scale: 1 })).filter(
      (c) => c.stroke,
    );
    expect(on.map((c) => 2 * c.r)).toEqual([155.5, 139.5, 123.5, 107.5, 91.5, 75.5]);
    const off = circles(cardPrimitives(ap, { style: 'plain_black', outerRings: false, scale: 1 })).filter(
      (c) => c.stroke,
    );
    expect(off).toEqual([]);
  });

  it('fr_par_010 the full style draws every ring, white lines inside the black, and the white parts', () => {
    const ap = target('issf_10m_air_pistol');
    const lines = circles(cardPrimitives(ap, { style: 'full', outerRings: false, scale: 1 })).filter(
      (c) => c.stroke,
    );
    expect(lines).toHaveLength(10);
    for (const line of lines) expect(line.stroke).toBe(2 * line.r < 59.5 - 1e-6 ? 'white' : 'black');
    // Order: the black disc before the ring lines.
    const full = cardPrimitives(ap, { style: 'full', outerRings: false, scale: 1 });
    const disc = full.findIndex((p) => p.kind === 'circle' && p.fill === 'black');
    const firstLine = full.findIndex((p) => p.kind === 'circle' && p.stroke);
    expect(disc).toBeLessThan(firstLine);
    // The AR 10 is a white dot; the rapid-fire target has white aiming lines.
    const ar = cardPrimitives(target('issf_10m_air_rifle'), { style: 'full', outerRings: false, scale: 1 });
    expect(circles(ar).some((c) => c.fill === 'white' && Math.abs(2 * c.r - 0.5) < 1e-9)).toBe(true);
    const rapid = cardPrimitives(target('issf_25m_rapid_fire_pistol'), {
      style: 'full',
      outerRings: false,
      scale: 1,
    });
    const aiming = rapid.filter((p) => p.kind === 'rect' && p.fill === 'white' && p.h === 5);
    expect(aiming).toHaveLength(2);
  });

  it('fr_tool_001 a printed ring line is at least 0.10 mm wide', () => {
    const ap = target('issf_10m_air_pistol');
    const thin = circles(cardPrimitives(ap, { style: 'full', outerRings: false, scale: 0.3 })).filter(
      (c) => c.stroke,
    );
    for (const line of thin) expect(line.width).toBe(0.1);
    const wide = circles(
      cardPrimitives(target('issf_25m_rapid_fire_pistol'), { style: 'full', outerRings: false, scale: 1 }),
    ).filter((c) => c.stroke);
    for (const line of wide) expect(line.width).toBeCloseTo(0.75, 9);
  });

  it('fr_tool_001 the centre marks are on the card edges and outside the black', () => {
    for (const item of allTargets) {
      const primitives = cardPrimitives(item, { style: 'full', outerRings: true, scale: 1 });
      const marks = primitives.filter((p) => p.kind === 'line');
      expect(marks.length, item.id).toBeGreaterThanOrEqual(4);
      const cx = item.card.width_mm / 2;
      const cy = item.card.height_mm / 2;
      for (const mark of marks.slice(0, 4)) {
        const onEdge =
          [mark.x1, mark.x2].some((x) => x === 0 || x === item.card.width_mm) ||
          [mark.y1, mark.y2].some((y) => y === 0 || y === item.card.height_mm);
        expect(onEdge, item.id).toBe(true);
        expect(Math.hypot(mark.x1 - cx, mark.y1 - cy)).toBeGreaterThan(item.black.diameter_mm / 2);
        expect(Math.hypot(mark.x2 - cx, mark.y2 - cy)).toBeGreaterThan(item.black.diameter_mm / 2);
      }
    }
  });

  it('fr_tool_001 the 10 m Air Pistol black is 31.70 mm at k = 0.5327', () => {
    const layout = layoutFor(target('issf_10m_air_pistol'), options({ k: 5.7 / 10.7 }));
    if (!layout.ok) throw new Error(layout.message);
    const pages = printPages(target('issf_10m_air_pistol'), options({ k: 5.7 / 10.7 }), layout.result);
    const disc = pages[0].primitives
      .flatMap((p) => (p.kind === 'clip' ? p.children : [p]))
      .find((p) => p.kind === 'circle' && p.fill === 'black');
    expect(disc && disc.kind === 'circle' ? (2 * disc.r).toFixed(2) : null).toBe('31.70');
  });

  it('fr_tool_001 the rulers, the footer and the tile labels', () => {
    const ap = target('issf_10m_air_pistol');
    const layout = layoutFor(ap, options());
    if (!layout.ok) throw new Error(layout.message);
    const [page] = printPages(ap, options(), layout.result);
    const texts = page.primitives
      .filter((p) => p.kind === 'text')
      .map((p) => (p.kind === 'text' ? p.text : ''));
    expect(texts).toContain('100 mm (true)');
    expect(texts).toContain('100 nominal mm');
    expect(texts.some((text) => text.includes('k = 0.5000') && text.includes('D = 5.00 m'))).toBe(true);
    const rulers = page.primitives.filter((p) => p.kind === 'line' && p.ruler);
    const lengths = rulers.map((p) => (p.kind === 'line' ? +(p.x2 - p.x1).toFixed(6) : 0));
    expect(lengths).toEqual([100, 50]);
    // 11 ticks per ruler.
    expect(page.primitives.filter((p) => p.kind === 'line' && p.tick).length).toBe(22);

    const big = target('issf_25m_precision_pistol');
    const tiled = layoutFor(big, options({ k: 1 }));
    if (!tiled.ok) throw new Error(tiled.message);
    const pages = printPages(big, options({ k: 1 }), tiled.result);
    expect(pages).toHaveLength(8);
    const label = (index: number) =>
      pages[index].primitives.some((p) => p.kind === 'text' && p.text.includes('row 2 / column 1'));
    expect(label(2)).toBe(true);
    expect(pages[1].primitives.filter((p) => p.kind === 'line' && p.ruler)).toEqual([]);
  });

  it('fr_tool_001 a long footer stays on a small sheet', () => {
    const ap = target('issf_10m_air_pistol');
    const small = options({ paper: { custom: { width_mm: 100, height_mm: 150 } } });
    const layout = layoutFor(ap, small);
    if (!layout.ok) throw new Error(layout.message);
    const { band } = layout.result;
    const [page] = printPages(ap, small, layout.result);
    const lines = page.primitives.flatMap((p) => (p.kind === 'text' && p.y >= band.y_mm + 20 ? [p] : []));
    expect(lines.length).toBeGreaterThan(2);
    for (const line of lines) {
      expect(textWidth(line.text, line.size)).toBeLessThanOrEqual(band.width_mm);
      expect(line.y).toBeLessThanOrEqual(band.y_mm + band.height_mm);
    }
    expect(lines.map((line) => line.text).join(' ')).toContain('k = 0.5000');
    expect(lines.map((line) => line.text).join(' ')).toContain('OOSST 0.1.0');
  });
});

describe('FR-TOOL-001 SVG writer', () => {
  it('fr_tool_001 writes the page size in mm and true circle radii', () => {
    const ap = target('issf_10m_air_pistol');
    const layout = layoutFor(ap, options());
    if (!layout.ok) throw new Error(layout.message);
    const svg = svgDocument(printPages(ap, options(), layout.result)[0]);
    const doc = new DOMParser().parseFromString(svg, 'image/svg+xml');
    const root = doc.documentElement;
    expect(root.getAttribute('width')).toBe('210mm');
    expect(root.getAttribute('height')).toBe('297mm');
    expect(root.getAttribute('viewBox')).toBe('0 0 210 297');
    const black = [...doc.querySelectorAll('circle')].find((c) => c.getAttribute('fill') === '#000000');
    expect(Number(black?.getAttribute('r'))).toBeCloseTo(29.75 / 2, 4);
    expect(doc.querySelector('parsererror')).toBeNull();
  });
});

describe('FR-TOOL-001 PDF writer', () => {
  const latin1 = (bytes: Uint8Array) => Array.from(bytes, (byte) => String.fromCharCode(byte)).join('');

  function check(bytes: Uint8Array) {
    const text = latin1(bytes);
    expect(text.startsWith('%PDF-1.4\n')).toBe(true);
    const xref = Number(/startxref\n(\d+)\n%%EOF\n?$/.exec(text)?.[1]);
    expect(text.slice(xref, xref + 4)).toBe('xref');
    const [, count] = /xref\n0 (\d+)\n/.exec(text.slice(xref))!;
    const rows = text
      .slice(xref)
      .split('\n')
      .slice(3, 2 + Number(count));
    rows.forEach((row, index) => {
      const offset = Number(row.slice(0, 10));
      expect(text.slice(offset, offset + `${index + 1} 0 obj`.length)).toBe(`${index + 1} 0 obj`);
    });
    return text;
  }

  it('fr_tool_001 writes a valid structure with the MediaBox of each paper', () => {
    const ap = target('issf_10m_air_pistol');
    const sizes: [PrintOptions['paper'], string][] = [
      ['a4', '595.2756 841.8898'],
      ['a3', '841.8898 1190.5512'],
      ['letter', '612 792'],
      [{ custom: { width_mm: 254, height_mm: 254 } }, '720 720'],
    ];
    for (const [paper, box] of sizes) {
      const layout = layoutFor(ap, options({ paper }));
      if (!layout.ok) throw new Error(layout.message);
      const text = check(pdfDocument(printPages(ap, options({ paper }), layout.result)));
      expect(text).toContain(`/MediaBox [0 0 ${box}]`);
      expect(text).toContain('/Count 1');
    }
  });

  it('fr_tool_001 writes one page per sheet, the radius in points and the footer text', () => {
    const big = target('issf_25m_precision_pistol');
    const layout = layoutFor(big, options({ k: 1 }));
    if (!layout.ok) throw new Error(layout.message);
    const text = check(pdfDocument(printPages(big, options({ k: 1 }), layout.result)));
    expect(text).toContain('/Count 8');

    const ap = target('issf_10m_air_pistol');
    const single = layoutFor(ap, options());
    if (!single.ok) throw new Error(single.message);
    const pdf = check(pdfDocument(printPages(ap, options(), single.result)));
    // The content uses mm with `cm`; a circle of r mm starts at cx + r.
    expect(pdf).toContain('2.834646 0 0 -2.834646 0 841.8898 cm');
    const circle = /% circle ([\d.]+) ([\d.]+) ([\d.]+) black fill\n([\d.]+) ([\d.]+) m/.exec(pdf);
    expect(circle).not.toBeNull();
    const [, cx, cy, r, mx, my] = circle!.map(Number);
    expect(mx).toBeCloseTo(cx + r, 4);
    expect(my).toBeCloseTo(cy, 4);
    expect(Math.abs(r * (72 / 25.4) - (29.75 / 2) * (72 / 25.4))).toBeLessThan(0.01);
    expect(pdf).toContain('(100 mm \\(true\\)) Tj');
  });
});
