import { AlertTriangle, CheckCircle2, Settings, XCircle } from 'lucide-react';
import { formatBytes } from './diagnostics';
import { t } from './i18n';
import { READINESS_ITEMS, readinessLines, type Readiness, type ReadinessItem } from './readiness';
import { readinessGroup, type SettingsGroup } from './settingsGroups';

export const READINESS_ICONS = { ok: CheckCircle2, warn: AlertTriangle, fail: XCircle } as const;

/**
 * The readiness checklist (FR-PRO-003, FR-CAL-016, docs/13 §3): camera,
 * microphone, calibration of the target and disk space. The station
 * decides each item (`GET /api/v1/readiness`); this component only shows
 * it, with a link to the settings for an item that is not ready. The
 * readiness popover of the top bar shows it.
 */
export default function ReadinessChecklist({
  readiness,
  error,
  onOpenSettings,
}: {
  readiness: Readiness | null;
  /** The message of the last failed check, or an empty string. */
  error: string;
  /** Opens the Settings group that fixes an item (FR-SET-013). */
  onOpenSettings?: (group: SettingsGroup) => void;
}) {
  if (error) {
    return (
      <p className="settings-warning" role="alert">
        {t('readiness.unavailable', { message: error })}
      </p>
    );
  }
  if (!readiness) return <p className="readiness-loading">{t('readiness.loading')}</p>;
  const lines = readinessLines(readiness, formatBytes);
  return (
    <ul className="readiness-checklist">
      {READINESS_ITEMS.map((key) => {
        const item: ReadinessItem = readiness[key];
        const Icon = READINESS_ICONS[item.status];
        return (
          <li key={key} data-readiness-item={key} data-status={item.status}>
            <span className="readiness-icon" data-status={item.status}>
              <Icon size={16} aria-hidden="true" />
            </span>
            <span className="readiness-name">{t(`readiness.${key}`)}</span>
            <span className="readiness-state">{t(`readiness.status.${item.status}`)}</span>
            <span className="readiness-detail">{lines[key]}</span>
            {item.status !== 'ok' && onOpenSettings && (
              <button
                type="button"
                className="button button-secondary"
                onClick={() => onOpenSettings(readinessGroup(key))}
              >
                <Settings size={14} /> {t('readiness.fix')}
              </button>
            )}
          </li>
        );
      })}
    </ul>
  );
}
