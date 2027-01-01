import { t } from './i18n';

/**
 * The rules of the language of the browser: `Č` is after `C`, not after `Z`
 * as in the answer of the station, and `Lane 10` is after `Lane 9`.
 */
const collator = new Intl.Collator(undefined, { numeric: true });

/** Compares two names for a list (FR-PRO-001). */
export const compareNames = (a: string, b: string): number => collator.compare(a, b);

/** The rows in the order of their names. */
export function byName<T extends { name: string }>(rows: readonly T[]): T[] {
  return [...rows].sort((a, b) => compareNames(a.name, b.name));
}

/** A profile of an equipment or of a shooter. */
interface Created {
  id: string;
  name: string;
  created_utc: string;
}

/**
 * The name of `row` in a list with `all` rows. An imported session brings
 * the shooter and the equipment profile of its station, so two rows can have
 * the same name. Then the time of the creation tells which one it is.
 */
export function distinctName(row: Created, all: readonly Created[]): string {
  if (!all.some((other) => other.id !== row.id && other.name === row.name)) return row.name;
  return t('names.same', { name: row.name, time: new Date(row.created_utc).toLocaleString() });
}
