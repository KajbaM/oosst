/**
 * Text of the PDF writer (FR-TOOL-001, FR-PAR-015): the one-byte codes of
 * the standard font Helvetica and the text widths for line breaks.
 */

/** WinAnsi characters of the codes 0x80 to 0x9F; a space has no character. */
const WIN_ANSI_80 = '€ ‚ƒ„…†‡ˆ‰Š‹Œ Ž  ‘’“”•–—˜™š›œ žŸ';

/**
 * Letters of the standard Latin character set of Helvetica that WinAnsi does
 * not have, with their glyph names. They get codes that WinAnsi does not use.
 */
const EXTRA: [string, string][] = [
  ['č', 'ccaron'],
  ['Č', 'Ccaron'],
  ['ć', 'cacute'],
  ['Ć', 'Cacute'],
  ['đ', 'dcroat'],
  ['Đ', 'Dcroat'],
  ['ł', 'lslash'],
  ['Ł', 'Lslash'],
  ['ą', 'aogonek'],
  ['Ą', 'Aogonek'],
  ['ę', 'eogonek'],
  ['Ę', 'Eogonek'],
  ['ń', 'nacute'],
  ['Ń', 'Nacute'],
  ['ś', 'sacute'],
  ['Ś', 'Sacute'],
  ['ź', 'zacute'],
  ['Ź', 'Zacute'],
  ['ż', 'zdotaccent'],
  ['Ż', 'Zdotaccent'],
  ['ě', 'ecaron'],
  ['Ě', 'Ecaron'],
  ['ř', 'rcaron'],
  ['Ř', 'Rcaron'],
  ['ő', 'ohungarumlaut'],
  ['Ő', 'Ohungarumlaut'],
];

/** The codes 1 to 8 and 14 to 31: no line ends and no tabulator. */
const extraCode = (index: number) => (index < 8 ? index + 1 : index + 6);

const CODES = new Map<string, number>();
Array.from(WIN_ANSI_80).forEach((char, index) => {
  if (char !== ' ') CODES.set(char, 0x80 + index);
});
EXTRA.forEach(([char], index) => CODES.set(char, extraCode(index)));
CODES.set('−', 0x2d);

/** The `/Encoding` value of the font. */
export const PDF_ENCODING = `<< /Type /Encoding /BaseEncoding /WinAnsiEncoding /Differences [${EXTRA.map(
  ([, name], index) => `${extraCode(index)} /${name}`,
).join(' ')}] >>`;

/** The letter without its accents, for example `ă` gives `a`. */
const base = (char: string) => char.normalize('NFD')[0];

function code(char: string): number | null {
  const point = char.codePointAt(0) ?? 0;
  if ((point >= 32 && point < 127) || (point >= 160 && point <= 255)) return point;
  return CODES.get(char) ?? null;
}

/**
 * `text` with one byte for each character. A letter that the font does not
 * have becomes its base letter, a white space a space, and any other
 * character `?`.
 */
export function pdfBytes(text: string): string {
  return Array.from(text.normalize('NFC'), (char) => {
    if (/\s/.test(char)) return ' ';
    return String.fromCharCode(code(char) ?? code(base(char)) ?? 0x3f);
  }).join('');
}

/** Helvetica widths of the characters 32 to 126, in 1/1000 of the size. */
const WIDTHS = [
  278, 278, 355, 556, 556, 889, 667, 191, 333, 333, 389, 584, 278, 333, 278, 278, 556, 556, 556, 556, 556,
  556, 556, 556, 556, 556, 278, 278, 584, 584, 584, 556, 1015, 667, 667, 722, 722, 667, 611, 778, 722, 278,
  500, 667, 556, 833, 722, 778, 667, 778, 722, 667, 611, 722, 667, 944, 667, 667, 611, 278, 278, 278, 469,
  556, 333, 556, 556, 500, 556, 556, 278, 556, 556, 222, 222, 500, 222, 833, 556, 556, 556, 556, 333, 500,
  278, 556, 500, 722, 500, 500, 500, 334, 260, 334, 584,
];

/** The width of `text` in mm at the font size `size` mm. */
export function textWidth(text: string, size: number): number {
  let width = 0;
  // A character without a known width counts as the widest one.
  for (const char of text) width += WIDTHS[(base(char).codePointAt(0) ?? 0) - 32] ?? 1000;
  return (width * size) / 1000;
}

/** `text`, or its start with `…` when it is longer than `width` mm. */
export function shortText(text: string, size: number, width: number): string {
  if (textWidth(text, size) <= width) return text;
  const chars = Array.from(text);
  while (chars.length && textWidth(`${chars.join('')}…`, size) > width) chars.pop();
  return `${chars.join('').trimEnd()}…`;
}

/**
 * The lines of `text` that fit in `width` mm. A line end in the text stays,
 * and a word that is longer than a line breaks at any character.
 */
export function wrapText(text: string, size: number, width: number): string[] {
  const fits = (line: string) => textWidth(line, size) <= width;
  const lines: string[] = [];
  for (const paragraph of text.split(/\r\n|\r|\n/)) {
    let line = '';
    for (const word of paragraph.split(/\s+/).filter(Boolean)) {
      const longer = line ? `${line} ${word}` : word;
      if (fits(longer)) {
        line = longer;
        continue;
      }
      if (line) lines.push(line);
      line = '';
      for (const char of word) {
        if (line && !fits(line + char)) {
          lines.push(line);
          line = '';
        }
        line += char;
      }
    }
    lines.push(line);
  }
  return lines;
}
