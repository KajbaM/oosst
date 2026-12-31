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
