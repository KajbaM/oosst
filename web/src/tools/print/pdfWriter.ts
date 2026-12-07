import type { Color, Primitive, PrintPage } from './drawing';

/**
 * A small PDF 1.4 writer for the drawing list (FR-TOOL-001, design decision
 * 3): one page per sheet, uncompressed content streams, circles as four
 * Bézier curves, and the standard font Helvetica with WinAnsi encoding. The
 * content works in mm with y down: `cm` scales by 72 / 25.4 and flips y.
 */

const PT_PER_MM = 72 / 25.4;
/** The Bézier control distance of a quarter circle. */
const KAPPA = 0.5522847498;
const GREY: Record<Color, string> = { black: '0', white: '1', grey: '0.6' };

const num = (value: number) => String(Number(value.toFixed(4)));

/** Latin-1 text in WinAnsi; other characters become a plain equivalent. */
function winAnsi(text: string): string {
  const special: Record<string, string> = { '−': '-', '–': '\x96', '—': '\x97', '’': '\x92' };
  return Array.from(text, (char) => {
    if (special[char]) return special[char];
    const code = char.charCodeAt(0);
    return code < 128 || (code >= 160 && code <= 255) ? char : '?';
  }).join('');
}

function pdfString(text: string): string {
  return `(${winAnsi(text).replace(/[\\()]/g, (char) => `\\${char}`)})`;
}

function circlePath(cx: number, cy: number, r: number): string {
  const c = r * KAPPA;
  return [
    `${num(cx + r)} ${num(cy)} m`,
    `${num(cx + r)} ${num(cy + c)} ${num(cx + c)} ${num(cy + r)} ${num(cx)} ${num(cy + r)} c`,
    `${num(cx - c)} ${num(cy + r)} ${num(cx - r)} ${num(cy + c)} ${num(cx - r)} ${num(cy)} c`,
    `${num(cx - r)} ${num(cy - c)} ${num(cx - c)} ${num(cy - r)} ${num(cx)} ${num(cy - r)} c`,
    `${num(cx + c)} ${num(cy - r)} ${num(cx + r)} ${num(cy - c)} ${num(cx + r)} ${num(cy)} c`,
  ].join('\n');
}

/** The paint operator, after the colour and width operators. */
function paint(fill?: Color, stroke?: Color, width?: number): { setup: string; op: string } {
  const setup: string[] = [];
  if (fill) setup.push(`${GREY[fill]} g`);
  if (stroke) setup.push(`${GREY[stroke]} G`, `${num(width ?? 0.1)} w`);
  return { setup: setup.join(' '), op: fill && stroke ? 'B' : fill ? 'f' : 'S' };
}

function content(item: Primitive): string {
  switch (item.kind) {
    case 'circle': {
      const { setup, op } = paint(item.fill, item.stroke, item.width);
      const how = item.fill ? `${item.fill} fill` : `${item.stroke} stroke`;
      return `${setup}\n% circle ${num(item.cx)} ${num(item.cy)} ${num(item.r)} ${how}\n${circlePath(item.cx, item.cy, item.r)}\n${op}`;
    }
    case 'line':
      return `${GREY[item.stroke]} G ${num(item.width)} w\n${num(item.x1)} ${num(item.y1)} m ${num(item.x2)} ${num(item.y2)} l S`;
    case 'rect': {
      const { setup, op } = paint(item.fill, item.stroke, item.width);
      return `${setup}\n${num(item.x)} ${num(item.y)} ${num(item.w)} ${num(item.h)} re ${op}`;
    }
    case 'text':
      // The text matrix flips y back, so the glyphs are upright.
      return `${GREY[item.fill]} g\nBT /F1 ${num(item.size)} Tf 1 0 0 -1 ${num(item.x)} ${num(item.y)} Tm ${pdfString(item.text)} Tj ET`;
    case 'clip':
      return `q\n${num(item.x)} ${num(item.y)} ${num(item.w)} ${num(item.h)} re W n\n${item.children.map(content).join('\n')}\nQ`;
  }
}

/** The PDF document of the pages, as bytes. */
export function pdfDocument(pages: PrintPage[]): Uint8Array<ArrayBuffer> {
  // Objects: 1 catalog, 2 page tree, 3 font, then a page and its content per sheet.
  const objects: string[] = [];
  const pageIds = pages.map((_, index) => 4 + index * 2);
  objects.push('<< /Type /Catalog /Pages 2 0 R >>');
  objects.push(
    `<< /Type /Pages /Kids [${pageIds.map((id) => `${id} 0 R`).join(' ')}] /Count ${pages.length} >>`,
  );
  objects.push('<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>');
  for (const [index, page] of pages.entries()) {
    const width = page.width_mm * PT_PER_MM;
    const height = page.height_mm * PT_PER_MM;
    const stream = [
      `q ${PT_PER_MM.toFixed(6)} 0 0 -${PT_PER_MM.toFixed(6)} 0 ${num(height)} cm`,
      '1 J 0 j',
      ...page.primitives.map(content),
      'Q',
    ].join('\n');
    objects.push(
      `<< /Type /Page /Parent 2 0 R /MediaBox [0 0 ${num(width)} ${num(height)}] /Resources << /Font << /F1 3 0 R >> >> /Contents ${pageIds[index] + 1} 0 R >>`,
    );
    objects.push(`<< /Length ${stream.length} >>\nstream\n${stream}\nendstream`);
  }

  let out = '%PDF-1.4\n%\xe2\xe3\xcf\xd3\n';
  const offsets: number[] = [];
  objects.forEach((body, index) => {
    offsets.push(out.length);
    out += `${index + 1} 0 obj\n${body}\nendobj\n`;
  });
  const xref = out.length;
  out += `xref\n0 ${objects.length + 1}\n0000000000 65535 f \n`;
  out += offsets.map((offset) => `${String(offset).padStart(10, '0')} 00000 n \n`).join('');
  out += `trailer\n<< /Size ${objects.length + 1} /Root 1 0 R >>\nstartxref\n${xref}\n%%EOF\n`;
  // Every character is one byte (WinAnsi), so the string length is the byte length.
  return Uint8Array.from(out, (char) => char.charCodeAt(0));
}
