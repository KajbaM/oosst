import { useCallback, useState } from 'react';
import { Image, Monitor, Printer } from 'lucide-react';
import { download } from '../download';
import { resultsCsv } from '../exports';
import { t, tCount } from '../i18n';
import { useScoreMode } from '../scoreMode';
import { useLoad } from '../useLoad';
import { boolCodec, enumCodec, useViewSetting } from '../viewSettings';
import { eventText, type BoardRow } from './boardModel';
import { bestRows, createDayJoiner, dayOf, dayPath, type DayResults } from './dayModel';
import RankingBoard from './RankingBoard';
import { createRanker, rankRows, resultLines } from './ranking';
import ResultsImageDialog from './ResultsImageDialog';
import WallDisplay from './WallDisplay';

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
  const [wall, setWall] = useState(false);
  const [image, setImage] = useState(false);
  const [mode] = useScoreMode();
  const [join] = useState(createDayJoiner);
  const [rank] = useState(createRanker);
  const today = dayOf(new Date());
  const isDay = source === 'day';
  const day = (isDay && chosen) || today;
  const { data, error } = useLoad<DayResults>(isDay ? dayPath(day) : null, {
    pollMs: () => (day === today ? DAY_INTERVAL_MS : null),
  });
  const stored = data?.sessions ?? NO_SESSIONS;
  // A lane without a session has no result (FR-HUB-027).
  const active = rows.filter((row) => row.sessionId !== null);
  const all = isDay ? join(stored, day === today ? active : [], disciplines, day) : active;
  const events = [...new Set(all.map((row) => eventText(row) ?? ''))].sort();
  // An event that is not in the list any more does not hide the results.
  const selected = events.includes(event) ? event : '';
  const inEvent = selected ? all.filter((row) => eventText(row) === selected) : all;
  const shown = isDay && best ? bestRows(inEvent, mode, rank) : inEvent;
  const dayText = new Date(`${day}T12:00`).toLocaleDateString();
  const title = t('hub.results.printTitle', { day: dayText });
  function openWall() {
    setWall(true);
    // Without the full screen of the browser, the list fills the window.
    document.documentElement.requestFullscreen?.().catch(() => undefined);
  }
  const closeWall = useCallback(() => {
    setWall(false);
    if (document.fullscreenElement) document.exitFullscreen().catch(() => undefined);
  }, []);
  function save(decimalComma: boolean) {
    const text = resultsCsv(resultLines(shown, mode, rank), decimalComma);
    download(`${t('hub.results.fileName')}-${day}.csv`, new Blob([text], { type: 'text/csv' }));
  }
  const board =
    shown.length > 0 ? (
      <RankingBoard rows={shown} start={isDay} />
    ) : (
      (!isDay || data) && (
        <p className="hub-empty">{t(isDay ? 'hub.results.none' : 'hub.results.noSession')}</p>
      )
    );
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
        {shown.length > 0 && (
          <>
            <label>
              {t('export.label')}
              <select
                value=""
                onChange={(change) => {
                  if (change.target.value) save(change.target.value === 'comma');
                }}
              >
                <option value="">{t('export.choose')}</option>
                <option value="csv">{t('hub.results.csv')}</option>
                <option value="comma">{t('hub.results.csvComma')}</option>
              </select>
            </label>
            <button type="button" className="button button-secondary" onClick={() => window.print()}>
              <Printer size={15} /> {t('hub.results.print')}
            </button>
            <button type="button" className="button button-secondary" onClick={() => setImage(true)}>
              <Image size={15} /> {t('share.open')}
            </button>
          </>
        )}
        <button type="button" className="button button-secondary" onClick={openWall}>
          <Monitor size={15} /> {t('hub.wall.label')}
        </button>
      </div>
      {isDay && error !== null && (
        <p className="hub-error" role="alert">
          {t('hub.results.failed', { reason: error })}
        </p>
      )}
      {isDay && !!data?.unreadable && (
        <p className="settings-warning" role="alert">
          {tCount('hub.results.unreadable', data.unreadable, { count: data.unreadable })}
        </p>
      )}
      {image && (
        <ResultsImageDialog
          groups={rankRows(shown, mode, rank).filter((group) => group.rows.some(({ place }) => place))}
          day={dayText}
          fileName={`${t('hub.results.fileName')}-${day}.png`}
          onClose={() => setImage(false)}
        />
      )}
      <h2 className="hub-results-print">{title}</h2>
      {wall ? (
        <WallDisplay title={title} onClose={closeWall}>
          {board}
        </WallDisplay>
      ) : (
        board
      )}
    </>
  );
}
