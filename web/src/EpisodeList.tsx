import { Play } from 'lucide-react';
import { formatMetric, metricDefinitions } from './analysisPreferences';
import { episodeDuration, replayableEpisodes, type EpisodeRow } from './episodeRows';
import { t } from './i18n';
import { shotTime } from './shotNumbers';
import { useLoad } from './useLoad';

/** The time between two reads of the list while the session runs. */
const RUNNING_POLL_MS = 5000;

/**
 * The History Episodes panel (FR-REP-005, FR-MET-008): the stored
 * non-shot episodes with the hold metrics of their steadiest C ms and a
 * Replay button. The list counts its rows from 1. The stored number starts
 * at 0 and also counts the episodes with a shot, so it is not shown.
 */
export default function EpisodeList({
  sessionId,
  revision,
  running = false,
  selected = null,
  onReplay,
}: {
  sessionId: string;
  /** A new value reads the list again. */
  revision: string | number;
  /** The session runs, so a new episode can come at each time. */
  running?: boolean;
  selected?: number | null;
  /** Absent: the list has no Replay buttons (the end summary). */
  onReplay?: (number: number) => void;
}) {
  const { data, error } = useLoad<EpisodeRow[]>(
    `/api/v1/sessions/${encodeURIComponent(sessionId)}/episodes`,
    { revision, pollMs: running ? RUNNING_POLL_MS : undefined },
  );
  const rows = data && replayableEpisodes(data);
  // Units from the metric registry (FR-MET-009).
  const unit = (key: string) => metricDefinitions().find((definition) => definition.key === key)?.unit ?? '';
  return (
    <section className="episode-list" aria-label={t('episodes.title')}>
      <h3>{t('episodes.title')}</h3>
      {error && (
        <p className="form-error" role="alert">
          {t('episodes.loadError', { message: error })}
        </p>
      )}
      {rows === null ? null : rows.length === 0 ? (
        <p className="history-empty">{t('episodes.none')}</p>
      ) : (
        <>
          {rows[0].metrics && (
            <p className="episode-note">
              {t('episodes.steadiest', { seconds: rows[0].metrics.control_ms / 1000 })}
            </p>
          )}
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
                  {onReplay && <th />}
                </tr>
              </thead>
              <tbody>
                {rows.map((row, index) => (
                  <tr
                    key={row.id}
                    data-number={row.number}
                    className={row.number === selected ? 'selected' : undefined}
                  >
                    <td>{index + 1}</td>
                    <td>{shotTime(row.t_start_us)}</td>
                    <td>{episodeDuration(row.metrics?.duration_s ?? 0)}</td>
                    <td>{formatMetric(row.metrics?.steadiest?.hold_mr_mm, unit('hold_mr_mm'))}</td>
                    <td>{formatMetric(row.metrics?.steadiest?.hold_ratio_pct, unit('hold_ratio_pct'))}</td>
                    <td>{formatMetric(row.metrics?.steadiest?.hold_freq_hz, unit('hold_freq_hz'))}</td>
                    {onReplay && (
                      <td>
                        <button
                          className="button button-secondary icon-button"
                          aria-label={t('episodes.replay', { number: index + 1 })}
                          title={t('episodes.replay', { number: index + 1 })}
                          onClick={() => onReplay(row.number)}
                        >
                          <Play size={13} />
                        </button>
                      </td>
                    )}
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        </>
      )}
    </section>
  );
}
