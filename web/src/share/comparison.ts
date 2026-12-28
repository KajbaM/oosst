import { session_comparisons_json } from '../../pkg/oosst_wasm';
import { t } from '../i18n';
import { formatTenths, type ScoreMode } from '../scoreMode';
import type { Shot } from '../types';

/**
 * The words of the comparison with international results (FR-REP-011). The
 * core has the results and calculates the places (`oosst_core::comparison`,
 * A2); this module only formats them.
 */

export interface Comparison {
  id: string;
  /** One score, for example a world record, or all scores of a competition. */
  kind: 'record' | 'field';
  name: string;
  year: number;
  /** The shots of the result. */
  shots: number;
  scoring: ScoreMode;
  /** `false`: the score is the average of the session over `shots`. */
  same_shots: boolean;
  score_tenths: number;
  best_tenths: number;
  average_tenths: number | null;
  lowest_tenths: number | null;
  percent: number;
  place: number | null;
  places: number | null;
  /** The scores of the result and of the session, from 0 to 1. */
  marks: number[];
  average_mark: number | null;
  mark: number;
  /** The comparison that shows the session best. */
  strongest: boolean;
}

export interface ComparisonText {
  value: string;
  label: string;
  /** The scores behind the value. */
  note: string;
  /** The average score of a competition, or `null` for a record. */
  average: string | null;
}

/** The results that the user imported (FR-REP-012, `GET /api/v1/comparisons`). */
export interface ImportedResults {
  name: string;
  results: unknown[];
}

/**
 * The comparisons that fit the discipline and the shots of a session, with
 * the built-in and the imported results.
 */
export function sessionComparisons(
  disciplineId: string | null,
  targetId: string,
  shots: Shot[],
  imported: ImportedResults | null = null,
): Comparison[] {
  const answer = JSON.parse(
    session_comparisons_json(
      JSON.stringify({ discipline_id: disciplineId, target_id: targetId, shots, imported }),
    ),
  ) as { ok: true; result: Comparison[] } | { ok: false; message: string };
  if (!answer.ok) throw new Error(answer.message);
  return answer.result;
}

/**
 * The choice of the strongest comparison of each session. The core accepts
 * no id without a visible character, so a result cannot have this value.
 */
export const STRONGEST_COMPARISON = ' ';

/** The comparison of a choice, or `null` when the session does not have it. */
export function chosenComparison(
  comparisons: Comparison[],
  choice: string | null | undefined,
): Comparison | null {
  const chosen = comparisons.find(({ id, strongest }) =>
    choice === STRONGEST_COMPARISON ? strongest : id === choice,
  );
  return chosen ?? null;
}

/** The name of a comparison in the list of choices. */
export function comparisonName({ kind, name, year }: Comparison): string {
  const text = kind === 'record' ? t('share.comparison.recordName', { name, year }) : name;
  return text.charAt(0).toUpperCase() + text.slice(1);
}

/** The groups of the list of choices: the records, then each year, the newest one first. */
export function comparisonGroups(comparisons: Comparison[]): { label: string; items: Comparison[] }[] {
  const records = comparisons.filter(({ kind }) => kind === 'record');
  const fields = comparisons.filter(({ kind }) => kind === 'field');
  const years = [...new Set(fields.map(({ year }) => year))].sort((a, b) => b - a);
  return [
    { label: t('share.comparison.records'), items: records },
    ...years.map((year) => ({ label: String(year), items: fields.filter((field) => field.year === year) })),
  ].filter(({ items }) => items.length > 0);
}

/** For example "Place 14 of 34" and "Paris 2024 Olympics, men's qualification". */
export function comparisonText(comparison: Comparison): ComparisonText {
  const { kind, name, year, shots, scoring, same_shots: sameShots, percent, place, places } = comparison;
  const score = formatTenths(comparison.score_tenths, scoring);
  const best = formatTenths(comparison.best_tenths, scoring);
  const own = sameShots
    ? t('share.comparison.total', { score })
    : t('share.comparison.pace', { score, shots });
  return kind === 'field'
    ? {
        value: t('share.comparison.place', { place: place ?? 1, places: places ?? 1 }),
        label: name,
        note: own,
        average:
          comparison.average_tenths === null
            ? null
            : t('share.comparison.average', { average: formatTenths(comparison.average_tenths, 'decimal') }),
      }
    : {
        value: t('share.comparison.percent', { percent: percent.toFixed(1) }),
        label: t('share.comparison.ofRecord', { name }),
        note: t('share.comparison.record', { own, best, year }),
        average: null,
      };
}

/** The labels below the scale of a competition: its lowest, average and best score. */
export function scaleLabels(comparison: Comparison): { text: string; position: number }[] {
  const { marks, scoring, average_mark: averageMark, lowest_tenths: lowest } = comparison;
  const { average } = comparisonText(comparison);
  if (average === null || averageMark === null || lowest === null) return [];
  return [
    { text: formatTenths(comparison.best_tenths, scoring), position: marks[0] },
    { text: average, position: averageMark },
    { text: formatTenths(lowest, scoring), position: marks[marks.length - 1] },
  ];
}

/** The words of a comparison for a screen reader. */
export function comparisonSentence(comparison: Comparison): string {
  const { value, label, note, average } = comparisonText(comparison);
  const best = formatTenths(comparison.best_tenths, comparison.scoring);
  return average === null
    ? t('share.comparison.text', { value, label, note })
    : t('share.comparison.fieldText', { value, label, note, best, average });
}
