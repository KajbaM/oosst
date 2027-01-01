import { errorBody, errorMessage } from './api';
import { t, tCount } from './i18n';

/**
 * Helpers of the settings file section (FR-SET-011, docs/16 §7). The station
 * validates and applies the file (`POST /api/v1/settings/import`).
 */

export interface ImportPlan {
  changed_keys: string[];
  presets: { add: number; skip: number };
  equipment: { add: number; skip: number };
  dry_run: boolean;
}

export function isImportPlan(value: unknown): value is ImportPlan {
  if (typeof value !== 'object' || value === null) return false;
  const plan = value as Record<string, unknown>;
  const counts = (item: unknown) =>
    typeof item === 'object' &&
    item !== null &&
    typeof (item as Record<string, unknown>).add === 'number' &&
    typeof (item as Record<string, unknown>).skip === 'number';
  return Array.isArray(plan.changed_keys) && counts(plan.presets) && counts(plan.equipment);
}

/** The lines of the import summary. */
export function planLines(plan: ImportPlan): string[] {
  return [
    plan.changed_keys.length
      ? tCount('settingsFile.changedKeys', plan.changed_keys.length, {
          count: plan.changed_keys.length,
          keys: plan.changed_keys.join(', '),
        })
      : t('settingsFile.noChangedKeys'),
    t('settingsFile.presetsPlan', { add: plan.presets.add, skip: plan.presets.skip }),
    t('settingsFile.equipmentPlan', { add: plan.equipment.add, skip: plan.equipment.skip }),
  ];
}

/** The problem texts of a refused import (`details.problems`), else the message. */
export function importProblems(reason: unknown): string[] {
  const text = errorBody(reason);
  try {
    const body: unknown = JSON.parse(text);
    const error = typeof body === 'object' && body !== null && 'error' in body ? body.error : null;
    const details = typeof error === 'object' && error !== null && 'details' in error ? error.details : null;
    const problems =
      typeof details === 'object' && details !== null && 'problems' in details ? details.problems : null;
    if (Array.isArray(problems)) {
      const texts = problems.filter((item): item is string => typeof item === 'string');
      if (texts.length) return texts;
    }
  } catch {
    // The body is not JSON: errorMessage gives the plain text.
  }
  return [errorMessage(reason)];
}
