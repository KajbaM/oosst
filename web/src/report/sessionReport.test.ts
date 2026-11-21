/// <reference types="node" />
import { readFileSync } from 'node:fs';
import { dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { describe, expect, it } from 'vitest';
import type { PrintPage, PrintTarget } from '../tools/print/drawing';
import { pdfDocument } from '../tools/print/pdfWriter';
import { reportPages, type ReportInput, type ReportSection } from './sessionReport';

const here = dirname(fileURLToPath(import.meta.url));
const target = JSON.parse(
  readFileSync(resolve(here, '../../../oosst-spec/data/targets/issf_10m_air_pistol.json'), 'utf8'),
) as PrintTarget;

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
    target,
    projectile_mm: 4.5,
    shots,
    group: { mpi: [1, -1], spread: [0, 1], caption: 'MPI and extreme spread' },
    columns: ['No.', 'Time', 'Score', 'Dir.', 'T'],
    series: [{ title: 'Series 1', total: '101.0', shots }],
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

  it('fr_par_015_pdf_has_the_text', () => {
    const bytes = pdfDocument(reportPages(input(5), new Set<ReportSection>(['info', 'notes'])));
    const text = String.fromCharCode(...bytes);
    expect(text.startsWith('%PDF-1.4')).toBe(true);
    expect(text).toContain('(General information) Tj');
    expect(text).toContain('(Coach: steady hold) Tj');
  });
});
