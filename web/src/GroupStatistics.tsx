import { t } from './i18n';
import type { TraceGroupStatistics } from './SessionStats';

/** A length in mm with one decimal, or "--" when the core has no value. */
export const formatMm = (value: number | null | undefined) =>
  value == null ? '--' : `${value.toFixed(1)} ${t('stats.unit.mm')}`;

/**
 * The trace group values of the core (FR-MET-004, docs/11 §4): `ef_trace`,
 * `aim_stability` and `aim_accuracy` of the shots in scope. The UI only
 * formats them (A2).
 */
export function TraceGroupTiles({ group }: { group: TraceGroupStatistics }) {
  return (
    <dl
      className="stats-tiles stats-trace-group"
      aria-label={t('stats.traceGroup.label')}
      data-trace-shots={group.shots}
      title={t('stats.traceGroup.shots', { count: group.shots })}
    >
      <div data-stat="ef-trace">
        <dt>{t('stats.traceGroup.ef')}</dt>
        <dd>{group.ef_trace == null ? '--' : group.ef_trace.toFixed(2)}</dd>
      </div>
      <div data-stat="aim-stability">
        <dt>{t('stats.traceGroup.stability')}</dt>
        <dd>{formatMm(group.aim_stability_mm)}</dd>
      </div>
      <div data-stat="aim-accuracy">
        <dt>{t('stats.traceGroup.accuracy')}</dt>
        <dd>{formatMm(group.aim_accuracy_mm)}</dd>
      </div>
    </dl>
  );
}
