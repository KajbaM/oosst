import { metric_difference } from '../pkg/oosst_wasm';
import { metricDefinitions } from './analysisPreferences';
import { t } from './i18n';
import type { SessionStatistics } from './sessionStatistics';

/** One row of the session comparison (FR-HIST-005). */
export interface CompareRow {
  key: string;
  label: string;
  a: number | null;
  b: number | null;
  /** a − b (the shortest turn for a direction), or `null` when one side has no value. */
  diff: number | null;
}

/** The docs/11 §4 values that the comparison shows, from the core statistics. */
const FIELDS: {
  key: string;
  label: () => string;
  value: (s: SessionStatistics) => number | null | undefined;
}[] = [
  { key: 'n', label: () => t('stats.info.n'), value: (s) => s.shots },
  { key: 'total', label: () => t('stats.total'), value: (s) => s.total_tenths / 10 },
  {
    key: 'average',
    label: () => t('stats.average'),
    value: (s) => (s.score ? s.score.mean_tenths / 10 : null),
  },
  { key: 'inner_tens', label: () => t('stats.innerTens'), value: (s) => s.inner_tens },
  { key: 'es', label: () => t('stats.info.es'), value: (s) => s.group.extreme_spread_mm },
  { key: 'mr', label: () => t('stats.info.mr'), value: (s) => s.group.mean_radius_mm },
  { key: 'r50', label: () => t('stats.info.r50'), value: (s) => s.group.r50_mm },
  { key: 'mec', label: () => t('stats.info.mec'), value: (s) => s.group.enclosing_circle?.r_mm },
  { key: 'ef_trace', label: () => t('stats.info.efTrace'), value: (s) => s.trace_group.ef_trace },
  {
    key: 'aim_stability',
    label: () => t('stats.info.aimStability'),
    value: (s) => s.trace_group.aim_stability_mm,
  },
  {
    key: 'aim_accuracy',
    label: () => t('stats.info.aimAccuracy'),
    value: (s) => s.trace_group.aim_accuracy_mm,
  },
  { key: 'duration', label: () => t('stats.info.duration'), value: (s) => s.timing?.duration_s },
  {
    key: 'interval_stability',
    label: () => t('stats.info.intervalStability'),
    value: (s) => s.timing?.interval_stability_pct,
  },
];

const finite = (value: number | null | undefined) =>
  typeof value === 'number' && Number.isFinite(value) ? value : null;

function row(
  key: string,
  label: string,
  a: number | null | undefined,
  b: number | null | undefined,
): CompareRow {
  const [left, right] = [finite(a), finite(b)];
  return {
    key,
    label,
    a: left,
    b: right,
    diff: left === null || right === null ? null : metric_difference(key, left, right),
  };
}

/** The comparison rows: the §4 values, then the mean of each visible metric. */
export function compareRows(a: SessionStatistics, b: SessionStatistics, metricKeys: string[]): CompareRow[] {
  const definitions = metricDefinitions();
  const mean = (s: SessionStatistics, key: string) => s.metrics.find((metric) => metric.key === key)?.mean;
  return [
    ...FIELDS.map((field) => row(field.key, field.label(), field.value(a), field.value(b))),
    ...metricKeys.map((key) =>
      row(
        key,
        definitions.find((definition) => definition.key === key)?.label ?? key,
        mean(a, key),
        mean(b, key),
      ),
    ),
  ];
}
