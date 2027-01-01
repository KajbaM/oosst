import { metric_difference } from '../pkg/oosst_wasm';
import { formatMetricValue, metricDefinitions, shownUnit } from './analysisPreferences';
import { fixed } from './decimalText';
import { t } from './i18n';
import type { ScoreMode } from './scoreMode';
import type { SessionStatistics } from './sessionStatistics';

/** One row of the session comparison (FR-HIST-005). */
export interface CompareRow {
  key: string;
  label: string;
  a: number | null;
  b: number | null;
  /** a − b (the shortest turn for a direction), or `null` when one side has no value. */
  diff: number | null;
  /** The text of a value of this row, without its unit: the label has the unit. */
  text: (value: number) => string;
}

/** The docs/11 §4 values that the comparison shows, from the core statistics. */
const FIELDS: {
  key: string;
  label: () => string;
  value: (s: SessionStatistics) => number | null | undefined;
  /** The decimals of the session info. */
  decimals: number;
}[] = [
  { key: 'n', label: () => t('stats.info.n'), value: (s) => s.shots, decimals: 0 },
  { key: 'total', label: () => t('stats.total'), value: (s) => s.total_tenths / 10, decimals: 1 },
  {
    key: 'average',
    label: () => t('stats.average'),
    value: (s) => (s.score ? s.score.mean_tenths / 10 : null),
    decimals: 2,
  },
  { key: 'inner_tens', label: () => t('stats.innerTens'), value: (s) => s.inner_tens, decimals: 0 },
  { key: 'es', label: () => t('stats.info.es'), value: (s) => s.group.extreme_spread_mm, decimals: 1 },
  { key: 'mr', label: () => t('stats.info.mr'), value: (s) => s.group.mean_radius_mm, decimals: 1 },
  { key: 'r50', label: () => t('stats.info.r50'), value: (s) => s.group.r50_mm, decimals: 1 },
  { key: 'mec', label: () => t('stats.info.mec'), value: (s) => s.group.enclosing_circle?.r_mm, decimals: 1 },
  {
    key: 'ef_trace',
    label: () => t('stats.info.efTrace'),
    value: (s) => s.trace_group.ef_trace,
    decimals: 2,
  },
  {
    key: 'aim_stability',
    label: () => t('stats.info.aimStability'),
    value: (s) => s.trace_group.aim_stability_mm,
    decimals: 1,
  },
  {
    key: 'aim_accuracy',
    label: () => t('stats.info.aimAccuracy'),
    value: (s) => s.trace_group.aim_accuracy_mm,
    decimals: 1,
  },
  { key: 'duration', label: () => t('compare.duration'), value: (s) => s.timing?.duration_s, decimals: 1 },
  {
    key: 'interval_stability',
    label: () => t('compare.intervalStability'),
    value: (s) => s.timing?.interval_stability_pct,
    decimals: 1,
  },
];

const finite = (value: number | null | undefined) =>
  typeof value === 'number' && Number.isFinite(value) ? value : null;

function row(
  key: string,
  label: string,
  a: number | null | undefined,
  b: number | null | undefined,
  text: CompareRow['text'],
): CompareRow {
  const [left, right] = [finite(a), finite(b)];
  return {
    key,
    label,
    a: left,
    b: right,
    diff: left === null || right === null ? null : metric_difference(key, left, right),
    text,
  };
}

/** The comparison rows: the §4 values, then the mean of each visible metric. */
export function compareRows(
  a: SessionStatistics,
  b: SessionStatistics,
  metricKeys: string[],
  mode: ScoreMode = 'decimal',
): CompareRow[] {
  const definitions = metricDefinitions();
  const mean = (s: SessionStatistics, key: string) => s.metrics.find((metric) => metric.key === key)?.mean;
  return [
    ...FIELDS.map((field) => {
      // A total of whole points has no decimals.
      const decimals = field.key === 'total' && mode === 'integer' ? 0 : field.decimals;
      return row(field.key, field.label(), field.value(a), field.value(b), (value) => fixed(value, decimals));
    }),
    ...metricKeys.map((key) => {
      const metric = definitions.find((definition) => definition.key === key);
      const unit = metric?.unit ?? '';
      const label = `${metric?.label ?? key}${shownUnit(unit) && ` (${shownUnit(unit)})`}`;
      return row(key, label, mean(a, key), mean(b, key), (value) => formatMetricValue(value, unit));
    }),
  ];
}
