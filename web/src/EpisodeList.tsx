import { useEffect, useState } from 'react';
import { Play } from 'lucide-react';
import { requestJson } from './api';
import { formatMetric, metricDefinitions } from './analysisPreferences';
import { episodeDuration, replayableEpisodes, type EpisodeRow } from './episodeRows';
import { t } from './i18n';
import { shotTime } from './shotNumbers';

/**
 * The History Episodes panel (FR-REP-005, FR-MET-008): the stored
 * non-shot episodes with their last-C hold metrics and a Replay button.
 */
export default function EpisodeList({
  sessionId,
  revision,
  selected,
  onReplay,
}: {
  sessionId: string;
  /** A new value reads the list again. */
  revision: string | number;
  selected: number | null;
  onReplay: (number: number) => void;
}) {
  const [rows, setRows] = useState<EpisodeRow[] | null>(null);
  // Units from the metric registry (FR-MET-009).
  const unit = (key: string) => metricDefinitions().find((definition) => definition.key === key)?.unit ?? '';
  useEffect(() => {
    let active = true;
    setRows(null);
    void requestJson<EpisodeRow[]>(`/api/v1/sessions/${encodeURIComponent(sessionId)}/episodes`)
      .then((answer) => {
        if (active) setRows(replayableEpisodes(answer));
      })
      .catch(() => {
        if (active) setRows([]);
      });
    return () => {
      active = false;
    };
  }, [sessionId, revision]);
  return (
    <section className="episode-list" aria-label={t('episodes.title')}>
      <h3>{t('episodes.title')}</h3>
      {rows === null ? null : rows.length === 0 ? (
        <p className="history-empty">{t('episodes.none')}</p>
      ) : (
        <div className="table-scroll">
          <table aria-label={t('episodes.title')}>
            <thead>
              <tr>
                <th>{t('episodes.number')}</th>
                <th>{t('episodes.start')}</th>
                <th>{t('episodes.duration')}</th>
                <th>{t('episodes.holdRadius')}</th>
                <th>{t('episodes.holdRatio')}</th>
                <th>{t('episodes.sway')}</th>
                <th />
              </tr>
            </thead>
            <tbody>
              {rows.map((row) => (
                <tr
                  key={row.id}
                  data-number={row.number}
                  className={row.number === selected ? 'selected' : undefined}
                >
                  <td>{row.number}</td>
                  <td>{shotTime(row.t_start_us)}</td>
                  <td>{episodeDuration(row.metrics?.duration_s ?? 0)}</td>
                  <td>{formatMetric(row.metrics?.last.hold_mr_mm, unit('hold_mr_mm'))}</td>
                  <td>{formatMetric(row.metrics?.last.hold_ratio_pct, unit('hold_ratio_pct'))}</td>
                  <td>{formatMetric(row.metrics?.last.hold_freq_hz, unit('hold_freq_hz'))}</td>
                  <td>
                    <button
                      className="button button-secondary icon-button"
                      aria-label={t('episodes.replay', { number: row.number })}
                      title={t('episodes.replay', { number: row.number })}
                      onClick={() => onReplay(row.number)}
                    >
                      <Play size={13} />
                    </button>
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      )}
    </section>
  );
}
