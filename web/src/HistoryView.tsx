import { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import { RefreshCw } from 'lucide-react';
import { errorMessage, requestJson } from './api';
import type { FireKind } from './audioDetection';
import ShareDialog from './share/ShareDialog';
import { DeleteSessionDialog, DeletedSessionToast } from './HistoryDelete';
import SessionDetailsDialog from './SessionDetailsDialog';
import type { DeletedSession } from './HistoryDelete';
import { adjacentShot, statisticsShots } from './shotNumbers';
import ShotTable from './ShotTable';
import { useScoreMode } from './scoreMode';
import ScoreModeSwitch from './ScoreModeSwitch';
import { useShortcutAction } from './shortcuts';
import type { SeekRef } from './useTraceReplay';
import type { CorrectionScope } from './ShotCorrection';
import type { Control } from './access';
import { t } from './i18n';
import AnalysisOptions from './AnalysisOptions';
import AnalysisGraphs from './AnalysisGraphs';
import { useSensorLanes } from './sensors/sensorLanes';
import type { BrushWindow } from './laneData';
import EpisodeList from './EpisodeList';
import { useRecordedEpisode } from './recordedEpisode';
import HistoryHeading, { type SessionDetail } from './HistoryHeading';
import { BrushMetrics, ShotMetrics, TraceQuality } from './HistoryMetrics';
import HistoryReplay from './HistoryReplay';
import HistorySidebar from './HistorySidebar';
import { MAX_COMPARE } from './traceOverlay';
import { useTraceOverlays } from './useTraceOverlays';
import SessionStats from './SessionStats';
import AnalysisCharts from './AnalysisCharts';
import ScopeGraphs from './ScopeGraphs';
import ProgressPanel from './ProgressPanel';
import SessionCompare from './SessionCompare';
import SessionExport from './SessionExport';
import SessionImport from './SessionImport';
import { useAnalysisPreferences } from './analysisPreferences';
import type { MetricCollection } from './analysisPreferences';
import { distinctName } from './nameOrder';
import type { AimPoint, Shooter, Shot, ShotKind } from './types';
import { shotFace, shotsOnFace } from './sessionFace';
import { useRecordedRenderers, useRecordedShot } from './recordedShot';
import { scrollRowIntoArea } from './scrollRow';
import { enumCodec, useViewSetting } from './viewSettings';
import { tabListKeyDown } from './keyboard';
import { EMPTY_SCOPE, scopeCodec } from './historyScope';
import { shownSessions, type SessionListItem } from './HistoryLibrary';
import { usePlayhead } from './playhead';
import { useLatest } from './useLatest';
import { useLoad } from './useLoad';
import { useStateOf } from './useStateOf';

/** The metric rows before the answer of the station. */
const NO_ROWS: MetricCollection['rows'] = [];

const NO_SESSIONS: SessionListItem[] = [];

/** One item of a list with ids and names, for example a shooter. */
interface Named {
  id: string;
  name: string;
}
const nameMap = (items: Named[] = []): ReadonlyMap<string, string> =>
  new Map(items.map((item) => [item.id, item.name]));

const ALL_CONTROLS: Pick<
  Record<Control, boolean>,
  | 'historyDelete'
  | 'historyRestore'
  | 'historyRecalibrate'
  | 'historyCorrect'
  | 'historyExclude'
  | 'historyDetails'
  | 'comparisonImport'
  | 'historyShotDelay'
> = {
  historyDelete: true,
  historyRestore: true,
  historyRecalibrate: true,
  historyCorrect: true,
  historyExclude: true,
  historyDetails: true,
  comparisonImport: true,
  historyShotDelay: true,
};

/** The sub-tabs of History (FR-HIST-002, docs/13 §6): one session, or the progress. */
type HistoryTab = 'sessions' | 'progress';
const HISTORY_TABS = enumCodec<HistoryTab>(['sessions', 'progress']);

export default function HistoryView({
  initialSessionId,
  initialShotNumber,
  controls = ALL_CONTROLS,
  canSetKind = true,
  runningSessionId = null,
  discardedSessionId = null,
  libraryChanges = 0,
}: {
  initialSessionId: string | null;
  initialShotNumber: number | null;
  /** The controls that the role can use (FR-NET-003); the station checks each request. */
  controls?: typeof ALL_CONTROLS;
  /** The role can change the kind of a shot (`shot.set_kind`, FR-SES-011). */
  canSetKind?: boolean;
  /** The running or paused session: the view locks to it (FR-REP-001). */
  runningSessionId?: string | null;
  /** The live session in its undo time after a discard: it is not in the library. */
  discardedSessionId?: string | null;
  /** The number of changes of the library that the station reported (`history.changed`). */
  libraryChanges?: number;
}) {
  const [preferences] = useAnalysisPreferences();
  // Each selection of a shot shows its complete trace again, also when the
  // shot is already selected and its replay stands before the shot (FR-REP-002).
  const [selection, setSelection] = useState(0);
  const playhead = usePlayhead();
  const [sessionId, setSessionId] = useState<string | null>(initialSessionId);
  const [shotNumber, setShotNumber] = useState<number | null>(initialShotNumber);
  // These states belong to the open session or to its selected shot.
  const shotKey = `${sessionId}:${shotNumber}`;
  const seekRef: SeekRef = useRef(null);
  const [brush, setBrush] = useStateOf<BrushWindow | null>(shotKey, null);
  // The shots of the statistics scope: the charts and the scope graphs use them.
  const [chartShots, setChartShots] = useStateOf<Shot[]>(sessionId, []);
  const [modelId, setModelId] = useStateOf(sessionId, '');
  // A replayed non-shot episode (FR-REP-005); it clears the shot.
  const [episodeNumber, setEpisodeNumber] = useStateOf<number | null>(sessionId, null);
  const [filter, setFilter] = useState('');
  const [refreshes, setRefreshes] = useState(0);
  // Each of them reads the list and the open session again.
  const reload = refreshes + libraryChanges;
  // The error of an action. Each read has its own error.
  const [error, setError] = useState('');
  // The next detail of the session selects a shot: the one of the link, else the last one.
  const [autoSelect, setAutoSelect] = useState(true);
  // Session selection (FR-REP-001): the view locks to the running session
  // until the user turns Browse on. The scope filters are a view setting.
  // The user opened another session than the running one: a new running
  // session then keeps Browse on, so the view does not move.
  const [picked, setPicked] = useState(false);
  const [browse, setBrowse] = useStateOf(runningSessionId, picked);
  const analysisRef = useRef<HTMLElement>(null);
  const [scope, setScope] = useViewSetting('history', 'scope', scopeCodec, EMPTY_SCOPE);
  const [tab, setTab] = useViewSetting<HistoryTab>('history', 'tab', HISTORY_TABS, 'sessions');
  // Without the names, the filters show the ids.
  // An import can add a shooter, so the names have the revision of the list.
  const shooters = useLoad<{ shooters: Shooter[] }>('/api/v1/shooters?include_archived=true', {
    revision: reload,
  }).data?.shooters;
  const disciplines = useLoad<{ disciplines: Named[] }>('/api/v1/disciplines').data?.disciplines;
  const shooterNames = useMemo(() => nameMap(shooters), [shooters]);
  // The filter tells two shooters with the same name apart.
  const shooterLabels = useMemo(
    () => new Map(shooters?.map((shooter, _, all) => [shooter.id, distinctName(shooter, all)])),
    [shooters],
  );
  const disciplineNames = useMemo(() => nameMap(disciplines), [disciplines]);
  const exportSession = (session: SessionDetail) => ({
    snapshot: session.snapshot,
    started_utc: session.started_utc,
    shooterName:
      shooterNames.get(session.snapshot.shooter_id ?? '') ?? session.snapshot.shooter_name ?? undefined,
    disciplineName: session.snapshot.discipline_id
      ? disciplineNames.get(session.snapshot.discipline_id)
      : undefined,
  });
  const [scoreMode] = useScoreMode();
  // Shot navigation (FR-REP-002): the replay state of the current shot, the
  // replay mode for the next shot, and the row to scroll into view.
  const replaying = useRef(false);
  const [resumeReplay, setResumeReplay] = useStateOf(sessionId, false);
  const [scrollTarget, setScrollTarget] = useState<{ number: number } | null>(null);
  const shotList = useRef<HTMLDivElement>(null);
  /** The shots of the last delay change (FR-PAR-014, A10). */
  const [delayed, setDelayed] = useStateOf<{ moved: number; skipped: number } | null>(sessionId, null);
  // Delete of a saved session (FR-REP-008): the open confirmation, which
  // closes when the view moves to another session, and the deleted session
  // while its undo window is open.
  const [confirmDelete, setConfirmDelete] = useStateOf(sessionId, false);
  // The share image of the open session (FR-REP-010).
  const [sharing, setSharing] = useStateOf(sessionId, false);
  const [editing, setEditing] = useStateOf(sessionId, false);
  const [deleted, setDeleted] = useState<DeletedSession | null>(null);
  const clearDeleted = useCallback(() => setDeleted(null), []);

  // A new running session must be in the list, so the view can lock to it.
  // The discard of the live session removes it from the library, and the undo adds it again.
  const libraryRevision = `${reload}:${runningSessionId}:${discardedSessionId}`;
  const list = useLoad<SessionListItem[]>('/api/v1/history/sessions', {
    revision: libraryRevision,
    read: async (path, signal, former) => {
      const answer = await requestJson<SessionListItem[]>(path, { signal });
      const has = (items: SessionListItem[] | null) => items?.some((item) => item.id === sessionId);
      if (has(former) && !has(answer)) {
        // Another client deleted the open session. As after a deletion
        // here, the view opens the newest session.
        setError('');
        setAutoSelect(true);
        setSessionId(answer[0]?.id ?? null);
        setShotNumber(null);
      } else setSessionId((id) => id ?? answer[0]?.id ?? null);
      return answer;
    },
  });
  const sessions = list.data ?? NO_SESSIONS;
  const otherSessions = useMemo(
    () => sessions.filter((item) => item.id !== sessionId),
    [sessions, sessionId],
  );

  function changeBrowse(on: boolean) {
    setPicked(on);
    setBrowse(on);
  }
  const lockable = runningSessionId !== null && sessions.some((session) => session.id === runningSessionId);
  const locked = lockable && !browse;
  if (locked && sessionId !== runningSessionId) {
    setError('');
    setAutoSelect(true);
    setSessionId(runningSessionId);
    setShotNumber(null);
  }

  // The library has no discarded session. As after a deletion here, the view
  // closes it, and the list opens the newest session.
  if (sessionId !== null && sessionId === discardedSessionId) {
    setError('');
    setAutoSelect(true);
    setSessionId(null);
    setShotNumber(null);
  }

  const sessionPath = sessionId && `/api/v1/history/sessions/${encodeURIComponent(sessionId)}`;
  const opened = useLoad<SessionDetail>(sessionPath, {
    // A session that waited for Start and runs now is read again.
    revision: `${reload}:${sessionId === runningSessionId}`,
    read: async (path, signal) => {
      const answer = await requestJson<SessionDetail>(path, { signal });
      if (autoSelect) {
        // The shot of the link belongs to the session of the link only.
        const linked = sessionId === initialSessionId ? initialShotNumber : null;
        const { shots } = answer.snapshot;
        const last = shots.filter((shot) => shot.status !== 'deleted').at(-1);
        setShotNumber(
          linked && shots.some((shot) => shot.number === linked) ? linked : (last?.number ?? null),
        );
        setAutoSelect(false);
      }
      return answer;
    },
    // An open session changes, also when one read failed.
    pollMs: (data) => {
      const status = data?.snapshot.status;
      // The library can still have the state before the start.
      const starts = status === 'created' && sessionId === runningSessionId;
      return starts || status === 'running' || status === 'paused' ? 1000 : null;
    },
  });
  const detail = opened.data;

  const selectedShotTime = detail?.snapshot.shots.find((shot) => shot.number === shotNumber)?.t_us;
  const recordingRevision =
    detail?.snapshot.status === 'running' && selectedShotTime !== undefined
      ? Math.min(detail.snapshot.elapsed_us, selectedShotTime + 1_500_001)
      : 0;
  const shotCount = detail?.snapshot.shots.length ?? 0;
  const sessionStatus = detail?.snapshot.status;
  const recording = sessionStatus === 'running' || sessionStatus === 'paused';
  // Another client can edit the running session: these changes give new metrics.
  const editKey = `${detail?.snapshot.corrections?.length ?? 0}:${detail?.snapshot.shots.map((shot) => `${shot.status}/${shot.kind}`).join() ?? ''}`;
  // The shots and the changes of the session select the revision of the
  // metrics, so the read starts after the detail. The old rows stay until
  // the answer.
  const metrics = useLoad<MetricCollection>(
    detail && `${sessionPath}/metrics?control_ms=${preferences.control_ms}`,
    {
      subject: sessionId ?? '',
      revision: [shotCount, editKey, sessionStatus, recordingRevision, reload].join(':'),
    },
  );
  const metricRows = metrics.data;
  // After a target swap, a shot keeps the face that it was shot on.
  const shownTarget = useMemo(
    () =>
      detail &&
      shotFace(
        detail.target,
        detail.snapshot.faces,
        detail.snapshot.shots.find((item) => item.number === shotNumber),
      ),
    [detail, shotNumber],
  );
  // The target draws one face, so it shows only the shots and traces on it.
  const faceId = shownTarget?.id ?? '';
  // Each scope graph uses one target too.
  const graphShots = useMemo(
    () => shotsOnFace(chartShots, detail?.snapshot.faces, faceId),
    [chartShots, detail?.snapshot.faces, faceId],
  );
  const recorded = useRecordedShot({
    sessionId,
    shotNumber,
    target: shownTarget,
    controlMs: preferences.control_ms,
    revision: `${recordingRevision}:${reload}`,
  });
  const { shot, trace, live: recordedLive, model } = recorded;
  // The lanes of the sensors have the time range of the aim lanes (FR-SEN-010).
  const samples = shot?.timeline ?? [];
  const sensors = useSensorLanes(
    sessionId,
    shot && samples.length > 0
      ? { shotUs: shot.shot.t_us, fromUs: samples[0].t_us, toUs: samples[samples.length - 1].t_us }
      : null,
  );
  const recordedEpisode = useRecordedEpisode({
    sessionId,
    number: episodeNumber,
    target: detail?.target ?? null,
    faces: detail?.snapshot.faces,
    revision: reload,
  });
  // The trace that the target view shows: the episode, else the shot.
  const replayFace =
    (episodeNumber === null ? shownTarget : recordedEpisode.face) || (detail?.target ?? null);
  const renderers = useRecordedRenderers(episodeNumber === null ? model : recordedEpisode.model, replayFace);
  const overlay = useTraceOverlays({ sessionId, sessionPath, detail, faceId, shotNumber, reload });
  const shownError =
    error ||
    (list.error ?? opened.error ?? metrics.error ?? recorded.error ?? recordedEpisode.error ?? overlay.error);
  /** Reads the list and the open session again. */
  function readAgain() {
    setError('');
    setRefreshes((value) => value + 1);
  }

  const shown = useMemo(
    () => shownSessions(sessions, scope, filter, shooterNames, disciplineNames),
    [sessions, scope, filter, shooterNames, disciplineNames],
  );
  const shownIds = useMemo(() => new Set(shown.map((session) => session.id)), [shown]);
  const analysis = detail?.analysis;
  // Deleted shots keep their table row but leave the target, graphs and statistics.
  const allShots = detail?.snapshot.shots;
  const counted = useMemo(() => allShots?.filter((shot) => shot.status !== 'deleted') ?? [], [allShots]);
  const shownShots = useMemo(
    () => shotsOnFace(counted, detail?.snapshot.faces, faceId),
    [counted, detail?.snapshot.faces, faceId],
  );
  // Excluded shots stay in the list but leave the statistics (FR-SES-005).
  const statsShots = useMemo(() => statisticsShots(counted), [counted]);
  const selectedShot = counted.find((shot) => shot.number === shotNumber);
  const stored = detail?.snapshot.status === 'ended' || detail?.snapshot.status === 'recovered';
  // The station does not correct a shot that does not count (FR-CAL-011).
  const correctable =
    selectedShot !== undefined && statsShots.includes(selectedShot) && stored && controls.historyCorrect;
  const previousShot = allShots ? adjacentShot(allShots, shotNumber, -1) : null;
  const nextShot = allShots ? adjacentShot(allShots, shotNumber, 1) : null;
  /** Selects a shot from the list, a graph or the statistics. */
  function selectShot(number: number) {
    setResumeReplay(false);
    setEpisodeNumber(null);
    setShotNumber(number);
    setSelection((count) => count + 1);
  }
  function replayEpisode(number: number) {
    setResumeReplay(false);
    setShotNumber(null);
    setEpisodeNumber(number);
  }
  /** Previous or next shot: keeps the replay mode and shows the row. */
  function goToShot(number: number | null) {
    if (number === null) return;
    setResumeReplay(replaying.current);
    setEpisodeNumber(null);
    setShotNumber(number);
    setScrollTarget({ number });
  }
  useShortcutAction((action) => {
    if (action === 'previous_shot') goToShot(previousShot);
    else if (action === 'next_shot') goToShot(nextShot);
  });
  useEffect(() => {
    if (!scrollTarget) return;
    const area = shotList.current?.querySelector<HTMLElement>('.table-scroll');
    const row = area?.querySelector<HTMLElement>(`tr[data-number="${scrollTarget.number}"]`);
    // Only the list area scrolls; the page stays in place (FR-REP-002).
    const header = area?.querySelector<HTMLElement>('thead');
    if (area && row) scrollRowIntoArea(area, row, header?.getBoundingClientRect().height ?? 0);
  }, [scrollTarget]);
  /** Opens a session with its last shot. Another session unlocks the view (FR-REP-001). */
  function openSession(id: string) {
    if (id !== runningSessionId) setPicked(true);
    if (locked && id !== runningSessionId) setBrowse(true);
    setError('');
    setAutoSelect(true);
    setSessionId(id);
    setShotNumber(null);
    // The same session has no new read, so this one selects its last shot.
    if (id === sessionId) readAgain();
  }
  const openLatest = useLatest(openSession);
  /** The same function for each render, so the list does not draw again without a change. */
  const openFromList = useCallback(
    (id: string) => {
      openLatest.current(id);
      // The selected session shows on the Sessions sub-tab.
      setTab('sessions');
    },
    [openLatest, setTab],
  );
  const shownId = useLatest(sessionId);
  /** The session leaves the list at once and its detail closes. */
  function sessionDeleted(session: DeletedSession) {
    setConfirmDelete(false);
    list.replace((shown) => shown.filter((item) => item.id !== session.id));
    // After Cancel, a late answer finds another open session.
    if (shownId.current === session.id) {
      setSessionId(null);
      setShotNumber(null);
    }
    setDeleted(session);
  }
  async function undoDelete(session: DeletedSession) {
    setError('');
    setDeleted(null);
    try {
      await requestJson(`/api/v1/history/sessions/${encodeURIComponent(session.id)}/restore`, {
        method: 'POST',
      });
      setAutoSelect(true);
      setSessionId(session.id);
      readAgain();
    } catch (reason) {
      setError(errorMessage(reason));
      // The user can try again until the undo window ends.
      setDeleted((shown) => shown ?? session);
    }
  }
  /** Sends a change of the open session, and then reads the session again. */
  async function change<T>(action: string, body: object): Promise<T> {
    const path = `/api/v1/sessions/${encodeURIComponent(sessionId!)}/${action}`;
    const answer = await requestJson<T>(path, { method: 'POST', body: JSON.stringify(body) });
    readAgain();
    return answer;
  }
  /** Shows the reason when the station refuses a change. */
  async function report(work: Promise<unknown>) {
    setError('');
    try {
      await work;
    } catch (reason) {
      setError(errorMessage(reason));
    }
  }
  async function correctShot(point: AimPoint, scope: CorrectionScope) {
    await change('correct-shot', { shot_number: shotNumber, x_mm: point.x_mm, y_mm: point.y_mm, scope });
  }
  /** Excludes a stored shot from statistics or includes it again (FR-SES-005). */
  const excludeShot = (target: Shot, excluded: boolean) =>
    report(change('exclude-shot', { shot_number: target.number, excluded }));
  /** Changes the kind of a stored shot (FR-SES-011). */
  const setKind = (target: Shot, kind: ShotKind) =>
    report(change('set-kind', { shot_number: target.number, kind }));
  /** Sets the shot delay of one fire kind of the stored session after the fact (FR-PAR-014). */
  const applyShotDelay = (delayUs: number, kind: FireKind) =>
    report(
      change<{ moved: number[]; skipped: number[] }>('shot-delay', {
        delay_us: delayUs,
        fire_kind: kind,
      }).then(({ moved, skipped }) => setDelayed({ moved: moved.length, skipped: skipped.length })),
    );
  return (
    <main className="history-page">
      <header className="history-heading">
        <div>
          <h1>{t('history.sessionHistory')}</h1>
        </div>
        <div className="history-heading-actions">
          {controls.historyDelete && (
            <SessionImport
              onImported={(id) => {
                openSession(id);
                setTab('sessions');
                readAgain();
              }}
            />
          )}
          <button className="button button-secondary" onClick={readAgain}>
            <RefreshCw size={15} /> {t('history.refreshHistory')}
          </button>
        </div>
      </header>
      {shownError && (
        <div className="settings-warning" role="alert">
          {shownError}
        </div>
      )}
      {deleted && (
        <DeletedSessionToast
          deleted={deleted}
          onUndo={controls.historyRestore ? () => void undoDelete(deleted) : undefined}
          onExpired={clearDeleted}
        />
      )}
      {sharing && detail && (
        <ShareDialog
          session={exportSession(detail)}
          target={detail.target}
          rows={metricRows?.control_ms === preferences.control_ms ? metricRows.rows : NO_ROWS}
          controlMs={preferences.control_ms}
          canImport={controls.comparisonImport}
          onClose={() => setSharing(false)}
        />
      )}
      {editing && detail && (
        <SessionDetailsDialog
          snapshot={detail.snapshot}
          onCancel={() => setEditing(false)}
          onSaved={() => {
            setEditing(false);
            readAgain();
          }}
        />
      )}
      {confirmDelete && sessionId && detail && (
        <DeleteSessionDialog
          id={sessionId}
          title={detail.snapshot.title}
          onCancel={() => setConfirmDelete(false)}
          onDeleted={sessionDeleted}
        />
      )}
      <div className="history-layout">
        <HistorySidebar
          lockable={lockable}
          locked={locked}
          browse={browse}
          onBrowse={changeBrowse}
          sessions={sessions}
          shown={shown}
          selectedId={sessionId}
          scope={scope}
          onScope={setScope}
          filter={filter}
          onFilter={setFilter}
          shooterNames={shooterLabels}
          disciplineNames={disciplineNames}
          scoreMode={scoreMode}
          onOpen={openFromList}
        />
        <div className="history-main">
          <div className="history-bar">
            <div
              className="view-switch history-tabs"
              role="tablist"
              aria-label={t('history.tabs')}
              onKeyDown={tabListKeyDown}
            >
              {(['sessions', 'progress'] as const).map((item) => (
                <button
                  key={item}
                  id={`history-tab-${item}`}
                  role="tab"
                  aria-selected={tab === item}
                  aria-controls={`history-panel-${item}`}
                  className={tab === item ? 'view-tab active' : 'view-tab'}
                  onClick={() => setTab(item)}
                >
                  {t(item === 'sessions' ? 'history.tab.sessions' : 'history.tab.progress')}
                </button>
              ))}
            </div>
            <ScoreModeSwitch />
          </div>
          {tab === 'progress' && (
            <div
              id="history-panel-progress"
              role="tabpanel"
              aria-labelledby="history-tab-progress"
              className="history-progress"
            >
              <ProgressPanel
                allowed={shownIds}
                disciplineNames={disciplineNames}
                revision={libraryRevision}
              />
            </div>
          )}
          {/* The Sessions panel stays mounted, so the replay keeps its state. */}
          <div
            id="history-panel-sessions"
            role="tabpanel"
            aria-labelledby="history-tab-sessions"
            hidden={tab !== 'sessions'}
          >
            <section className="history-analysis" aria-label={t('history.sessionAnalysis')} ref={analysisRef}>
              {detail && analysis ? (
                <>
                  <HistoryHeading
                    detail={detail}
                    shooterNames={shooterNames}
                    controls={controls}
                    stored={stored}
                    groupShown={shotNumber === null && episodeNumber === null}
                    onShare={() => setSharing(true)}
                    onEdit={() => setEditing(true)}
                    onDelete={() => setConfirmDelete(true)}
                    onGroup={() => {
                      setEpisodeNumber(null);
                      setShotNumber(null);
                    }}
                    onShotDelay={(value, kind) => void applyShotDelay(value, kind)}
                  >
                    <SessionExport
                      session={exportSession(detail)}
                      target={detail.target}
                      rows={metricRows?.control_ms === preferences.control_ms ? metricRows.rows : null}
                      shotNumber={shotNumber}
                      controlMs={preferences.control_ms}
                      canvas={() =>
                        analysisRef.current?.querySelector<HTMLCanvasElement>('canvas.target-canvas') ?? null
                      }
                      onError={setError}
                      metricKeys={preferences.visible_metrics.slice(0, 3)}
                    />
                  </HistoryHeading>
                  <AnalysisOptions />
                  <details className="history-statistics" open>
                    <summary>{t('history.statistics')}</summary>
                    <SessionStats
                      tiles={false}
                      shots={statsShots}
                      metrics={metricRows}
                      onShot={selectShot}
                      ticked={overlay.ticked}
                      onScopeShots={setChartShots}
                      phases={detail.snapshot.summary?.phases}
                      faces={detail.snapshot.faces}
                    />
                    <AnalysisCharts shots={chartShots} rows={metricRows?.rows ?? []} />
                    {sessionId && (
                      <ScopeGraphs
                        sessionId={sessionId}
                        sessions={otherSessions}
                        shots={graphShots}
                        rows={metricRows?.rows ?? []}
                        target={shownTarget ?? detail.target}
                        oneFace={Boolean(detail.snapshot.faces?.length)}
                        revision={reload}
                        modelId={modelId}
                        onModelId={setModelId}
                      />
                    )}
                    <SessionCompare
                      sessions={otherSessions}
                      shots={detail.snapshot.shots}
                      rows={metricRows?.rows ?? []}
                      faces={detail.snapshot.faces}
                      onUseAsModel={setModelId}
                    />
                  </details>
                  {sessionId && (
                    <HistoryReplay
                      sessionId={sessionId}
                      detail={detail}
                      target={shownTarget ?? detail.target}
                      shotNumber={shotNumber}
                      episodeShown={episodeNumber !== null}
                      selectedShot={selectedShot}
                      shot={shot}
                      counted={counted}
                      stored={stored}
                      correctable={correctable}
                      canSetKind={canSetKind}
                      canRecalibrate={controls.historyRecalibrate}
                      scoreMode={scoreMode}
                      delayed={delayed}
                      overlay={overlay}
                      viewKey={`${sessionId}:${episodeNumber === null ? (shotNumber ?? 'group') : `episode-${episodeNumber}`}:${selection}`}
                      view={{
                        target: replayFace,
                        trace: episodeNumber === null ? trace : recordedEpisode.trace,
                        recorded: true,
                        live: episodeNumber === null && shot ? recordedLive : null,
                        sighter: episodeNumber === null && selectedShot?.kind === 'sighter',
                        selectedShotNumber: shotNumber,
                        shots: episodeNumber === null ? shownShots : [],
                        phases: detail.snapshot.summary?.phases,
                        seekRef,
                        onPlayheadChange: playhead.set,
                        brush,
                        traceOverlays: overlay.traces,
                        ...renderers,
                        autoPlay: resumeReplay,
                        onPlayingChange: (playing) => {
                          replaying.current = playing;
                        },
                      }}
                      previousShot={previousShot}
                      nextShot={nextShot}
                      goToShot={goToShot}
                      onKind={(target, kind) => void setKind(target, kind)}
                      onCorrect={correctShot}
                      onRecalibrated={readAgain}
                    />
                  )}
                  {shot && <ShotMetrics metrics={shot.metrics} visible={preferences.visible_metrics} />}
                  {sensors.error && (
                    <div className="calibration-warning" role="status">
                      {t('sensor.lanesError', { message: sensors.error })}
                    </div>
                  )}
                  <AnalysisGraphs
                    shots={statsShots}
                    timeline={shot?.timeline}
                    shift={shot?.shift}
                    onSeek={(at_us) => seekRef.current?.(at_us)}
                    onShot={selectShot}
                    lanes={
                      shot && detail
                        ? {
                            shotUs: shot.shot.t_us,
                            audio: shot.audio ?? null,
                            sensors: sensors.lanes,
                            target: shownTarget ?? detail.target,
                            projectileMm: (shownTarget ?? detail.target).default_projectile_diameter_mm,
                            playhead,
                            brush,
                            onBrush: setBrush,
                          }
                        : undefined
                    }
                  />
                  {shot && brush && (
                    <BrushMetrics
                      shot={shot}
                      target={shownTarget}
                      settings={detail.snapshot.metric_settings}
                      brush={brush}
                      onClear={() => setBrush(null)}
                    />
                  )}
                  {shot && <TraceQuality analysis={shot.analysis} raw={preferences.show_raw_metrics} />}
                  <div className="history-shots" ref={shotList}>
                    <ShotTable
                      shots={detail.snapshot.shots}
                      metrics={metricRows}
                      running={detail.snapshot.status === 'running'}
                      mode={scoreMode}
                      onReplay={selectShot}
                      onExclude={
                        stored && controls.historyExclude
                          ? (target, excluded) => void excludeShot(target, excluded)
                          : undefined
                      }
                      selected={shotNumber}
                      newestFirst={false}
                      ticks={
                        overlay.mode === 'compare'
                          ? {
                              ticked: overlay.ticked,
                              limit: MAX_COMPARE,
                              onTick: overlay.tick,
                            }
                          : undefined
                      }
                    />
                  </div>
                  {sessionId && (
                    <EpisodeList
                      sessionId={sessionId}
                      revision={`${recording}:${recordingRevision}:${reload}`}
                      running={recording}
                      selected={episodeNumber}
                      onReplay={replayEpisode}
                    />
                  )}
                </>
              ) : (
                <p className="history-empty">
                  {!sessionId
                    ? t(sessions.length ? 'history.selectSavedSession' : 'history.howToStart')
                    : opened.error
                      ? t('history.couldNotLoadSession')
                      : t('history.loadingSavedSession')}
                </p>
              )}
            </section>
          </div>
        </div>
      </div>
    </main>
  );
}
