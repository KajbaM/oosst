import { useState } from 'react';
import { t } from '../i18n';
import { useScoreMode } from '../scoreMode';
import { useLoad } from '../useLoad';
import { boolCodec, enumCodec, useViewSetting } from '../viewSettings';
import type { BoardRow } from './boardModel';
import { bestRows, createDayJoiner, dayOf, dayPath, type DayResults } from './dayModel';
import RankingBoard from './RankingBoard';
import { createRanker } from './ranking';

/** The hub copies the ended sessions every 10 s (docs/17 §4.9). */
const DAY_INTERVAL_MS = 5000;
const SOURCES = enumCodec(['lanes', 'day'] as const);
const NO_SESSIONS: DayResults['sessions'] = [];

/**
 * The view Results of the hub: the ranking of the present sessions of the
 * lanes (FR-HUB-009) or of all sessions of one day (FR-HUB-011).
 */
export default function ResultsView({
  rows,
  disciplines,
}: {
  rows: BoardRow[];
  disciplines: ReadonlyMap<string, string>;
}) {
  const [source, setSource] = useViewSetting('hub', 'results.source', SOURCES, 'lanes');
  const [best, setBest] = useViewSetting('hub', 'results.best', boolCodec, false);
  // Null follows the clock, so a screen on the range shows the new day after midnight.
  const [chosen, setChosen] = useState<string | null>(null);
  const [event, setEvent] = useState('');
  const [mode] = useScoreMode();
  const [join] = useState(createDayJoiner);
  const [rank] = useState(createRanker);
  const today = dayOf(new Date());
  const day = chosen ?? today;
  const isDay = source === 'day';
  const { data, error } = useLoad<DayResults>(isDay ? dayPath(day) : null, {
    pollMs: (_, failure) => (day === today || failure !== null ? DAY_INTERVAL_MS : null),
  });
  const stored = data?.sessions ?? NO_SESSIONS;
  const all = isDay ? join(stored, day === today ? rows : [], disciplines) : rows;
  const events = [...new Set(all.map((row) => row.discipline ?? ''))].sort();
  // An event that is not in the list any more does not hide the results.
  const selected = events.includes(event) ? event : '';
  const shown = selected ? all.filter((row) => row.discipline === selected) : all;
  return (
    <>
      <div className="hub-results-bar">
        <label>
          {t('hub.results.source')}
          <select
            value={source}
            onChange={(change) => setSource(change.target.value === 'day' ? 'day' : 'lanes')}
          >
            <option value="lanes">{t('hub.results.lanes')}</option>
            <option value="day">{t('hub.results.day')}</option>
          </select>
        </label>
        {isDay && (
          <>
            <label>
              {t('hub.results.date')}
              <input
                type="date"
                value={day}
                max={today}
                onChange={(change) =>
                  setChosen(change.target.value && change.target.value !== today ? change.target.value : null)
                }
              />
            </label>
            <label className="hub-results-check">
              <input type="checkbox" checked={best} onChange={(change) => setBest(change.target.checked)} />
              {t('hub.results.best')}
            </label>
          </>
        )}
        {events.length > 1 && (
          <label>
            {t('hub.results.event')}
            <select value={selected} onChange={(change) => setEvent(change.target.value)}>
              <option value="">{t('hub.results.allEvents')}</option>
              {events.filter(Boolean).map((name) => (
                <option key={name} value={name}>
                  {name}
                </option>
              ))}
            </select>
          </label>
        )}
      </div>
      {isDay && error !== null && (
        <p className="hub-error" role="alert">
          {t('hub.results.failed', { reason: error })}
        </p>
      )}
      {isDay && !!data?.unreadable && (
        <p className="settings-warning" role="alert">
          {t('hub.results.unreadable', { count: data.unreadable })}
        </p>
      )}
      {shown.length > 0 ? (
        <RankingBoard rows={isDay && best ? bestRows(shown, mode, rank) : shown} start={isDay} />
      ) : (
        (!isDay || data) && <p className="hub-empty">{t(isDay ? 'hub.results.none' : 'hub.empty')}</p>
      )}
    </>
  );
}
