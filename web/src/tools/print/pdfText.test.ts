import { describe, expect, it } from 'vitest';
import { PDF_ENCODING, pdfBytes, textWidth, wrapText } from './pdfText';

/** The code of the glyph `name` in the `/Differences` of the font. */
const code = (name: string) => Number(new RegExp(`(\\d+) /${name}[ \\]]`).exec(PDF_ENCODING)?.[1]);

describe('FR-PAR-015 PDF text', () => {
  it('fr_par_015_pdf_text_keeps_the_letters_of_the_font', () => {
    expect(pdfBytes('šŠžŽ€')).toBe('\x9a\x8a\x9e\x8e\x80');
    expect(pdfBytes('“ok” – it’s…')).toBe('\x93ok\x94 \x96 it\x92s\x85');
    expect(pdfBytes('č')).toBe(String.fromCharCode(code('ccaron')));
    expect(pdfBytes('Ő')).toBe(String.fromCharCode(code('Ohungarumlaut')));
    // A decomposed letter is the same letter.
    expect(pdfBytes('c\u030c')).toBe(pdfBytes('č'));
    expect(pdfBytes('é −1')).toBe('\xe9 -1');
  });

  it('fr_par_015_other_letters_become_a_base_letter_or_a_question_mark', () => {
    expect(pdfBytes('ăș\tЖ')).toBe('as ?');
  });

  it('fr_par_015_each_code_is_used_one_time_and_is_no_line_end', () => {
    const codes = [...PDF_ENCODING.matchAll(/(\d+) \//g)].map((match) => Number(match[1]));
    expect(new Set(codes).size).toBe(codes.length);
    expect(codes.length).toBeGreaterThan(20);
    for (const value of codes) {
      expect(value).toBeLessThan(32);
      expect([9, 10, 13]).not.toContain(value);
    }
  });

  it('fr_par_015_text_width_and_line_breaks', () => {
    expect(textWidth('Hello', 10)).toBeCloseTo(22.78, 2);
    expect(textWidth('č', 10)).toBe(textWidth('c', 10));
    expect(wrapText('one two three', 10, textWidth('one two', 10))).toEqual(['one two', 'three']);
    expect(wrapText('a\n\nb', 10, 100)).toEqual(['a', '', 'b']);
    expect(wrapText('', 10, 100)).toEqual(['']);
    expect(wrapText('iiii', 10, textWidth('ii', 10))).toEqual(['ii', 'ii']);
  });
});
