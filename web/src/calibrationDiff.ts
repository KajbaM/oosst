/**
 * The changed fields between two calibration versions (FR-SET-005, docs/13
 * §7.5 "diff against the previous version"). The parameters are nested
 * JSON; each changed leaf gives one row with its dotted path. This is a
 * view of stored values, not a domain rule (A2).
 */
export interface DiffRow {
  path: string;
  before: string;
  after: string;
}

function leaves(value: unknown, prefix: string, out: Map<string, string>) {
  if (value !== null && typeof value === 'object' && !Array.isArray(value)) {
    for (const key of Object.keys(value as Record<string, unknown>).sort())
      leaves((value as Record<string, unknown>)[key], prefix ? `${prefix}.${key}` : key, out);
    return;
  }
  out.set(prefix, value === undefined ? '--' : JSON.stringify(value));
}

/** Rows of the leaves that differ, sorted by path. `before` null is the first version. */
export function calibrationDiff(before: unknown, after: unknown): DiffRow[] {
  const old = new Map<string, string>();
  const next = new Map<string, string>();
  if (before != null) leaves(before, '', old);
  leaves(after, '', next);
  const paths = [...new Set([...old.keys(), ...next.keys()])].sort();
  return paths
    .filter((path) => old.get(path) !== next.get(path))
    .map((path) => ({ path, before: old.get(path) ?? '--', after: next.get(path) ?? '--' }));
}
