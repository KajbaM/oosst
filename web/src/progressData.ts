/**
 * Inputs of the History progress view (FR-HIST-002…004): the entries of
 * `GET /api/v1/history/progress` (docs/17) for the sessions that pass the
 * History filters.
 */
export interface ProgressEntry {
  id: string;
  title: string;
  date: string;
  shooter_id: string | null;
  discipline_id: string | null;
  preset_id: string | null;
  preset_name: string | null;
  fire_mode: string | null;
  shots: number;
  total_tenths: number;
  average_tenths: number | null;
  series_tenths: number[];
  mean_radius_mm: number | null;
  complete: boolean;
  metrics: Record<string, number>;
}

/** The value of `key` per session: `average`, `total`, `mean_radius` or a metric key. */
function valueOf(entry: ProgressEntry, key: string): number | null {
  if (key === 'average') return entry.average_tenths == null ? null : entry.average_tenths / 10;
  if (key === 'total') return entry.total_tenths / 10;
  if (key === 'mean_radius') return entry.mean_radius_mm;
  const value = entry.metrics[key];
  return typeof value === 'number' && Number.isFinite(value) ? value : null;
}

/** The progress points of the allowed sessions that have a value. */
export function progressPoints(
  entries: ProgressEntry[],
  allowed: ReadonlySet<string>,
  key: string,
): { date: string; value: number }[] {
  return entries.flatMap((entry) => {
    if (!allowed.has(entry.id)) return [];
    const value = valueOf(entry, key);
    return value === null ? [] : [{ date: entry.date, value }];
  });
}
