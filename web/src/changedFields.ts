/**
 * The fields of `after` with another value than in `before`. A form sends
 * only these fields, so a save does not put back a field that another
 * browser changed while the form was open. Without `before`, the record is
 * new, and each field counts.
 */
export function changedFields<T extends object>(before: T | null, after: T): Partial<T> {
  if (before === null) return after;
  const keys = Object.keys(after) as (keyof T)[];
  return Object.fromEntries(
    keys.filter((key) => after[key] !== before[key]).map((key) => [key, after[key]]),
  ) as Partial<T>;
}
