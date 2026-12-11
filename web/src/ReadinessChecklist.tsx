import { useEffect, useState } from 'react';
import { AlertTriangle, CheckCircle2, Settings, XCircle } from 'lucide-react';
import { requestJson } from './api';
import { formatBytes } from './diagnostics';
import { t } from './i18n';
import { readinessLines, type Readiness, type ReadinessItem } from './readiness';
import { readinessGroup, type SettingsGroup } from './settingsGroups';

/** Time between two readiness checks while the checklist shows. */
const REFRESH_MS = 5000;

const ICONS = { ok: CheckCircle2, warn: AlertTriangle, fail: XCircle } as const;

/**
 * The readiness checklist (FR-PRO-003, FR-CAL-016, docs/13 §3): camera,
 * microphone, calibration of the target and disk space. The station
 * decides each item (`GET /api/v1/readiness`); this component only shows
 * it, with a link to the settings for an item that is not ready.
 */
export default function ReadinessChecklist({
  targetId,
  onOpenSettings,
}: {
  targetId: string;
  /** Opens the Settings group that fixes an item (FR-SET-013). */
  onOpenSettings?: (group: SettingsGroup) => void;
}) {
  const [readiness, setReadiness] = useState<Readiness | null>(null);
  const [error, setError] = useState('');

  useEffect(() => {
    let active = true;
    const load = () =>
      requestJson<Readiness>(`/api/v1/readiness?target_id=${encodeURIComponent(targetId)}`)
        .then((answer) => {
          if (!active) return;
          setReadiness(answer);
          setError('');
        })
        .catch((reason: unknown) => {
          if (active) setError(reason instanceof Error ? reason.message : String(reason));
        });
    void load();
    const timer = window.setInterval(() => void load(), REFRESH_MS);
    return () => {
      active = false;
      window.clearInterval(timer);
    };
  }, [targetId]);

  if (error) {
    return (
      <p className="settings-warning" role="alert">
        {t('readiness.unavailable', { message: error })}
      </p>
    );
  }
  if (!readiness) return null;
  const lines = readinessLines(readiness, formatBytes);
  return (
    <section className="readiness-checklist" aria-label={t('readiness.list')}>
      <h3>{t('readiness.title')}</h3>
      <ul>
        {(['camera', 'microphone', 'calibration', 'disk'] as const).map((key) => {
          const item: ReadinessItem = readiness[key];
          const Icon = ICONS[item.status];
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
    </section>
  );
}
