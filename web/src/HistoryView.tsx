import { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import {
  Crosshair,
  MousePointerClick,
  RefreshCw,
  RotateCw,
  Share2,
  SkipBack,
  SkipForward,
  Pencil,
  Trash2,
} from 'lucide-react';
import { errorMessage, requestJson } from './api';
import type { FireKind } from './audioDetection';
import { ConformityFlag } from './Conformity';
import ShareDialog from './share/ShareDialog';
import { DeleteSessionDialog, DeletedSessionToast } from './HistoryDelete';
import SessionDetailsDialog from './SessionDetailsDialog';
import type { DeletedSession } from './HistoryDelete';
import { laneLabel } from './stream';
import { adjacentShot, recordLabel, resultShots, shotLabel, statisticsShots } from './shotNumbers';
import { sessionFireKinds, storedShotDelay } from './shotDelays';
import ShotTable from './ShotTable';
import { formatTotal, useScoreMode } from './scoreMode';
import ScoreModeSwitch from './ScoreModeSwitch';
import { useShortcutAction } from './shortcuts';
import TargetView, { type SeekRef } from './TargetView';
import ShotCorrection from './ShotCorrection';
import type { CorrectionScope } from './ShotCorrection';
import Recalibrate from './Recalibrate';
import type { Control } from './access';
import { t } from './i18n';
import { inputText, statusText } from './sessionWords';
import { conditionLines } from './sessionMeta';
import AnalysisOptions from './AnalysisOptions';
import AnalysisGraphs from './AnalysisGraphs';
import { useSensorLanes } from './sensors/sensorLanes';
import { brushMetrics, type BrushWindow } from './laneData';
import EpisodeList from './EpisodeList';
import { useRecordedEpisode } from './recordedEpisode';
import { cvd_palette_json } from '../pkg/oosst_wasm';
import { useAppSetting } from './appSettings';
import {
  MAX_COMPARE,
  overlayTraces,
  scopeShots,
  toggleTick,
  type OverlayMode,
  type OverlayPosition,
  type OverlayScope,
  type TraceAnswer,
} from './traceOverlay';
import SessionStats from './SessionStats';
import AnalysisCharts from './AnalysisCharts';
import ScopeGraphs from './ScopeGraphs';
import ProgressPanel from './ProgressPanel';
import SessionCompare from './SessionCompare';
import SessionExport from './SessionExport';
import SessionImport from './SessionImport';
import { formatMetric, metricDefinitions, useAnalysisPreferences } from './analysisPreferences';
import type { MetricCollection } from './analysisPreferences';
import type { AimPoint, Shot, ShotKind, Snapshot, Target } from './types';
import { shotFace, shotsOnFace } from './sessionFace';
import { useRecordedRenderers, useRecordedShot } from './recordedShot';
import ShotKindSelect from './ShotKindSelect';
import { scrollRowIntoArea } from './scrollRow';
import { enumCodec, useViewSetting } from './viewSettings';
import { tabListKeyDown } from './keyboard';
import { EMPTY_SCOPE, matchesScope, matchesSearch, scopeCodec, scopeOptions } from './historyScope';
import { usePlayhead } from './playhead';
import { useLoad } from './useLoad';
import { readTraces } from './traceRead';
import { useStateOf } from './useStateOf';

interface GroupAnalysis {
  r50_mm: number | null;
  sd_x_mm: number | null;
  sd_y_mm: number | null;
  sd_radial_mm: number | null;
  score_sd_tenths: number | null;
  shots: number;
  total_int: number;
  total_tenths: number;
  average_tenths: number | null;
  inner_tens: number;
  mpi_x_mm: number | null;
  mpi_y_mm: number | null;
  extreme_spread_mm: number | null;
  mean_radius_mm: number | null;
  series_tenths: number[];
}
interface SessionSummary {
  id: string;
  title: string;
  target_id: string;
  /** The name of the stored target (FR-REP-013); null when its data cannot be read. */
  target_name?: string | null;
  input_mode: string;
  status: string;
  elapsed_us: number;
  started_utc: string;
  updated_utc: string;
  analysis: GroupAnalysis;
  /** The lane of the session start (FR-PAR-019); null without a settings snapshot. */
  lane?: SessionLane | null;
  /** Session metadata (FR-SES-008). */
  notes?: string;
  tags?: string[];
  conditions?: Record<string, string>;
  /** Shooter, discipline and session mode of the scope filters (FR-REP-001, FR-HIST-001). */
  shooter_id?: string | null;
  discipline_id?: string | null;
  preset_id?: string | null;
  preset_name?: string | null;
}
/** The lane name and number of a stored session (docs/16 §4.3). */
interface SessionLane {
  name: string | null;
  number: number | null;
}
/** The metric rows before the answer of the station. */
const NO_ROWS: MetricCollection['rows'] = [];

interface SessionDetail {
  snapshot: Snapshot;
  target: Target;
  analysis: GroupAnalysis;
  started_utc: string;
  updated_utc: string;
  lane?: SessionLane | null;
  /** The calibration profile of the session (docs/17 §4.3). */
  calibration_profile_id?: string | null;
  /** The session has raw detections for a recalibration (FR-CAL-014). */
  raw_detections?: boolean;
  /** The shot delay of each fire kind, µs: the station gives the one that the session used. */
  shot_delays_us?: { dry: number; live: number };
  timing: {
    duration_s: number;
    average_interval_s: number | null;
    interval_sd_s: number | null;
    interval_stability_pct: number | null;
    intervals_s: number[];
  };
}
const NO_SESSIONS: SessionSummary[] = [];
const NO_TRACES: TraceAnswer[] = [];

/** One item of a list with ids and names, for example a shooter. */
interface Named {
  id: string;
  name: string;
}
const nameMap = (items: Named[] = []): ReadonlyMap<string, string> =>
  new Map(items.map((item) => [item.id, item.name]));

const metric = (value: number | null | undefined, unit = ' mm') =>
  value == null ? '--' : `${value.toFixed(2)}${unit}`;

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

const OVERLAY_MODES = enumCodec<OverlayMode>(['single', 'compare', 'all']);
const OVERLAY_POSITIONS = enumCodec<OverlayPosition>(['shot_point', 'absolute']);
const OVERLAY_SCOPES = enumCodec<OverlayScope>(['series', 'phase', 'session']);
/** The sub-tabs of History (FR-HIST-002, docs/13 §6): one session, or the progress. */
type HistoryTab = 'sessions' | 'progress';
const HISTORY_TABS = enumCodec<HistoryTab>(['sessions', 'progress']);

/** The shot delay of one fire kind of a stored session (FR-PAR-014). */
function ShotDelayControl({
  kind,
  value,
  onApply,
}: {
  kind: FireKind;
  value: number;
  onApply: (value: number) => void;
}) {
  const [text, setText] = useState(String(value));
  const parsed = Number(text);
  const valid = Number.isInteger(parsed) && Math.abs(parsed) <= 20_000;
  return (
    <span className="shot-delay-control control-bar">
      <label className="inline-field">
        {t(`history.shotDelay.${kind}`)}
        <input
          type="number"
          min={-20000}
          max={20000}
          step={100}
          value={text}
          onChange={(event) => setText(event.target.value)}
        />
      </label>
      <button
        className="button button-secondary"
        disabled={!valid || parsed === value}
        onClick={() => onApply(parsed)}
      >
        {t('history.applyShotDelay')}
      </button>
    </span>
  );
}

export default function HistoryView({
  initialSessionId,
  initialShotNumber,
  controls = ALL_CONTROLS,
  canSetKind = true,
  runningSessionId = null,
}: {
  initialSessionId: string | null;
  initialShotNumber: number | null;
  /** The controls that the role can use (FR-NET-003); the station checks each request. */
  controls?: typeof ALL_CONTROLS;
  /** The role can change the kind of a shot (`shot.set_kind`, FR-SES-011). */
  canSetKind?: boolean;
  /** The running or paused session: the view locks to it (FR-REP-001). */
  runningSessionId?: string | null;
}) {
  const [preferences] = useAnalysisPreferences();
  // Each selection of a shot shows its complete trace again, also when the
  // shot is already selected and its replay stands before the shot (FR-REP-002).
  const [selection, setSelection] = useState(0);
  const playhead = usePlayhead();
  // Trace overlays (FR-REP-004, FR-PAR-004).
  const [overlayMode, setOverlayMode] = useViewSetting<OverlayMode>(
    'history',
    'overlay_mode',
    OVERLAY_MODES,
    'single',
  );
  const [overlayPosition, setOverlayPosition] = useViewSetting<OverlayPosition>(
    'history',
    'overlay_position',
    OVERLAY_POSITIONS,
    'shot_point',
  );
  const [overlayScope, setOverlayScope] = useViewSetting<OverlayScope>(
    'history',
    'overlay_scope',
    OVERLAY_SCOPES,
    'session',
  );
  const [chartShots, setChartShots] = useState<Shot[]>([]);
  const overlayPalette = useMemo(() => JSON.parse(cvd_palette_json()) as string[], []);
  const [sessionId, setSessionId] = useState<string | null>(initialSessionId);
  const [shotNumber, setShotNumber] = useState<number | null>(initialShotNumber);
  // These states belong to the open session or to its selected shot.
  const shotKey = `${sessionId}:${shotNumber}`;
  const seekRef: SeekRef = useRef(null);
  const [brush, setBrush] = useStateOf<BrushWindow | null>(shotKey, null);
  const [ticked, setTicked] = useStateOf<number[]>(sessionId, []);
  const [modelId, setModelId] = useStateOf(sessionId, '');
  // A replayed non-shot episode (FR-REP-005); it clears the shot.
  const [episodeNumber, setEpisodeNumber] = useStateOf<number | null>(sessionId, null);
  const [filter, setFilter] = useState('');
  const [reload, setReload] = useState(0);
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
  const shooters = useLoad<{ shooters: Named[] }>('/api/v1/shooters?include_archived=true', {
    revision: reload,
  }).data?.shooters;
  const disciplines = useLoad<{ disciplines: Named[] }>('/api/v1/disciplines').data?.disciplines;
  const shooterNames = useMemo(() => nameMap(shooters), [shooters]);
  const disciplineNames = useMemo(() => nameMap(disciplines), [disciplines]);
  const exportSession = (session: SessionDetail) => ({
    snapshot: session.snapshot,
    started_utc: session.started_utc,
    shooterName: session.snapshot.shooter_id ? shooterNames.get(session.snapshot.shooter_id) : undefined,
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
  // Shot correction of an ended session (FR-CAL-011): the true position.
  const [correctionPoint, setCorrectionPoint] = useStateOf<AimPoint | null>(shotKey, null);
  // Recalibration of an ended session (FR-CAL-014): the open panel and the
  // number of shots that the last recalibration moved.
  const [recalibrating, setRecalibrating] = useStateOf(sessionId, false);
  const [recalibrated, setRecalibrated] = useStateOf<number | null>(sessionId, null);
  /** The shots of the last delay change (FR-PAR-014, A10). */
  const [delayed, setDelayed] = useStateOf<{ moved: number; skipped: number } | null>(sessionId, null);
  // Delete of a saved session (FR-REP-008): the open confirmation and the
  // deleted session while its undo window is open.
  const [confirmDelete, setConfirmDelete] = useState(false);
  // The share image of the open session (FR-REP-010).
  const [sharing, setSharing] = useStateOf(sessionId, false);
  const [editing, setEditing] = useStateOf(sessionId, false);
  const [deleted, setDeleted] = useState<DeletedSession | null>(null);
  const clearDeleted = useCallback(() => setDeleted(null), []);

  // A new running session must be in the list, so the view can lock to it.
  const list = useLoad<SessionSummary[]>('/api/v1/history/sessions', {
    revision: `${reload}:${runningSessionId}`,
    read: async (path, signal) => {
      const answer = await requestJson<SessionSummary[]>(path, { signal });
      setSessionId((id) => id ?? answer[0]?.id ?? null);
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
        setShotNumber(
          linked && shots.some((shot) => shot.number === linked) ? linked : (shots.at(-1)?.number ?? null),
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
  const overlayNumbers = useMemo(() => {
    if (!detail || overlayMode === 'single') return [];
    const { shots, faces } = detail.snapshot;
    const onFace = shotsOnFace(shots, faces, faceId).map((item) => item.number);
    const numbers = overlayMode === 'compare' ? ticked : scopeShots(shots, overlayScope, shotNumber);
    return numbers.filter((number) => onFace.includes(number));
  }, [detail, faceId, overlayMode, overlayScope, ticked, shotNumber]);
  const overlayKey = overlayNumbers.join(',');
  const beforeMs = preferences.control_ms;
  const followthroughMs = useAppSetting<number>('metrics.followthrough_ms');
  const overlayRead = useLoad<TraceAnswer[]>(
    sessionPath && overlayKey
      ? `${sessionPath}/traces?shots=${overlayKey}&before_ms=${beforeMs}&after_ms=${followthroughMs}`
      : null,
    {
      subject: sessionId ?? '',
      revision: reload,
      read: (_path, signal) =>
        readTraces(sessionPath ?? '', overlayNumbers, beforeMs, followthroughMs, signal),
    },
  );
  const overlayAnswers = overlayRead.data ?? NO_TRACES;
  const overlays = useMemo(
    () => (overlayMode === 'single' ? null : overlayTraces(overlayAnswers, overlayPosition, overlayPalette)),
    [overlayMode, overlayAnswers, overlayPosition, overlayPalette],
  );
  const metricSettings = detail?.snapshot.metric_settings;
  const windowMetrics = useMemo(
    () =>
      brush && shot && shownTarget ? brushMetrics(shot.points, shownTarget, brush, metricSettings) : null,
    [brush, shot, shownTarget, metricSettings],
  );
  const shownError =
    error ||
    (list.error ??
      opened.error ??
      metrics.error ??
      recorded.error ??
      recordedEpisode.error ??
      overlayRead.error);
  /** Reads the list and the open session again. */
  function readAgain() {
    setError('');
    setReload((value) => value + 1);
  }

  const shown = sessions.filter(
    (session) =>
      matchesScope(session, scope) &&
      matchesSearch(filter, [
        session.title,
        session.target_id,
        session.target_name,
        inputText(session.input_mode),
        statusText(session.status),
        session.notes,
        ...(session.tags ?? []),
        session.lane && laneLabel(session.lane),
        session.shooter_id && shooterNames.get(session.shooter_id),
        session.discipline_id && disciplineNames.get(session.discipline_id),
        session.preset_name,
      ]),
  );
  const shownIds = useMemo(() => new Set(shown.map((session) => session.id)), [shown]);
  const options = useMemo(
    () => scopeOptions(sessions, disciplineNames, shooterNames, scope),
    [sessions, disciplineNames, shooterNames, scope],
  );
  const analysis = detail?.analysis;
  const columns = metricDefinitions().filter((metric) => preferences.visible_metrics.includes(metric.key));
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
  /** The session leaves the list at once and its detail closes. */
  function sessionDeleted(session: DeletedSession) {
    setConfirmDelete(false);
    list.replace(sessions.filter((item) => item.id !== session.id));
    setSessionId(null);
    setShotNumber(null);
    setDeleted(session);
  }
  async function undoDelete(session: DeletedSession) {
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
    }
  }
  async function submitCorrection(point: AimPoint, scope: CorrectionScope) {
    await requestJson(`/api/v1/sessions/${encodeURIComponent(sessionId!)}/correct-shot`, {
      method: 'POST',
      body: JSON.stringify({ shot_number: shotNumber, x_mm: point.x_mm, y_mm: point.y_mm, scope }),
    });
    setCorrectionPoint(null);
    readAgain();
  }
  /** Excludes a stored shot from statistics or includes it again (FR-SES-005). */
  async function excludeShot(target: Shot, excluded: boolean) {
    setError('');
    try {
      await requestJson(`/api/v1/sessions/${encodeURIComponent(sessionId!)}/exclude-shot`, {
        method: 'POST',
        body: JSON.stringify({ shot_number: target.number, excluded }),
      });
      readAgain();
    } catch (reason) {
      setError(errorMessage(reason));
    }
  }
  /** Sets the shot delay of one fire kind of the stored session after the fact (FR-PAR-014). */
  async function applyShotDelay(delayUs: number, kind: FireKind) {
    setError('');
    try {
      const result = await requestJson<{ moved: number[]; skipped: number[] }>(
        `/api/v1/sessions/${encodeURIComponent(sessionId!)}/shot-delay`,
        { method: 'POST', body: JSON.stringify({ delay_us: delayUs, fire_kind: kind }) },
      );
      setDelayed({ moved: result.moved.length, skipped: result.skipped.length });
      readAgain();
    } catch (reason) {
      setError(errorMessage(reason));
    }
  }
  /** Changes the kind of a stored shot (FR-SES-011). */
  async function setKind(target: Shot, kind: ShotKind) {
    setError('');
    try {
      await requestJson(`/api/v1/sessions/${encodeURIComponent(sessionId!)}/set-kind`, {
        method: 'POST',
        body: JSON.stringify({ shot_number: target.number, kind }),
      });
      readAgain();
    } catch (reason) {
      setError(errorMessage(reason));
    }
  }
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
        <aside className="history-library" aria-label={t('history.savedSessions')}>
          {lockable && (
            <div className="history-lock">
              {locked && (
                <p className="history-locked" role="status">
                  {t('history.locked')}
                </p>
              )}
              <label className="history-browse">
                <input
                  type="checkbox"
                  role="switch"
                  checked={browse}
                  onChange={(event) => changeBrowse(event.target.checked)}
                />
                {t('history.browse')}
              </label>
            </div>
          )}
          <fieldset className="history-scope">
            <legend>{t('history.scope.title')}</legend>
            <label>
              {t('history.scope.shooter')}
              <select
                aria-label={t('history.scope.shooter')}
                value={scope.shooter ?? ''}
                onChange={(event) => setScope({ ...scope, shooter: event.target.value })}
              >
                <option value="">{t('history.scope.allShooters')}</option>
                {options.shooters.map((option) => (
                  <option key={option.id} value={option.id}>
                    {option.label}
                  </option>
                ))}
              </select>
            </label>
            <label>
              {t('history.scope.discipline')}
              <select
                aria-label={t('history.scope.discipline')}
                value={scope.discipline}
                onChange={(event) => setScope({ ...scope, discipline: event.target.value })}
              >
                <option value="">{t('history.scope.allDisciplines')}</option>
                {options.disciplines.map((option) => (
                  <option key={option.id} value={option.id}>
                    {option.label}
                  </option>
                ))}
              </select>
            </label>
            <label>
              {t('history.scope.mode')}
              <select
                aria-label={t('history.scope.mode')}
                value={scope.mode}
                onChange={(event) => setScope({ ...scope, mode: event.target.value })}
              >
                <option value="">{t('history.scope.allModes')}</option>
                {options.modes.map((option) => (
                  <option key={option.id} value={option.id}>
                    {option.label}
                  </option>
                ))}
              </select>
            </label>
            <label>
              {t('history.scope.from')}
              <input
                type="date"
                value={scope.from}
                max={scope.to || undefined}
                onChange={(event) => setScope({ ...scope, from: event.target.value })}
              />
            </label>
            <label>
              {t('history.scope.to')}
              <input
                type="date"
                value={scope.to}
                min={scope.from || undefined}
                onChange={(event) => setScope({ ...scope, to: event.target.value })}
              />
            </label>
            <small className="history-scope-count">
              {t('history.scope.count', { shown: shown.length, total: sessions.length })}
            </small>
          </fieldset>
          <label className="history-filter">
            {t('history.filterSessions')}
            <input type="search" value={filter} onChange={(event) => setFilter(event.target.value)} />
          </label>
          {shown.length === 0 && (
            <p className="history-empty">
              {sessions.length ? t('history.noMatchingSessions') : t('history.noSavedSessionsYet')}
            </p>
          )}
          <ul>
            {shown.map((session) => (
              <li key={session.id}>
                <button
                  className={session.id === sessionId ? 'history-session selected' : 'history-session'}
                  aria-pressed={session.id === sessionId}
                  onClick={() => {
                    openSession(session.id);
                    // The selected session shows on the Sessions sub-tab.
                    setTab('sessions');
                  }}
                >
                  <strong>{session.title}</strong>
                  {session.shooter_id && shooterNames.has(session.shooter_id) && (
                    <span>{shooterNames.get(session.shooter_id)}</span>
                  )}
                  <time>{new Date(session.started_utc).toLocaleString()}</time>
                  <span>
                    {t(session.analysis.shots === 1 ? 'history.sessionLineOne' : 'history.sessionLine', {
                      shots: session.analysis.shots,
                      score: formatTotal(session.analysis, scoreMode),
                      status: statusText(session.status),
                    })}
                  </span>
                  <small>
                    {session.target_name ?? session.target_id.split('_').join(' ')} ·{' '}
                    {inputText(session.input_mode)}
                    {session.lane && <> · {laneLabel(session.lane)}</>}
                  </small>
                  {session.tags?.length ? (
                    <small className="history-tags">{session.tags.join(', ')}</small>
                  ) : null}
                </button>
              </li>
            ))}
          </ul>
        </aside>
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
                revision={`${reload}:${runningSessionId}`}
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
                  <header className="history-session-heading">
                    <div>
                      <span className="eyebrow">
                        {inputText(detail.snapshot.input_mode).toUpperCase()} ·{' '}
                        {statusText(detail.snapshot.status).toUpperCase()}
                      </span>
                      <div className="history-session-title">
                        <h2>{detail.snapshot.title}</h2>
                        {resultShots(detail.snapshot.shots).length > 0 && (
                          <button className="button button-secondary" onClick={() => setSharing(true)}>
                            <Share2 size={15} /> {t('share.open')}
                          </button>
                        )}
                        {controls.historyDetails && stored && (
                          <button className="button button-secondary" onClick={() => setEditing(true)}>
                            <Pencil size={15} /> {t('history.editDetails')}
                          </button>
                        )}
                      </div>
                      <p>
                        {new Date(detail.started_utc).toLocaleString()} ·{' '}
                        {(detail.snapshot.elapsed_us / 60_000_000).toFixed(1)} {t('history.min')}{' '}
                        {detail.target.name}
                        {detail.lane && <> · {laneLabel(detail.lane)}</>}
                      </p>
                      {detail.snapshot.summary && <ConformityFlag summary={detail.snapshot.summary} />}
                      <SessionMetaList
                        snapshot={detail.snapshot}
                        shooter={
                          shooterNames.get(detail.snapshot.shooter_id ?? '') ?? detail.snapshot.shooter_name
                        }
                      />
                    </div>
                    <div className="history-session-actions control-bar">
                      <button
                        className="button button-secondary"
                        aria-pressed={shotNumber === null}
                        onClick={() => {
                          setEpisodeNumber(null);
                          setShotNumber(null);
                        }}
                      >
                        <Crosshair size={15} /> {t('history.shotGroup')}
                      </button>
                      {controls.historyShotDelay &&
                        stored &&
                        sessionFireKinds(detail.snapshot.shots).map((kind) => (
                          <ShotDelayControl
                            key={`${sessionId}:${kind}:${storedShotDelay(detail, kind)}`}
                            kind={kind}
                            value={storedShotDelay(detail, kind)}
                            onApply={(value) => void applyShotDelay(value, kind)}
                          />
                        ))}
                      <SessionExport
                        session={exportSession(detail)}
                        target={detail.target}
                        rows={metricRows?.control_ms === preferences.control_ms ? metricRows.rows : null}
                        shotNumber={shotNumber}
                        controlMs={preferences.control_ms}
                        canvas={() =>
                          analysisRef.current?.querySelector<HTMLCanvasElement>('canvas.target-canvas') ??
                          null
                        }
                        onError={setError}
                        metricKeys={preferences.visible_metrics.slice(0, 3)}
                      />
                      {controls.historyDelete && (
                        <button
                          className="button button-secondary"
                          title={t('history.deleteSessionHelp')}
                          onClick={() => setConfirmDelete(true)}
                        >
                          <Trash2 size={15} /> {t('history.deleteSession')}
                        </button>
                      )}
                    </div>
                  </header>
                  <AnalysisOptions />
                  <details className="history-statistics" open>
                    <summary>{t('history.statistics')}</summary>
                    <SessionStats
                      tiles={false}
                      shots={statsShots}
                      metrics={metricRows}
                      onShot={selectShot}
                      ticked={ticked}
                      onScopeShots={setChartShots}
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
                      onUseAsModel={setModelId}
                    />
                  </details>
                  <div className="history-target-band">
                    <div className="history-replay-heading">
                      <h3>
                        {shotNumber
                          ? t('history.shotReplay', {
                              recordLabel: recordLabel(detail.snapshot.shots, shotNumber, false),
                            })
                          : t('history.sessionShotGroup')}
                      </h3>
                      {correctable && !correctionPoint && (
                        <button
                          className="button button-secondary"
                          title={t('history.adjustShotHelp')}
                          onClick={() =>
                            setCorrectionPoint({ x_mm: selectedShot.x_mm, y_mm: selectedShot.y_mm })
                          }
                        >
                          <MousePointerClick size={15} /> {t('history.adjustShot')}
                        </button>
                      )}
                      {selectedShot && stored && canSetKind && (
                        <ShotKindSelect
                          value={selectedShot.kind ?? 'practice'}
                          onChange={(kind) => void setKind(selectedShot, kind)}
                        />
                      )}
                      {stored && !recalibrating && controls.historyRecalibrate && (
                        <button
                          className="button button-secondary"
                          title={t('history.recalibrateHelp')}
                          onClick={() => {
                            setRecalibrated(null);
                            setRecalibrating(true);
                          }}
                        >
                          <RotateCw size={15} /> {t('history.recalibrate')}
                        </button>
                      )}
                      <span>
                        {shot?.shot.timing_approx
                          ? t('history.approximateVTiming')
                          : shot && !shot.complete
                            ? t('history.recordingFollowThrough')
                            : t('history.recordedData')}
                      </span>
                    </div>
                    {delayed && (
                      <div className="calibration-warning" role="status">
                        {t('history.shotDelay.applied', delayed)}
                      </div>
                    )}
                    {recalibrated !== null && (
                      <div className="calibration-warning" role="status">
                        {t('recalibrate.applied', {
                          moved: recalibrated,
                          total: formatTotal(analysis, scoreMode),
                        })}
                      </div>
                    )}
                    {recalibrating && sessionId && (
                      <Recalibrate
                        sessionId={sessionId}
                        shotNumber={correctable ? selectedShot.number : null}
                        shotLabel={correctable ? shotLabel(selectedShot, false) : null}
                        profileId={detail.calibration_profile_id ?? null}
                        rawDetections={detail.raw_detections ?? false}
                        onCancel={() => setRecalibrating(false)}
                        onApplied={(result) => {
                          setRecalibrating(false);
                          setRecalibrated(result.moved_shots.length);
                          readAgain();
                        }}
                      />
                    )}
                    {shot && shot.points.length === 0 && (
                      <div className="history-empty">{t('history.noRecordedTraceAvailable')}</div>
                    )}
                    {correctionPoint && selectedShot && (
                      <ShotCorrection
                        target={shownTarget ?? detail.target}
                        shots={counted.slice(0, counted.indexOf(selectedShot) + 1)}
                        inputMode={detail.snapshot.input_mode}
                        point={correctionPoint}
                        onPoint={setCorrectionPoint}
                        onCancel={() => setCorrectionPoint(null)}
                        stored={{
                          laterShots: counted.length - counted.indexOf(selectedShot) - 1,
                          submit: submitCorrection,
                        }}
                      />
                    )}
                    <div className="overlay-controls" role="group" aria-label={t('overlay.group')}>
                      {(['single', 'compare', 'all'] as const).map((mode) => (
                        <button
                          key={mode}
                          className={`button ${overlayMode === mode ? 'button-primary' : 'button-secondary'}`}
                          aria-pressed={overlayMode === mode}
                          onClick={() => setOverlayMode(mode)}
                        >
                          {t(`overlay.mode.${mode}`)}
                        </button>
                      ))}
                      {overlayMode === 'all' && (
                        <label>
                          {t('overlay.scope')}
                          <select
                            value={overlayScope}
                            onChange={(event) => setOverlayScope(event.target.value as OverlayScope)}
                          >
                            {(['series', 'phase', 'session'] as const).map((scope) => (
                              <option key={scope} value={scope}>
                                {t(`overlay.scope.${scope}`)}
                              </option>
                            ))}
                          </select>
                        </label>
                      )}
                      {overlayMode !== 'single' && (
                        <label>
                          {t('overlay.position')}
                          <select
                            value={overlayPosition}
                            onChange={(event) => setOverlayPosition(event.target.value as OverlayPosition)}
                          >
                            <option value="shot_point">{t('overlay.position.shotPoint')}</option>
                            <option value="absolute">{t('overlay.position.absolute')}</option>
                          </select>
                        </label>
                      )}
                      {overlayMode === 'compare' && (
                        <span className="overlay-hint">
                          {ticked.length >= MAX_COMPARE
                            ? t('overlay.limit', { limit: MAX_COMPARE })
                            : t('overlay.tickHint', { limit: MAX_COMPARE })}
                        </span>
                      )}
                    </div>
                    {overlays && (
                      <ul className="overlay-legend" aria-label={t('overlay.legend')}>
                        {overlays.map((overlay) => {
                          const record = detail.snapshot.shots.find((item) => item.number === overlay.number);
                          return (
                            <li key={overlay.number} data-number={overlay.number}>
                              <span className="overlay-swatch" style={{ background: overlay.color }} />
                              {record ? shotLabel(record, false) : overlay.number}
                            </li>
                          );
                        })}
                      </ul>
                    )}
                    <TargetView
                      key={`${sessionId}:${episodeNumber === null ? (shotNumber ?? 'group') : `episode-${episodeNumber}`}:${selection}`}
                      correction={
                        correctionPoint && selectedShot
                          ? {
                              shotNumber: selectedShot.number,
                              point: correctionPoint,
                              onPoint: setCorrectionPoint,
                            }
                          : null
                      }
                      target={replayFace}
                      trace={episodeNumber === null ? trace : recordedEpisode.trace}
                      recorded
                      live={episodeNumber === null && shot ? recordedLive : null}
                      sighter={episodeNumber === null && selectedShot?.kind === 'sighter'}
                      selectedShotNumber={shotNumber}
                      shots={episodeNumber === null ? shownShots : []}
                      seekRef={seekRef}
                      onPlayheadChange={playhead.set}
                      brush={brush}
                      traceOverlays={overlays}
                      {...renderers}
                      autoPlay={resumeReplay}
                      onPlayingChange={(playing) => {
                        replaying.current = playing;
                      }}
                      replayNavigation={
                        <span
                          className="shot-navigation"
                          role="group"
                          aria-label={t('history.shotNavigation')}
                        >
                          <button
                            className="button button-secondary icon-button"
                            aria-label={t('history.previousShot')}
                            title={t('history.previousShotHelp')}
                            disabled={previousShot === null}
                            onClick={() => goToShot(previousShot)}
                          >
                            <SkipBack size={15} />
                          </button>
                          <button
                            className="button button-secondary icon-button"
                            aria-label={t('history.nextShot')}
                            title={t('history.nextShotHelp')}
                            disabled={nextShot === null}
                            onClick={() => goToShot(nextShot)}
                          >
                            <SkipForward size={15} />
                          </button>
                        </span>
                      }
                    />
                  </div>
                  {shot && columns.length > 0 && (
                    <dl className="analysis-stats" aria-label={t('history.selectedShotMetrics')}>
                      {columns.map((metric) => (
                        <div key={metric.key}>
                          <dt>{metric.label}</dt>
                          <dd>{formatMetric(shot.metrics[metric.key], metric.unit)}</dd>
                        </div>
                      ))}
                    </dl>
                  )}
                  {shot?.metrics.low_coverage === true && (
                    <div className="calibration-warning" role="status">
                      {t('history.lowMetricCoverage', {
                        formatMetric: formatMetric(shot.metrics.coverage_pct, '%'),
                      })}
                    </div>
                  )}
                  {shot?.metrics.recoil === true &&
                    columns.some((metric) => metric.analyzer === 'core.follow_through') && (
                      <p className="detection-note">{t('history.recoilShot')}</p>
                    )}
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
                    <section className="brush-metrics" aria-label={t('lanes.brush')}>
                      <header>
                        <h3>{t('lanes.brush')}</h3>
                        <span>
                          {t('lanes.brushRange', {
                            from: ((brush.from_us - shot.shot.t_us) / 1_000_000).toFixed(2),
                            to: ((brush.to_us - shot.shot.t_us) / 1_000_000).toFixed(2),
                          })}
                        </span>
                        <button className="button button-secondary" onClick={() => setBrush(null)}>
                          {t('lanes.clearBrush')}
                        </button>
                      </header>
                      {windowMetrics && windowMetrics.covered_ms > 0 ? (
                        <dl className="analysis-stats">
                          <div>
                            <dt>{t('lanes.meanDistance')}</dt>
                            <dd>{formatMetric(windowMetrics.mean_distance_mm, 'mm')}</dd>
                          </div>
                          <div>
                            <dt>{t('lanes.inTen')}</dt>
                            <dd>{formatMetric(windowMetrics.p10_pct, '%')}</dd>
                          </div>
                          <div>
                            <dt>{t('lanes.meanSpeed')}</dt>
                            <dd>{formatMetric(windowMetrics.speed_mm_s, 'mm/s')}</dd>
                          </div>
                          <div>
                            <dt>{t('lanes.length')}</dt>
                            <dd>{formatMetric(windowMetrics.length_mm, 'mm')}</dd>
                          </div>
                        </dl>
                      ) : (
                        <p className="history-empty">{t('lanes.noSamples')}</p>
                      )}
                    </section>
                  )}
                  {shot && preferences.show_raw_metrics && (
                    <dl className="analysis-stats" aria-label={t('history.shotTraceAnalysis')}>
                      <div>
                        <dt>{t('history.recordedSamples')}</dt>
                        <dd>{shot.analysis.samples}</dd>
                      </div>
                      <div>
                        <dt>{t('history.distanceCenter')}</dt>
                        <dd>{metric(shot.analysis.distance_mm)}</dd>
                      </div>
                      <div>
                        <dt>{t('history.preShotCoverage1')}</dt>
                        <dd>{shot.analysis.pre_shot_coverage_pct.toFixed(1)}%</dd>
                      </div>
                      <div>
                        <dt>{t('history.rawPathLast1')}</dt>
                        <dd>{metric(shot.analysis.raw_path_1s_mm)}</dd>
                      </div>
                      <div>
                        <dt>{t('history.rawSpeedLast1')}</dt>
                        <dd>{metric(shot.analysis.raw_speed_1s_mm_s, ' mm/s')}</dd>
                      </div>
                      <div>
                        <dt>{t('history.timeWeightedAimX')}</dt>
                        <dd>
                          {metric(shot.analysis.average_aim_x_mm)} / {metric(shot.analysis.average_aim_y_mm)}
                        </dd>
                      </div>
                      <div>
                        <dt>{t('history.releaseDeviation')}</dt>
                        <dd>{metric(shot.analysis.release_deviation_mm)}</dd>
                      </div>
                    </dl>
                  )}
                  {shot && shot.analysis.pre_shot_coverage_pct < 80 && (
                    <div className="calibration-warning" role="status">
                      {t('history.limitedPreShotCoverage', {
                        pre_shot_coverage_pct: shot.analysis.pre_shot_coverage_pct.toFixed(1),
                      })}
                    </div>
                  )}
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
                        overlayMode === 'compare'
                          ? {
                              ticked,
                              limit: MAX_COMPARE,
                              onTick: (number) => setTicked((current) => toggleTick(current, number)),
                            }
                          : undefined
                      }
                    />
                  </div>
                  {sessionId && (
                    <EpisodeList
                      sessionId={sessionId}
                      revision={`${recordingRevision}:${reload}`}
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

/** The shooter, notes, tags and conditions of a stored session (FR-SES-008, FR-SES-013). */
function SessionMetaList({ snapshot, shooter }: { snapshot: Snapshot; shooter: string | null | undefined }) {
  const conditions = conditionLines(snapshot.conditions);
  if (!shooter && !snapshot.notes && !snapshot.tags?.length && !conditions.length) return null;
  return (
    <ul className="history-meta" aria-label={t('history.details')}>
      {shooter && (
        <li>
          <strong>{t('history.shooter')}</strong> {shooter}
        </li>
      )}
      {snapshot.notes && (
        <li>
          <strong>{t('history.notes')}</strong> {snapshot.notes}
        </li>
      )}
      {snapshot.tags?.length ? (
        <li>
          <strong>{t('history.tags')}</strong> {snapshot.tags.join(', ')}
        </li>
      ) : null}
      {conditions.length ? (
        <li>
          <strong>{t('history.conditions')}</strong> {conditions.join(' · ')}
        </li>
      ) : null}
    </ul>
  );
}
