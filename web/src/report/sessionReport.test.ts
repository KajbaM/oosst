/// <reference types="node" />
import { readFileSync } from 'node:fs';
import { dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { describe, expect, it } from 'vitest';
import type { PrintPage, PrintTarget } from '../tools/print/drawing';
import { textWidth } from '../tools/print/pdfText';
import { pdfDocument } from '../tools/print/pdfWriter';
import { reportPages, type ReportInput, type ReportSection } from './sessionReport';

const here = dirname(fileURLToPath(import.meta.url));
const target = JSON.parse(
  readFileSync(resolve(here, '../../../data/targets/issf_10m_air_pistol.json'), 'utf8'),
) as PrintTarget;

const face = { target, projectile_mm: 4.5 };

const shot = (index: number) => ({
  number: String(index + 1),
  time: `${index * 5}.0`,
  score: '10.1',
  direction: '3:00',
  values: ['1.5'],
  x_mm: index % 5,
  y_mm: -(index % 3),
});

function input(count: number): ReportInput {
  const shots = Array.from({ length: count }, (_, index) => shot(index));
  return {
    title: 'Evening',
    version: '0.9.0',
    labels: {
      page: 'Page',
      info: 'General information',
      target: 'All shots',
      outside: 'Shots outside this picture',
      window: '* outside its time window',
      series: 'Series',
      graphs: 'Graphs',
      trend: 'Score trend',
      correlation: 'Correlation',
      shotNumber: 'Shot',
      score: 'Score',
      notes: 'Coach notes',
      noNotes: 'No notes.',
    },
    info: [
      ['Shooter', 'Ana'],
      ['Total', '101.0'],
    ],
    faces: [{ ...face, shots, group: { mpi: [1, -1], spread: [0, 1], caption: 'MPI and extreme spread' } }],
    columns: ['No.', 'Time', 'Score', 'Dir.', 'T'],
    series: [{ title: 'Series 1', total: '101.0', shots, face }],
    trend: {
      points: shots.map((_, i) => [i + 1, 10.1]),
      average: shots.map((_, i) => [i + 1, 10.1]),
      caption: '',
    },
    correlation: { points: [[1, 10]], line: null, caption: 'at least 5 shots (1 now)', x: 'T', y: 'Score' },
    notes: ['Coach: steady hold'],
  };
}

const texts = (pages: PrintPage[]) =>
  pages.flatMap((page) => page.primitives.flatMap((item) => (item.kind === 'text' ? [item.text] : [])));

describe('FR-PAR-015 PDF session report', () => {
  it('fr_par_015_only_the_selected_sections', () => {
    const all = texts(
      reportPages(input(10), new Set<ReportSection>(['info', 'target', 'series', 'graphs', 'notes'])),
    );
    for (const heading of [
      'General information',
      'All shots',
      'Series',
      'Graphs',
      'Coach notes',
      'Coach: steady hold',
    ])
      expect(all).toContain(heading);
    const some = texts(reportPages(input(10), new Set<ReportSection>(['info'])));
    expect(some).toContain('General information');
    expect(some).not.toContain('Graphs');
    expect(some).not.toContain('Coach notes');
  });

  it('fr_par_015_the_trend_of_two_shots_has_its_average_line', () => {
    const dashes = (count: number) =>
      reportPages(input(count), new Set<ReportSection>(['graphs']))
        .flatMap((page) => page.primitives)
        .filter((item) => item.kind === 'line' && item.stroke === 'grey' && item.width === 0.3).length;
    // Each second part of the line is a gap, and the line starts with a part.
    expect([1, 2, 3, 4, 5].map(dashes)).toEqual([0, 1, 1, 2, 2]);
  });

  it('fr_mod_008_each_target_face_has_its_own_shots', () => {
    const report = input(3);
    const rifle = { ...target, id: 'other', name: 'Other face' };
    const second = { ...report.faces[0], target: rifle, projectile_mm: 9, shots: [shot(4)] };
    const pages = reportPages({ ...report, faces: [report.faces[0], second] }, new Set(['target']));
    // A shot is a grey circle with a thin black line.
    const marks = (page: PrintPage) =>
      page.primitives
        .flatMap((item) => (item.kind === 'clip' ? item.children : [item]))
        .filter((item) => item.kind === 'circle' && item.width === 0.15).length;
    expect(pages.reduce((sum, page) => sum + marks(page), 0)).toBe(4);
    expect(texts(pages)).toContain('Other face · MPI and extreme spread');
  });

  it('fr_par_015_shots_outside_the_card_do_not_cover_the_text', () => {
    const report = input(3);
    const shots = [...report.faces[0].shots, { ...shot(3), y_mm: 400 }];
    const pages = reportPages(
      {
        ...report,
        faces: [{ ...report.faces[0], shots, group: { ...report.faces[0].group, spread: [0, 3] } }],
        series: [{ ...report.series[0], shots }],
      },
      new Set<ReportSection>(['target', 'series']),
    );
    // Each mark is in the area of its picture. The heading has the only other lines.
    const items = pages.flatMap((page) => page.primitives);
    expect(items.filter((item) => item.kind === 'circle')).toEqual([]);
    expect(items.filter((item) => item.kind === 'clip')).toHaveLength(2);
    expect(texts(pages).filter((text) => text === 'Shots outside this picture: 1')).toHaveLength(2);
    // Without such a shot, the report has no such line.
    expect(texts(reportPages(report, new Set<ReportSection>(['target']))).join()).not.toContain('outside');
  });

  it('fr_par_015_a_line_explains_the_mark_of_the_time_window', () => {
    const report = input(3);
    const lines = (late: boolean) => {
      const shots = report.series[0].shots.map((item, index) => ({ ...item, late: late && index === 1 }));
      const series = [{ ...report.series[0], shots }, report.series[0]];
      return texts(reportPages({ ...report, series }, new Set<ReportSection>(['series']))).filter((text) =>
        text.startsWith('*'),
      );
    };
    // Only the series with such a shot has the line.
    expect(lines(true)).toEqual(['* outside its time window']);
    expect(lines(false)).toEqual([]);
  });

  it('fr_par_015_long_tables_break_pages_with_a_footer', () => {
    const pages = reportPages(input(120), new Set<ReportSection>(['series']));
    expect(pages.length).toBeGreaterThan(1);
    for (const [index, page] of pages.entries()) {
      expect(page.width_mm).toBe(210);
      expect(texts([page])).toContain(`Evening · Page ${index + 1} · OOSST 0.9.0`);
    }
    // The table header repeats on the next page.
    expect(texts([pages[1]])).toContain('No.');
  });

  it('fr_par_015_a_long_title_keeps_the_page_number_on_the_paper', () => {
    const report = { ...input(3), title: 'EVENING TRAINING '.repeat(7).trim() };
    const pages = reportPages(report, new Set<ReportSection>(['info']));
    const footer = texts(pages).at(-1)!;
    expect(footer).toMatch(/^EVENING TRAINING .*… · Page 1 · OOSST 0\.9\.0$/);
    expect(textWidth(footer, 2.4)).toBeLessThanOrEqual(180);
  });

  it('fr_par_015_many_metric_columns_do_not_overlap', () => {
    const names = Array.from({ length: 40 }, (_, index) => `Metric ${index + 1}`);
    const report = input(12);
    const shots = report.series[0].shots.map((item) => ({ ...item, values: names.map(() => '1234.56') }));
    const pages = reportPages(
      {
        ...report,
        columns: ['No.', 'Time', 'Score', 'Dir.', ...names],
        series: [{ ...report.series[0], shots }],
      },
      new Set<ReportSection>(['series']),
    );
    for (const page of pages) {
      // The texts of one row, from left to right.
      const rows = new Map<number, { x: number; end: number }[]>();
      for (const item of page.primitives) {
        if (item.kind !== 'text' || item.size !== 2.6) continue;
        const cell = { x: item.x, end: item.x + textWidth(item.text, item.size) };
        rows.set(item.y, [...(rows.get(item.y) ?? []), cell]);
      }
      expect(rows.size).toBeGreaterThan(0);
      for (const cells of rows.values()) {
        cells.sort((a, b) => a.x - b.x);
        cells.forEach((cell, index) => expect(cell.end).toBeLessThan(cells[index + 1]?.x ?? 195));
      }
    }
    // Each part of the table has the shot number, and no column is lost.
    const all = texts(pages);
    for (const name of names) expect(all).toContain(name);
    expect(all.filter((text) => text === '1234.56')).toHaveLength(12 * 40);
    expect(all.filter((text) => text === 'No.').length).toBeGreaterThan(3);
  });

  it('fr_par_015_pdf_has_the_text', () => {
    const bytes = pdfDocument(reportPages(input(5), new Set<ReportSection>(['info', 'notes'])));
    const text = String.fromCharCode(...bytes);
    expect(text.startsWith('%PDF-1.4')).toBe(true);
    expect(text).toContain('(General information) Tj');
    expect(text).toContain('(Coach: steady hold) Tj');
  });

  it('fr_par_015_long_notes_break_in_the_margins', () => {
    const words = Array.from({ length: 1200 }, (_, index) => `word${index}`);
    const report = { ...input(1), notes: [`${words.join(' ')}\nSecond paragraph`, 'x'.repeat(300)] };
    const pages = reportPages(report, new Set<ReportSection>(['notes']));
    expect(pages.length).toBeGreaterThan(1);
    const lines = pages.flatMap((page) =>
      page.primitives.flatMap((item) => (item.kind === 'text' && item.size === 3 ? [item] : [])),
    );
    for (const line of lines) expect(line.x + textWidth(line.text, line.size)).toBeLessThanOrEqual(195);
    const all = lines.map((line) => line.text);
    expect(all.filter((line) => line.startsWith('word')).join(' ')).toBe(words.join(' '));
    expect(all).toContain('Second paragraph');
    expect(all.filter((line) => line.startsWith('x')).join('')).toHaveLength(300);
  });

  it('fr_ses_004_the_name_of_a_stage_does_not_cover_the_total', () => {
    const names = ['Phase 3 (Precision stage), Match series 1', 'A name of a stage '.repeat(12)];
    const info = names.map((name) => [name, '241.1'] as [string, string]);
    const [page] = reportPages({ ...input(1), info }, new Set<ReportSection>(['info']));
    const items = page.primitives.flatMap((item) => (item.kind === 'text' ? [item] : []));
    const totals = items.filter((item) => item.text === '241.1');
    expect(totals).toHaveLength(2);
    for (const item of items.filter((text) => text.size === 3 && text.text !== '241.1'))
      expect(item.x + textWidth(item.text, item.size)).toBeLessThan(totals[0].x);
  });

  it('fr_par_015_long_info_values_break_in_their_column', () => {
    const report = { ...input(1), info: [['Notes', 'warm hall '.repeat(40)]] as [string, string][] };
    const pages = reportPages(report, new Set<ReportSection>(['info']));
    const lines = texts(pages).filter((text) => text.startsWith('warm') || text.startsWith('hall'));
    expect(lines.length).toBeGreaterThan(1);
  });
});
