import { useCallback, useEffect, useRef, useState, type FormEvent } from 'react';
import { core_version } from '../../pkg/oosst_wasm';
import { errorMessage, requestJson } from '../api';
import { t } from '../i18n';
import ScoreModeSwitch from '../ScoreModeSwitch';
import { clockDiffers, differenceText } from '../stationClock';
import type { Discipline } from '../types';
import {
  duplicateStations,
  equalLanes,
  hubClockDifference,
  hubVersion,
  laneTroubles,
  MANY_LANES,
  parseStations,
  tileId,
  type HubStation,
} from './hubModel';
import HistoryView from '../HistoryView';
import NetworkSettings from '../NetworkSettings';
import ShooterProfiles from '../ShooterProfiles';
import { AdvancedChangedNotice, HiddenSettingsGroup, UiModeSwitch } from '../uiMode';
import { useLoad } from '../useLoad';
import { boardRow, type BoardLane } from './boardModel';
import RangeBar from './RangeBar';
import ResultsBoard from './ResultsBoard';
import ResultsView from './ResultsView';
import { keepSelection, problems, type LaneProblem, type RangeResult } from './rangeModel';
import LaneTile from './LaneTile';
import './HubView.css';

/**
 * The hub view (FR-HUB-004, `multi-station-hub` task 3.1): one tile for
 * each station of `GET /api/v1/hub/stations`, with the live target and
 * the trace, the last score, the session phase, the time left, the
 * connection state and the round-trip time (`LaneTile.tsx`). A paired tile
 * reads its lane through the relay of the hub, so it gets the resume and the
 * `gap` messages of the station.
 * A tile without a token pairs with the PIN of the station (FR-HUB-003).
 */

/** The refresh interval of the station list. */
const LIST_INTERVAL_MS = 2000;
/** The refresh interval of the results board (FR-HUB-006: a new total within 1 s). */
const BOARD_INTERVAL_MS = 500;

function AddStation({ onAdded }: { onAdded: () => void }) {
  const [url, setUrl] = useState('');
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const submit = (event: FormEvent) => {
    event.preventDefault();
    setBusy(true);
    setError(null);
    requestJson('/api/v1/hub/stations', { method: 'POST', body: JSON.stringify({ url: url.trim() }) })
      .then(() => {
        setUrl('');
        onAdded();
      })
      .catch((reason: unknown) => setError(errorMessage(reason)))
      .finally(() => setBusy(false));
  };
  return (
    <form className="hub-add" onSubmit={submit}>
      <label>
        {t('hub.addressLabel')}
        <input
          type="url"
          placeholder={t('hub.addressPlaceholder')}
          value={url}
          onChange={(event) => setUrl(event.target.value)}
        />
      </label>
      <button type="submit" className="button button-secondary" disabled={busy || !url.trim()}>
        {t('hub.addStation')}
      </button>
      {error && (
        <p className="hub-error" role="alert">
          {error}
        </p>
      )}
    </form>
  );
}

const NO_LIST = { stations: [] as HubStation[], duplicates: [] as string[], hubClock: null, version: null };

export default function HubView() {
  const [view, setView] = useState<'lanes' | 'results' | 'history' | 'settings'>('lanes');
  const [selected, setSelected] = useState<Set<string>>(() => new Set());
  const [failed, setFailed] = useState<Map<string, LaneProblem>>(() => new Map());
  const laneStates = useRef(new Map<string, BoardLane>());
  const [boardLanes, setBoardLanes] = useState<Map<string, BoardLane>>(() => new Map());
  // Without the list the board shows the preset name.
  const disciplines = new Map(
    useLoad<{ disciplines?: Discipline[] }>('/api/v1/disciplines').data?.disciplines?.map((item) => [
      item.id,
      item.name,
    ]),
  );
  const {
    data,
    error,
    reload: refresh,
  } = useLoad('/api/v1/hub/stations', {
    pollMs: LIST_INTERVAL_MS,
    read: async (path, signal) => {
      const sent = Date.now();
      const answer = await requestJson<unknown>(path, { signal });
      const stations = parseStations(answer);
      const paired = stations.filter((station) => station.paired).map((station) => station.station_id);
      setSelected((current) => keepSelection(current, paired));
      return {
        stations,
        duplicates: duplicateStations(answer),
        hubClock: hubClockDifference(answer, sent, Date.now()),
        version: hubVersion(answer),
      };
    },
  });
  const { stations, duplicates, hubClock, version } = data ?? NO_LIST;
  const pageVersion = core_version();
  const onLane = useCallback((stationId: string, lane: BoardLane) => {
    laneStates.current.set(stationId, lane);
  }, []);
  useEffect(() => {
    const timer = window.setInterval(() => setBoardLanes(new Map(laneStates.current)), BOARD_INTERVAL_MS);
    return () => window.clearInterval(timer);
  }, []);
  const paired = stations.filter((station) => station.paired);
  const troubled = paired
    .map((station) => {
      const lane = boardLanes.get(station.station_id);
      return { station, troubles: lane ? laneTroubles(lane) : [] };
    })
    .filter(({ troubles }) => troubles.length > 0);
  const rows = paired.map((station) => boardRow(station, boardLanes.get(station.station_id), disciplines));
  return (
    <main className="hub-view">
      <header className="hub-toolbar">
        <h1>{t('hub.title')}</h1>
        <nav className="hub-views" aria-label={t('hub.views')}>
          <button
            type="button"
            className="button button-secondary"
            aria-pressed={view === 'lanes'}
            onClick={() => setView('lanes')}
          >
            {t('hub.viewLanes')}
          </button>
          <button
            type="button"
            className="button button-secondary"
            aria-pressed={view === 'results'}
            onClick={() => setView('results')}
          >
            {t('hub.viewResults')}
          </button>
          <button
            type="button"
            className="button button-secondary"
            aria-pressed={view === 'history'}
            onClick={() => setView('history')}
          >
            {t('hub.viewHistory')}
          </button>
          <button
            type="button"
            className="button button-secondary"
            aria-pressed={view === 'settings'}
            onClick={() => setView('settings')}
          >
            {t('hub.viewSettings')}
          </button>
        </nav>
        <ScoreModeSwitch />
        {view === 'lanes' && <AddStation onAdded={refresh} />}
      </header>
      {/* A screen on the range stays open during an update of the hub. */}
      {version !== null && version !== pageVersion && (
        <p className="settings-warning" role="alert">
          {t('hub.otherVersion', { page: pageVersion, hub: version })}
          <button type="button" className="button button-secondary" onClick={() => window.location.reload()}>
            {t('viewError.reload')}
          </button>
        </p>
      )}
      {/* The ranking for a screen on the range (FR-HUB-009, FR-HUB-011). */}
      {view === 'results' && <ResultsView rows={rows} disciplines={disciplines} />}
      {/* The collected sessions of the stations (FR-HUB-007). */}
      {view === 'history' && <HistoryView initialSessionId={null} initialShotNumber={null} />}
      {/* The network of the hub: LAN access, mDNS and the paired tablets (FR-NET-001, Q-HUB-1). */}
      {view === 'settings' && (
        <HiddenSettingsGroup>
          {/* The advanced network settings need the mode switch (FR-UI-008). */}
          <div className="hub-settings-mode">
            <UiModeSwitch />
          </div>
          <AdvancedChangedNotice />
          <NetworkSettings />
          {/* The shooters of the start list, for example to correct a name (FR-HUB-008). */}
          <ShooterProfiles />
        </HiddenSettingsGroup>
      )}
      {/* The lanes stay connected while another view shows. */}
      <div className="hub-lanes" hidden={view !== 'lanes'}>
        {error && (
          <p className="hub-error" role="alert">
            {t('hub.listFailed', { reason: error })}
          </p>
        )}
        {clockDiffers(hubClock) && (
          <p className="settings-warning" role="alert">
            {t(hubClock < 0 ? 'hub.hubClockBehind' : 'hub.hubClockAhead', {
              difference: differenceText(hubClock),
            })}
          </p>
        )}
        {duplicates.length > 0 && (
          <p className="settings-warning" role="alert">
            {t('hub.duplicates', { stations: duplicates.join(', ') })}
          </p>
        )}
        {equalLanes(stations).map(({ lane, stations: equal }) => (
          <p key={lane} className="settings-warning" role="alert">
            {t('hub.equalLanes', { lane, stations: equal.join(', ') })}
          </p>
        ))}
        {/* A tile below the edge of the screen must not hide its trouble (FR-HUB-025). */}
        {troubled.length > 0 && (
          <nav className="hub-troubles" aria-label={t('hub.troubles')}>
            <span>{t('hub.troubles')}</span>
            {troubled.map(({ station, troubles }) => (
              <button
                key={station.station_id}
                type="button"
                className="button button-secondary"
                onClick={() =>
                  document.getElementById(tileId(station.station_id))?.scrollIntoView({ block: 'center' })
                }
              >
                {t('hub.trouble', {
                  lane: station.lane,
                  troubles: troubles.map((trouble) => t(`hub.trouble.${trouble}`)).join(', '),
                })}
              </button>
            ))}
          </nav>
        )}
        <RangeBar
          selected={stations
            .filter((station) => selected.has(station.station_id))
            .map((station) => {
              const lane = boardLanes.get(station.station_id);
              return {
                stationId: station.station_id,
                lane: station.lane,
                name: station.name,
                sessionId: lane?.sessionId ?? null,
                shooterName: lane?.shooterName ?? null,
                inProgress: lane?.sessionStatus === 'running' || lane?.sessionStatus === 'paused',
              };
            })}
          total={paired.length}
          onSelectAll={() => setSelected(new Set(paired.map((station) => station.station_id)))}
          onClear={() => setSelected(new Set())}
          onResult={(result: RangeResult) => setFailed(problems(result))}
        />
        {data && stations.length === 0 && <p className="hub-empty">{t('hub.empty')}</p>}
        <section
          className={`hub-grid${stations.length > MANY_LANES ? ' hub-grid-many' : ''}`}
          aria-label={t('hub.gridLabel')}
        >
          {stations.map((station) => (
            <LaneTile
              key={station.station_id}
              station={station}
              onChanged={refresh}
              selected={selected.has(station.station_id)}
              onSelect={(on) =>
                setSelected((current) => {
                  const next = new Set(current);
                  if (on) next.add(station.station_id);
                  else next.delete(station.station_id);
                  return next;
                })
              }
              problem={failed.get(station.station_id)}
              onLane={onLane}
            />
          ))}
        </section>
        <ResultsBoard rows={rows} />
      </div>
    </main>
  );
}
