import { hasMessage, t } from './i18n';
import type { SessionSummary } from './types';

/** The label of one core conformity reason (docs/12 §7). */
export function conformityReasonText(reason: string): string {
  const key = `conformity.reason.${reason}`;
  return hasMessage(key) ? t(key) : t('conformity.reason.unknown', { reason });
}

/** The reasons of a summary, one per conformity marker of the core. */
export function conformityReasons(summary: SessionSummary): string[] {
  return (summary.nonconformities ?? []).flatMap((marker) => Object.keys(marker));
}

/**
 * The ISSF-conformity flag of a session summary (FR-MOD-007, docs/12 §7):
 * "Does not conform to ISSF rules" with the reason of each pause or timing change.
 * Without a reason it shows nothing: the core checks only the timing, so it cannot
 * tell that a session conforms.
 */
export function ConformityFlag({ summary }: { summary: SessionSummary }) {
  if (summary.issf_conform) return null;
  const reasons = conformityReasons(summary);
  return (
    <section className="conformity" aria-label={t('conformity.label')}>
      <strong>{t('conformity.notConform')}</strong>
      {reasons.length > 0 && (
        <ul>
          {reasons.map((reason, index) => (
            <li key={`${reason}-${index}`} data-reason={reason}>
              {conformityReasonText(reason)}
            </li>
          ))}
        </ul>
      )}
    </section>
  );
}
