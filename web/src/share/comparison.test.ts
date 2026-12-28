/// <reference types="node" />
import { readFileSync } from 'node:fs';
import { dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { beforeAll, describe, expect, it } from 'vitest';
import { initSync } from '../../pkg/oosst_wasm';
import type { Shot } from '../types';
import {
  STRONGEST_COMPARISON,
  chosenComparison,
  comparisonGroups,
  comparisonName,
  comparisonSentence,
  comparisonText,
  scaleLabels,
  sessionComparisons,
} from './comparison';
import { DEFAULT_SHARE_OPTIONS, isShareOptions } from './shareOptions';

const shots = (count: number, tenths: number) =>
  Array.from(
    { length: count },
    (_, index) =>
      ({
        id: index + 1,
        number: index + 1,
        t_us: (index + 1) * 1_000_000,
        x_mm: 0,
        y_mm: 0,
        score_int: Math.floor(tenths / 10),
        score_tenths: tenths,
        inner_ten: tenths >= 104,
        kind: 'match',
        status: 'valid',
      }) as Shot,
  );

beforeAll(() => {
  const here = dirname(fileURLToPath(import.meta.url));
  initSync({ module: readFileSync(resolve(here, '../../pkg/oosst_wasm_bg.wasm')) });
});

const find = (discipline: string | null, target: string, session: Shot[], id: string) =>
  sessionComparisons(discipline, target, session).find((comparison) => comparison.id === id)!;

describe('FR-REP-011 comparison with international results', () => {
  it('fr_rep_011_a_field_gives_the_place_and_the_average_over_its_shots', () => {
    const men = find('10m_air_pistol', 'issf_10m_air_pistol', shots(20, 95), 'paris_2024_10m_air_pistol_men');
    expect(comparisonName(men)).toBe("Paris 2024 Olympics, men's qualification");
    expect(comparisonText(men)).toEqual({
      value: 'Place 34 of 34',
      label: "Paris 2024 Olympics, men's qualification",
      note: '540 at this average over 60 shots',
      average: 'average 572.6',
    });
    expect(comparisonSentence(men)).toBe(
      "Place 34 of 34 Paris 2024 Olympics, men's qualification. 540 at this average over 60 shots · best 584 · average 572.6",
    );
    expect(scaleLabels(men).map(({ text }) => text)).toEqual(['584', 'average 572.6', '554']);
  });

  it('fr_rep_011_a_record_gives_the_percent', () => {
    const record = find(null, 'issf_10m_air_rifle', shots(60, 100), 'world_record_10m_air_rifle_men');
    expect(comparisonName(record)).toBe('World record, men (2023)');
    expect(comparisonText(record)).toEqual({
      value: '94.0 %',
      label: 'of the world record, men',
      note: 'Total 600.0 · record 637.9 (2023)',
      average: null,
    });
  });

  it('fr_rep_012_the_list_has_the_records_first_and_then_the_newest_year', () => {
    const [record, field] = sessionComparisons('10m_air_rifle', 'issf_10m_air_rifle', shots(60, 100));
    const groups = comparisonGroups([{ ...field, year: 2022 }, record, field, { ...field, id: 'other' }]);
    expect(groups.map(({ label, items }) => [label, items.length])).toEqual([
      ['Records', 1],
      ['2024', 2],
      ['2022', 1],
    ]);
  });

  it('fr_rep_011_the_automatic_choice_is_the_strongest_comparison_of_the_session', () => {
    const id = (session: Shot[], choice: string | null | undefined) =>
      chosenComparison(sessionComparisons('10m_air_pistol', 'issf_10m_air_pistol', session), choice)?.id;
    // 570 points: 8 of the 33 men and more than half of the women have an equal or lower score.
    const middle = [...shots(30, 100), ...shots(30, 90)].map((shot, index) => ({ ...shot, id: index + 1 }));
    expect(id(middle, STRONGEST_COMPARISON)).toBe('paris_2024_10m_air_pistol_women');
    // Behind all athletes: the record with the lowest score.
    expect(id(shots(60, 60), STRONGEST_COMPARISON)).toBe('world_record_10m_air_pistol_women');
    expect(id(shots(60, 95), 'paris_2024_10m_air_pistol_men')).toBe('paris_2024_10m_air_pistol_men');
    for (const choice of ['unknown_result', null, undefined])
      expect(id(shots(60, 95), choice)).toBeUndefined();
    expect(id(shots(9, 95), STRONGEST_COMPARISON)).toBeUndefined();
  });

  it('fr_rep_011_few_shots_or_another_discipline_have_no_comparison', () => {
    expect(sessionComparisons('10m_air_pistol', 'issf_10m_air_pistol', shots(9, 95))).toEqual([]);
    expect(sessionComparisons('50m_pistol', 'issf_25m_precision_pistol', shots(60, 95))).toEqual([]);
  });

  it('fr_rep_011_stored_choices_of_an_older_version_stay_valid', () => {
    const older: Record<string, unknown> = { ...DEFAULT_SHARE_OPTIONS };
    delete older.comparison;
    expect(isShareOptions(older)).toBe(true);
    expect(isShareOptions({ ...older, comparison: 'unknown_result' })).toBe(true);
    expect(isShareOptions({ ...older, comparison: 7 })).toBe(false);
  });
});
