import { useMemo, useState } from 'react';
import { session_statistics_json } from '../pkg/oosst_wasm';
import { requestJson } from './api';
import { useAnalysisPreferences, type MetricCollection } from './analysisPreferences';
import { compareRows, type CompareRow } from './compareRows';
import { statisticsShotsJson } from './GroupStatistics';
import { t } from './i18n';
import SessionOptions from './SessionOptions';
import type { SessionChoice } from './sessionOption';
import type { SessionStatistics } from './sessionStatistics';
import { useScoreMode, type ScoreMode } from './scoreMode';
import { resultShots } from './shotNumbers';
import type { Shot } from './types';
import { useLoad } from './useLoad';

/** The statistics of the result shots, as the session info shows them (FR-SCO-005). */
function statistics(
  shots: Shot[],
  rows: MetricCollection['rows'],
  mode: ScoreMode,
): SessionStatistics | null {
  try {
    return JSON.parse(
      session_statistics_json(statisticsShotsJson(resultShots(shots)), JSON.stringify(rows), undefined, mode),
    ) as SessionStatistics;
  } catch {
    return null;
  }
}

interface Side {
  shots: Shot[];
  rows: MetricCollection['rows'];
}

async function readSide(path: string, controlMs: number, signal: AbortSignal): Promise<Side> {
  const [detail, metrics] = await Promise.all([
    requestJson<{ snapshot: { shots: Shot[] } }>(path, { signal }),
    requestJson<MetricCollection>(`${path}/metrics?control_ms=${controlMs}`, { signal }),
  ]);
  return { shots: detail.snapshot.shots, rows: Array.isArray(metrics.rows) ? metrics.rows : [] };
}

const show = (row: CompareRow, value: number | null) => (value === null ? '--' : row.text(value));
const signed = (row: CompareRow) => {
  const text = show(row, row.diff);
  return Number(text) > 0 ? `+${text}` : text;
};

/**
 * Side-by-side comparison of the open session with a second saved session
 * (FR-HIST-005, docs/11 §6). The core computes both sides.
 */
export default function SessionCompare({
  sessions,
  shots,
  rows,
  onUseAsModel,
}: {
  /** The other saved sessions. */
  sessions: SessionChoice[];
  shots: Shot[];
  rows: MetricCollection['rows'];
  onUseAsModel: (id: string) => void;
}) {
  const [preferences] = useAnalysisPreferences();
  const [scoreMode] = useScoreMode();
  const [chosenId, setChosenId] = useState('');
  // The open session is not in `sessions`: it has no comparison with itself.
  const otherId = sessions.some((item) => item.id === chosenId) ? chosenId : '';
  const { data: other, error } = useLoad<Side>(
    otherId ? `/api/v1/history/sessions/${encodeURIComponent(otherId)}` : null,
    {
      read: (path, signal) => readSide(path, preferences.control_ms, signal),
      revision: preferences.control_ms,
    },
  );
  const table = useMemo(() => {
    if (!other) return null;
    const a = statistics(shots, rows, scoreMode);
    const b = statistics(other.shots, other.rows, scoreMode);
    return a && b ? compareRows(a, b, preferences.visible_metrics, scoreMode) : null;
  }, [shots, rows, other, preferences.visible_metrics, scoreMode]);
  return (
    <section className="session-compare" aria-label={t('compare.title')} data-rows={table?.length ?? 0}>
      <header className="analysis-charts-controls">
        <h3>{t('compare.title')}</h3>
        <label>
          {t('compare.with')}
          <select value={otherId} onChange={(event) => setChosenId(event.target.value)}>
            <option value="">{t('compare.none')}</option>
            <SessionOptions sessions={sessions} />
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
          {t('compare.failed', { message: error })}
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
                  <td>{show(row, row.a)}</td>
                  <td>{show(row, row.b)}</td>
                  <td>{signed(row)}</td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      )}
    </section>
  );
}
