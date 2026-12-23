import { useEffect, useMemo, useState } from 'react';
import { session_statistics_json } from '../pkg/oosst_wasm';
import { requestJson } from './api';
import { useAnalysisPreferences, type MetricCollection } from './analysisPreferences';
import { compareRows } from './compareRows';
import { statisticsShotsJson } from './GroupStatistics';
import { t } from './i18n';
import type { SessionStatistics } from './SessionStats';
import { resultShots } from './shotNumbers';
import type { Shot } from './types';

/** The statistics of the result shots, as the session info shows them (FR-SCO-005). */
function statistics(shots: Shot[], rows: MetricCollection['rows']): SessionStatistics | null {
  try {
    return JSON.parse(
      session_statistics_json(statisticsShotsJson(resultShots(shots)), JSON.stringify(rows)),
    ) as SessionStatistics;
  } catch {
    return null;
  }
}

const show = (value: number | null) => (value === null ? '--' : value.toFixed(2));
const signed = (value: number | null) =>
  value === null ? '--' : `${value > 0 ? '+' : ''}${value.toFixed(2)}`;

/**
 * Side-by-side comparison of the open session with a second saved session
 * (FR-HIST-005, docs/11 §6). The core computes both sides.
 */
export default function SessionCompare({
  sessionId,
  shots,
  rows,
  onUseAsModel,
}: {
  sessionId: string;
  shots: Shot[];
  rows: MetricCollection['rows'];
  onUseAsModel: (id: string) => void;
}) {
  const [preferences] = useAnalysisPreferences();
  const [sessions, setSessions] = useState<{ id: string; title: string }[]>([]);
  const [otherId, setOtherId] = useState('');
  const [error, setError] = useState('');
  const [other, setOther] = useState<{ shots: Shot[]; rows: MetricCollection['rows'] } | null>(null);
  useEffect(() => {
    let active = true;
    void requestJson<{ id: string; title: string }[]>('/api/v1/history/sessions')
      .then((list) => {
        if (active) setSessions(Array.isArray(list) ? list.filter((item) => item.id !== sessionId) : []);
      })
      .catch((reason: unknown) => {
        if (active) setError(reason instanceof Error ? reason.message : t('compare.failed'));
      });
    return () => {
      active = false;
    };
  }, [sessionId]);
  useEffect(() => {
    setOther(null);
    setError('');
    if (!otherId) return;
    let active = true;
    const id = encodeURIComponent(otherId);
    void Promise.all([
      requestJson<{ snapshot: { shots: Shot[] } }>(`/api/v1/history/sessions/${id}`),
      requestJson<MetricCollection>(
        `/api/v1/history/sessions/${id}/metrics?control_ms=${preferences.control_ms}`,
      ),
    ])
      .then(([detail, metrics]) => {
        if (active)
          setOther({ shots: detail.snapshot.shots, rows: Array.isArray(metrics.rows) ? metrics.rows : [] });
      })
      .catch((reason: unknown) => {
        if (active) setError(reason instanceof Error ? reason.message : t('compare.failed'));
      });
    return () => {
      active = false;
    };
  }, [otherId, preferences.control_ms]);
  const table = useMemo(() => {
    if (!other) return null;
    const a = statistics(shots, rows);
    const b = statistics(other.shots, other.rows);
    return a && b ? compareRows(a, b, preferences.visible_metrics) : null;
  }, [shots, rows, other, preferences.visible_metrics]);
  return (
    <section className="session-compare" aria-label={t('compare.title')} data-rows={table?.length ?? 0}>
      <header className="analysis-charts-controls">
        <h3>{t('compare.title')}</h3>
        <label>
          {t('compare.with')}
          <select value={otherId} onChange={(event) => setOtherId(event.target.value)}>
            <option value="">{t('compare.none')}</option>
            {sessions.map((item) => (
              <option key={item.id} value={item.id}>
                {item.title}
              </option>
            ))}
          </select>
        </label>
        {otherId && (
          <button className="button button-secondary" onClick={() => onUseAsModel(otherId)}>
            {t('compare.useAsModel')}
          </button>
        )}
      </header>
      {error && (
        <p className="form-error" role="alert">
          {error}
        </p>
      )}
      {table && (
        <div className="table-scroll">
          <table className="stats-table" aria-label={t('compare.table')}>
            <thead>
              <tr>
                <th>{t('compare.value')}</th>
                <th>{t('compare.thisSession')}</th>
                <th>{t('compare.otherSession')}</th>
                <th>{t('compare.difference')}</th>
              </tr>
            </thead>
            <tbody>
              {table.map((row) => (
                <tr key={row.key} data-key={row.key}>
                  <td>{row.label}</td>
                  <td>{show(row.a)}</td>
                  <td>{show(row.b)}</td>
                  <td>{signed(row.diff)}</td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      )}
    </section>
  );
}
