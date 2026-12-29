import { ExternalLink } from 'lucide-react';
import { useCallback, useEffect, useRef, useState, type FormEvent } from 'react';
import { errorMessage, requestJson } from '../api';
import { useCanvasRevision } from '../canvasRestore';
import { hasMessage, t, type MessageKey } from '../i18n';
import { formatShotScore, useScoreMode } from '../scoreMode';
import ScoreModeSwitch from '../ScoreModeSwitch';
import { defaultAt } from '../settingsSchema';
import { clockDiffers, differenceText } from '../stationClock';
import { StationStream, type StreamStatus } from '../stream';
import {
  drawSighterMark,
  drawTargetFace,
  LOGICAL_SIZE,
  prepareCanvas,
  toCanvas,
  type ViewGeometry,
} from '../targetRenderer';
import type { Discipline, Target } from '../types';
import {
  applyLaneEvent,
  drawnShot,
  duplicateStations,
  emptyLane,
  hubClockDifference,
  parseStations,
  relayUrl,
  stationUrl,
  tileState,
  wallTime,
  type HubStation,
  type LaneState,
  type TileState,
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
import TimeLeft from './TimeLeft';
import { keepSelection, refusals, type RangeResult } from './rangeModel';
import './HubView.css';

/**
 * The hub view (FR-HUB-004, `multi-station-hub` task 3.1): one tile for
 * each station of `GET /api/v1/hub/stations`, with the live target and
 * the trace, the last score, the session phase, the time left, the
 * connection state and the round-trip time. A paired tile reads its lane through the relay of
 * the hub, so it gets the resume and the `gap` messages of the station.
 * A tile without a token pairs with the PIN of the station (FR-HUB-003).
 */

/** The refresh interval of the station list. */
const LIST_INTERVAL_MS = 2000;
/** The repaint interval of a tile. */
const PAINT_INTERVAL_MS = 100;
/** The refresh interval of the results board (FR-HUB-006: a new total within 1 s). */
const BOARD_INTERVAL_MS = 500;
/** The device pixels of a tile canvas. */
const CANVAS_PIXELS = 320;

/** The time before the next try to read a target that the lane did not give. */
const TARGET_RETRY_MS = 5000;

/**
 * The route of the target definition `id` of a lane, read from its station: a custom
 * target is only in the library of the station (FR-SCO-008). A tile reads
 * it for each session, because a user can change a custom target between
 * two sessions.
 */
const targetPath = (stationId: string, id: string) =>
  `/api/v1/hub/stations/${encodeURIComponent(stationId)}/targets/${encodeURIComponent(id)}`;

function cssToken(name: string): string {
  return getComputedStyle(document.documentElement).getPropertyValue(name).trim();
}

function drawLane(canvas: HTMLCanvasElement, target: Target | null, lane: LaneState): void {
  const context = prepareCanvas(canvas, CANVAS_PIXELS);
  if (!context || !target) return;
  const card = Math.min(target.card.width_mm, target.card.height_mm);
  const geometry: ViewGeometry = {
    centerX: LOGICAL_SIZE / 2,
    centerY: LOGICAL_SIZE / 2,
    scale: (LOGICAL_SIZE * 0.85) / card,
  };
  drawTargetFace(context, target, geometry, {
    paper: defaultAt<string>('display.paper_color'),
    showRings: true,
    showInnerTen: true,
    showNumbers: false,
  });
  // Before the trace, so the mark inverts only the face (FR-LIVE-010).
  if (lane.sighter) drawSighterMark(context);
  if (lane.trace.length > 1) {
    context.strokeStyle = cssToken('--lime');
    context.lineWidth = 4;
    context.beginPath();
    lane.trace.forEach((point, index) => {
      const { x, y } = toCanvas(geometry, point);
      if (index === 0 || point.break) context.moveTo(x, y);
      else context.lineTo(x, y);
    });
    context.stroke();
  }
  const shot = drawnShot(lane);
  if (shot) {
    const { x, y } = toCanvas(geometry, shot);
    context.fillStyle = cssToken('--orange');
    context.beginPath();
    const projectileMm = lane.projectileMm ?? target.default_projectile_diameter_mm;
    context.arc(x, y, (projectileMm * geometry.scale) / 2, 0, Math.PI * 2);
    context.fill();
  }
}

function PairForm({ station, onPaired }: { station: HubStation; onPaired: () => void }) {
  const [pin, setPin] = useState('');
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const submit = (event: FormEvent) => {
    event.preventDefault();
    setBusy(true);
    setError(null);
    requestJson(`/api/v1/hub/stations/${encodeURIComponent(station.station_id)}/pair`, {
      method: 'POST',
      body: JSON.stringify({ pin: pin.trim() }),
    })
      .then(() => {
        setPin('');
        onPaired();
      })
      .catch((reason: unknown) => setError(errorMessage(reason)))
      .finally(() => setBusy(false));
  };
  return (
    <form className="hub-pair" onSubmit={submit}>
      <label>
        {t('hub.pinLabel')}
        <input
          inputMode="numeric"
          autoComplete="off"
          value={pin}
          onChange={(event) => setPin(event.target.value)}
          aria-label={t('hub.pinFor', { name: station.name })}
        />
      </label>
      <button type="submit" disabled={busy || !pin.trim()}>
        {t('hub.pair')}
      </button>
      {error && (
        <p className="hub-error" role="alert">
          {error}
        </p>
      )}
    </form>
  );
}

/** Removes a station that is not connected from the list of the hub. */
function RemoveStation({ station, onRemoved }: { station: HubStation; onRemoved: () => void }) {
  const [asking, setAsking] = useState(false);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const remove = () => {
    setBusy(true);
    setError(null);
    requestJson(`/api/v1/hub/stations/${encodeURIComponent(station.station_id)}`, { method: 'DELETE' })
      .then(onRemoved)
      .catch((reason: unknown) => setError(errorMessage(reason)))
      .finally(() => setBusy(false));
  };
  return (
    <div className="hub-remove">
      {asking ? (
        <>
          <p>{t('hub.removeHelp')}</p>
          <button type="button" disabled={busy} onClick={remove}>
            {t('hub.removeConfirm', { name: station.name })}
          </button>
          <button type="button" disabled={busy} onClick={() => setAsking(false)}>
            {t('hub.removeCancel')}
          </button>
        </>
      ) : (
        <button type="button" onClick={() => setAsking(true)}>
          {t('hub.remove')}
        </button>
      )}
      {error && (
        <p className="hub-error" role="alert">
          {error}
        </p>
      )}
    </div>
  );
}

function LaneTile({
  station,
  onChanged,
  selected,
  onSelect,
  refusal,
  onLane,
}: {
  station: HubStation;
  /** The hub paired with the station or removed it. */
  onChanged: () => void;
  selected: boolean;
  onSelect: (selected: boolean) => void;
  refusal: string | undefined;
  /** Gets the lane state at each repaint, for the results board. */
  onLane: (stationId: string, lane: BoardLane) => void;
}) {
  const canvas = useRef<HTMLCanvasElement>(null);
  const revision = useCanvasRevision();
  const live = useRef<LaneState>(emptyLane());
  const dirty = useRef(false);
  const [lane, setLane] = useState<LaneState>(emptyLane);
  const [status, setStatus] = useState<StreamStatus | null>(null);
  const face = useLoad<Target>(lane.targetId ? targetPath(station.station_id, lane.targetId) : null, {
    revision: lane.sessionId ?? undefined,
    pollMs: (_, error) => (error === null ? null : TARGET_RETRY_MS),
  });
  const target = face.error === null ? face.data : null;

  useEffect(() => {
    if (!station.paired) return undefined;
    live.current = emptyLane();
    const stream = new StationStream({
      url: relayUrl(station.station_id, window.location),
      onStatus: setStatus,
      onEvent: (event) => {
        live.current = applyLaneEvent(live.current, event, performance.now());
        dirty.current = true;
      },
    });
    stream.start();
    const paint = window.setInterval(() => {
      if (!dirty.current) return;
      dirty.current = false;
      setLane(live.current);
    }, PAINT_INTERVAL_MS);
    return () => {
      window.clearInterval(paint);
      stream.stop();
      setStatus(null);
    };
  }, [station.station_id, station.paired]);

  useEffect(() => {
    if (canvas.current) drawLane(canvas.current, target, lane);
  }, [target, lane, revision]);

  const [scoreMode] = useScoreMode();
  const state: TileState = tileState(station, status?.state ?? null);
  // The board needs the connection too: an old total must not look current.
  useEffect(() => onLane(station.station_id, { ...lane, state }), [station.station_id, lane, state, onLane]);
  const statusKey = lane.sessionStatus ? `hub.session.${lane.sessionStatus}` : '';
  const phase = lane.phase ?? (hasMessage(statusKey) ? t(statusKey) : lane.sessionStatus);
  return (
    <article
      className={`hub-tile hub-tile-${state}`}
      aria-label={t('hub.laneLabel', { lane: station.lane, name: station.name })}
    >
      <header className="hub-tile-header">
        <span className="hub-lane">{t('hub.lane', { lane: station.lane })}</span>
        <span className="hub-name">
          {station.state === 'online' ? (
            <a
              href={stationUrl(station, window.location.hostname)}
              target="_blank"
              rel="noreferrer"
              title={t('hub.openStation')}
            >
              {station.name} <ExternalLink size={13} aria-hidden="true" />
            </a>
          ) : (
            station.name
          )}
        </span>
        <span className={`hub-state hub-state-${state}`} role="status">
          {t(`hub.state.${state}` as MessageKey)}
        </span>
        {station.paired && (
          <input
            type="checkbox"
            className="hub-select"
            checked={selected}
            onChange={(event) => onSelect(event.target.checked)}
            aria-label={t('hub.range.selectLane', { lane: station.lane, name: station.name })}
          />
        )}
      </header>
      {refusal !== undefined && (
        <p className="hub-refusal" role="alert">
          {t('hub.range.refused', { reason: refusal })}
        </p>
      )}
      {state === 'not_paired' ? (
        <PairForm station={station} onPaired={onChanged} />
      ) : (
        <>
          <p className="hub-shooter" title={lane.shooterName ?? undefined}>
            {lane.shooterName ?? t('hub.range.noShooter')}
          </p>
          <canvas
            ref={canvas}
            className="hub-target"
            aria-label={t(lane.sighter ? 'hub.targetOfSighter' : 'hub.targetOf', { name: station.name })}
          />
          <dl className="hub-facts">
            <div>
              <dt>{t('hub.lastScore')}</dt>
              <dd className="hub-score">{lane.lastShot ? formatShotScore(lane.lastShot, scoreMode) : '–'}</dd>
            </div>
            <div>
              <dt>{t('hub.phase')}</dt>
              <dd>{phase ?? '–'}</dd>
            </div>
            <div>
              <dt>{t('hub.timeLeft')}</dt>
              <dd>
                {/* A lane without a connection must not count down. */}
                {state === 'connected' ? (
                  <TimeLeft timer={lane.timer} paused={lane.sessionStatus === 'paused'} />
                ) : (
                  '–'
                )}
              </dd>
            </div>
            <div>
              <dt>{t('hub.roundTrip')}</dt>
              <dd>{status?.rttMs != null ? t('hub.rttMs', { ms: Math.round(status.rttMs) }) : '–'}</dd>
            </div>
          </dl>
          {state === 'lost' && lane.lastDataMs !== null && (
            <p className="hub-lost">{t('hub.lastData', { time: wallTime(lane.lastDataMs) })}</p>
          )}
          {clockDiffers(station.clock_difference_ms) && (
            <p className="hub-lost">
              {t(station.clock_difference_ms < 0 ? 'hub.laneClockBehind' : 'hub.laneClockAhead', {
                difference: differenceText(station.clock_difference_ms),
              })}
            </p>
          )}
          {face.error !== null && <p className="hub-lost">{t('hub.targetMissing')}</p>}
          {status !== null && status.gaps > 0 && (
            <p className="hub-lost">{t('hub.gaps', { count: status.gaps })}</p>
          )}
          {station.collect.error !== null && (
            <p className="hub-lost">
              {t('hub.collectFailed', { count: station.collect.failed, reason: station.collect.error })}
            </p>
          )}
          {station.collect.conflicts > 0 && (
            <p className="hub-lost">{t('hub.collectConflicts', { count: station.collect.conflicts })}</p>
          )}
        </>
      )}
      {(state === 'not_paired' || (state !== 'connected' && station.state === 'offline')) && (
        <RemoveStation station={station} onRemoved={onChanged} />
      )}
    </article>
  );
}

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
      <button type="submit" disabled={busy || !url.trim()}>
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

const NO_LIST = { stations: [] as HubStation[], duplicates: [] as string[], hubClock: null };

export default function HubView() {
  const [view, setView] = useState<'lanes' | 'results' | 'history' | 'settings'>('lanes');
  const [selected, setSelected] = useState<Set<string>>(() => new Set());
  const [refused, setRefused] = useState<Map<string, string>>(() => new Map());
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
      };
    },
  });
  const { stations, duplicates, hubClock } = data ?? NO_LIST;
  const onLane = useCallback((stationId: string, lane: BoardLane) => {
    laneStates.current.set(stationId, lane);
  }, []);
  useEffect(() => {
    const timer = window.setInterval(() => setBoardLanes(new Map(laneStates.current)), BOARD_INTERVAL_MS);
    return () => window.clearInterval(timer);
  }, []);
  const paired = stations.filter((station) => station.paired);
  const rows = paired.map((station) => boardRow(station, boardLanes.get(station.station_id), disciplines));
  return (
    <main className="hub-view">
      <header className="hub-toolbar">
        <h1>{t('hub.title')}</h1>
        <nav className="hub-views" aria-label={t('hub.views')}>
          <button type="button" aria-pressed={view === 'lanes'} onClick={() => setView('lanes')}>
            {t('hub.viewLanes')}
          </button>
          <button type="button" aria-pressed={view === 'results'} onClick={() => setView('results')}>
            {t('hub.viewResults')}
          </button>
          <button type="button" aria-pressed={view === 'history'} onClick={() => setView('history')}>
            {t('hub.viewHistory')}
          </button>
          <button type="button" aria-pressed={view === 'settings'} onClick={() => setView('settings')}>
            {t('hub.viewSettings')}
          </button>
        </nav>
        <ScoreModeSwitch />
        {view === 'lanes' && <AddStation onAdded={refresh} />}
      </header>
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
              };
            })}
          total={paired.length}
          onSelectAll={() => setSelected(new Set(paired.map((station) => station.station_id)))}
          onClear={() => setSelected(new Set())}
          onResult={(result: RangeResult) => setRefused(refusals(result))}
        />
        {data && stations.length === 0 && <p className="hub-empty">{t('hub.empty')}</p>}
        <section className="hub-grid" aria-label={t('hub.gridLabel')}>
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
              refusal={refused.get(station.station_id)}
              onLane={onLane}
            />
          ))}
        </section>
        <ResultsBoard rows={rows} />
      </div>
    </main>
  );
}
