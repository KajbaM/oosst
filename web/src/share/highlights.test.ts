/// <reference types="node" />
import { readFileSync } from 'node:fs';
import { dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { beforeAll, describe, expect, it } from 'vitest';
import { initSync } from '../../pkg/oosst_wasm';
import type { Shot, Snapshot } from '../types';
import { fireText, highlightText, sessionHighlights, type HighlightKind } from './highlights';
import { DEFAULT_SHARE_OPTIONS, isShareOptions, shareFacts } from './shareOptions';

const shot = (number: number, tenths: number) =>
  ({
    id: number,
    number,
    t_us: number * 1_000_000,
    x_mm: 0,
    y_mm: 0,
    score_int: Math.floor(tenths / 10),
    score_tenths: tenths,
    inner_ten: tenths >= 104,
    kind: 'match',
    status: 'valid',
  }) as Shot;

beforeAll(() => {
  const here = dirname(fileURLToPath(import.meta.url));
  initSync({ module: readFileSync(resolve(here, '../../pkg/oosst_wasm_bg.wasm')) });
});

describe('FR-REP-010 share image highlights', () => {
  it('fr_rep_010_the_core_gives_the_highlights_and_the_best_shot', () => {
    const shots = [101, 102, 107, 88].map((tenths, index) => shot(index + 1, tenths));
    const found = sessionHighlights('s', shots, [], [], 'decimal')!;
    expect(found).toMatchObject({ best_shot: 3, best_tenths: 107 });
    const texts = found.highlights.map((fact) => highlightText(fact, 'decimal'));
    expect(texts).toContainEqual({ value: '10.7', label: 'best shot' });
    expect(texts).toContainEqual({ value: '3', label: 'tens in a row' });
  });

  it('fr_rep_010_a_session_without_a_shot_has_no_image', () => {
    expect(sessionHighlights('s', [], [], [], 'decimal')).toBeNull();
  });

  it('fr_rep_010_the_values_have_their_units', () => {
    const value = (kind: Parameters<typeof highlightText>[0]['kind'], number: number) =>
      highlightText({ kind, value: number, points: null, automatic: true }, 'decimal').value;
    expect(value('best_average_ever', 98.46)).toBe('9.85');
    expect(value('best_series', 987)).toBe('98.7');
    expect(value('strong_finish', 4.2)).toBe('+0.4');
    expect(value('each_shot_at_least', 9)).toBe('9+');
    expect(value('hold', 71.6)).toBe('72 %');
    expect(value('tens', 12)).toBe('12');
  });

  it('fr_rep_010_one_thing_has_the_singular_word', () => {
    const texts = [shot(1, 104)].flatMap((only) =>
      sessionHighlights('s', [only], [], [], 'decimal')!.highlights.map((fact) => {
        const { value, label } = highlightText(fact, 'decimal');
        return `${value} ${label}`;
      }),
    );
    expect(texts).toEqual(expect.arrayContaining(['1 ten', '1 inner ten', '1 shot']));
  });

  it('fr_rep_010_decimal_integer_or_both_scores', () => {
    const shots = [101, 98, 107, 88].map((tenths, index) => shot(index + 1, tenths));
    const texts = (scores: 'decimal' | 'integer' | 'both') => {
      const mode = scores === 'integer' ? 'integer' : 'decimal';
      const facts = sessionHighlights('s', shots, [], [], mode)!.highlights;
      const text = (kind: HighlightKind) =>
        highlightText(
          facts.find((fact) => fact.kind === kind)!,
          scores,
        );
      return [text('total').value, text('average').value, text('best_shot').value, text('shots').value];
    };
    expect(texts('decimal')).toEqual(['39.4', '9.85', '10.7', '4']);
    expect(texts('integer')).toEqual(['37', '9.25', '10', '4']);
    expect(texts('both')).toEqual(['39.4 / 37', '9.85 / 9.25', '10.7 / 10', '4']);
  });

  it('fr_rep_010_the_user_selects_the_headline_and_the_facts', () => {
    const shots = [101, 98, 107, 88].map((tenths, index) => shot(index + 1, tenths));
    const found = sessionHighlights('s', shots, [], [], 'decimal')!.highlights;
    const kinds = (choice: Parameters<typeof shareFacts>[1]) => {
      const { headline, facts } = shareFacts(found, choice);
      return [headline.kind, ...facts.map((fact) => fact.kind)];
    };
    expect(kinds({ headline: null, facts: null })).toEqual(['best_shot', 'shots']);
    expect(kinds({ headline: 'total', facts: null })).toEqual(['total', 'best_shot', 'shots']);
    expect(kinds({ headline: 'total', facts: ['shots', 'total', 'average'] })).toEqual([
      'total',
      'shots',
      'average',
    ]);
    // This session has no personal best, so the choice of another session changes nothing.
    expect(kinds({ headline: 'best_average_ever', facts: ['best_average_ever'] })).toEqual(['best_shot']);
    expect(isShareOptions({ ...DEFAULT_SHARE_OPTIONS, facts: ['shots'] })).toBe(true);
    expect(isShareOptions({ ...DEFAULT_SHARE_OPTIONS, scores: 'tenths' })).toBe(false);
  });

  it('fr_rep_010_a_simulator_session_is_named', () => {
    const text = (part: Partial<Snapshot>) => fireText(part as Snapshot);
    expect(text({ input_mode: 'simulator', fire_mode: 'air' })).toBe('Simulator');
    expect(text({ input_mode: 'camera', fire_mode: 'dry' })).toBe('Dry fire');
    expect(text({ input_mode: 'camera', fire_mode: 'cartridge' })).toBe('Live fire');
    expect(text({ input_mode: 'camera', fire_mode: null })).toBeNull();
  });
});
