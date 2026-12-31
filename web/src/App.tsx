import { memo, useCallback, useEffect, useMemo, useRef, useState } from 'react';
import { kind_centers_json } from '../pkg/oosst_wasm';
import { CircleDot, Ellipsis, Monitor, MousePointerClick, Move, Plus } from 'lucide-react';
import { accessOf, allows, controls, settingsSections } from './access';
import ReadinessIndicator from './ReadinessIndicator';
import {
  READINESS_BANNER_ID,
  readinessLine,
  acceptsShotEdits,
  sessionRuns,
  topBarIndicator,
  withReadinessLine,
} from './readiness';
import { useReadiness } from './readinessPoll';
import { errorMessage, requestJson } from './api';
import { useAppSettings } from './appSettings';
import CameraSettings from './CameraSettings';
import DiagnosticsView from './DiagnosticsView';
import { formatBytes } from './diagnostics';
import { HiddenSettingsGroup } from './uiMode';
import HistoryView from './HistoryView';
import ToolsView from './tools/ToolsView';
import { bannerGroup, settingsHash, type SettingsGroup } from './settingsGroups';
import { useViewAddress } from './viewAddress';
import AnalysisOptions from './AnalysisOptions';
import AnalysisGraphs from './AnalysisGraphs';
import { useAnalysisPreferences } from './analysisPreferences';
import type { MetricCollection } from './analysisPreferences';
import { BannerStack, useNotify, type Banner } from './Notifications';
import NudgePad from './NudgePad';
import { formatTotal, useScoreMode } from './scoreMode';
import ScoreModeSwitch from './ScoreModeSwitch';
import ShortcutHelp from './ShortcutHelp';
import {
  useGlobalShortcuts,
  useShortcutAction,
  useShortcutBindings,
  dispatchShortcut,
  toggleFullscreen,
} from './shortcuts';
import ShotSummary, { DistancePanel } from './ShotSummary';
import ShotTable from './ShotTable';
import { shotsOnFace } from './sessionFace';
import { statisticsShots } from './shotNumbers';
import ViewBoundary from './ViewBoundary';
import { perfWindow, stationBanners, useStationStatus, type StationPerf } from './stationStatus';
import StatusFooter from './StatusFooter';
import './LiveChrome.css';
import { boolCodec, useViewSetting } from './viewSettings';
import HoleDetection from './HoleDetection';
import LiveGraphs from './LiveGraphs';
import LivePanel from './LivePanel';
import { t } from './i18n';
import { sessionClock, statusText } from './sessionWords';
import { MAIN_CONTENT_ID, tabListKeyDown } from './keyboard';
import { defaultAt } from './settingsSchema';
import { notesByShot, useSessionNotes } from './notes';
import {
  startLiveStation,
  type KindCenters,
  type LiveStation,
  type LiveStationHandlers,
  type RejectedTrigger,
} from './liveStation';
import type { StreamStatus } from './stream';
import { missingForCamera } from './SessionInputSource';
import StartGuide, { DemoNotice, useGuideHidden } from './StartGuide';
import NewSessionDialog from './NewSessionDialog';
import { useNewSession } from './useNewSession';
import SessionStats from './SessionStats';
import SessionControls from './SessionControls';
import CoachView from './coach/CoachView';
import { frameSizeOf } from './previewOrientation';
import type { CoachPanelContext } from './coach/panels';
import { useSoundLog } from './soundLog';
import ShotCorrection from './ShotCorrection';
import { DiscardToast, RejectedShots, SessionSummaryDialog, headlineTotals } from './SessionRuntime';
import LiveTargetView, { type LiveTargetProps } from './LiveTargetView';
import { styledTrace } from './traceSegments';
import TopBar from './TopBar';
import TimerBar from './TimerBar';
import TargetSwapDialog from './TargetSwapDialog';
import SignalOutput, { useSignalChoice } from './SignalOutput';
import SensorValues from './sensors/SensorValues';
import { SENSOR_VALUES_VIEW } from './sensors/sensorView';
import type { AimPoint, CameraSettingsSnapshot, Snapshot, Shot, Target } from './types';

import { withProjectile } from './targetFace';
import { useLatest } from './useLatest';
import { useNow } from './useNow';
import { useLoad } from './useLoad';
import { useStateOf } from './useStateOf';

/** The banners that a view does not show, although their condition can exist (FR-UI-004). */
const HIDDEN_OUTSIDE_LIVE = [READINESS_BANNER_ID];
const HIDDEN_IN_SETTINGS = [READINESS_BANNER_ID, 'calibration'];
const hiddenBanners = (view: string) =>
  view === 'live' ? undefined : view === 'settings' ? HIDDEN_IN_SETTINGS : HIDDEN_OUTSIDE_LIVE;
/** The time from a `shot.metrics_patch` to the read of the stored metrics. */
const METRIC_PATCH_DELAY_MS = 400;

// The live messages (timers, state, perf) re-render App several times per
// second during a session. These views re-render only when their props
// change, so a session does not keep the page busy (NFR-PERF-005).
const SettingsPage = memo(CameraSettings);
const ToolsPage = memo(ToolsView);
const DiagnosticsPage = memo(DiagnosticsView);
const HistoryPage = memo(HistoryView);

const defaultSnapshot: Snapshot = {
  session_id: null,
  status: 'idle',
  title: '',
  target_id: 'issf_10m_air_pistol',
  input_mode: 'simulator',
  elapsed_us: 0,
  shots: [],
};

export default function App() {
  const [analysisPreferences, setAnalysisPreferences] = useAnalysisPreferences();
  const notify = useNotify();
  const status = useStationStatus();
  const now = useNow();
  const [scoreMode, setScoreMode] = useScoreMode();
  /** The controls that a phone hides at first (FR-UI-007). */
  const [moreActions, setMoreActions] = useState(false);
  const [distanceMode, setDistanceMode] = useViewSetting(
    'live',
    'distance_mode',
    boolCodec,
    defaultAt<boolean>('display.distance_mode'),
  );
  // FR-SEN-009: the sensor values of this browser (Settings → Camera → Devices).
  const [showSensors] = useViewSetting(...SENSOR_VALUES_VIEW);
  // FR-DET-009: the spike delay of this browser (Settings → Trace).
  const [spikeDelay] = useViewSetting(
    'live',
    'spike_delay',
    boolCodec,
    defaultAt<boolean>('display.spike_delay'),
  );
  const spikeDelayRef = useLatest(spikeDelay);
  const { bindings, bind, reset: resetShortcuts } = useShortcutBindings();
  const [helpOpen, setHelpOpen] = useState(false);
  const [capturingKey, setCapturingKey] = useState(false);
  const [nudgeOpen, setNudgeOpen] = useState(false);
  const [traceTrackingPct, setTraceTrackingPct] = useState<number | null>(null);
  // The count of the `shot.metrics_patch` messages: an exclusion, a deletion
  // or a kind change gives other shots new values (FR-SES-005).
  const [metricPatches, setMetricPatches] = useState(0);
  const [readPatches, setReadPatches] = useState(0);
  const [snapshot, setSnapshot] = useState(defaultSnapshot);
  // The user can edit a custom target between two sessions: each session
  // reads its face again. Without a face the target and the trace are empty,
  // so a failed read starts again (NFR-USA-010).
  const { data: face, error: faceError } = useLoad<Target>(
    `/api/v1/targets/${encodeURIComponent(snapshot.target_id)}`,
    { revision: snapshot.session_id ?? '' },
  );
  // FR-SCO-006: the shots, the correction and the trace colours use the
  // effective projectile of the session.
  const target = useMemo(() => withProjectile(face, snapshot.projectile_mm), [face, snapshot.projectile_mm]);
  const [sideTab, setSideTab] = useState<'shots' | 'stats' | 'graphs'>('shots');
  const station = useRef<LiveStation | null>(null);
  const [streamStatus, setStreamStatus] = useState<StreamStatus | null>(null);
  // FR-COACH-005: the notes of the session. A new connection reads them again.
  const sessionNotes = useSessionNotes(
    snapshot.session_id,
    streamStatus?.state === 'connected' ? streamStatus.reconnects : -1,
  );
  const shotNotes = useMemo(() => notesByShot(sessionNotes.notes), [sessionNotes.notes]);
  // FR-COACH-006: the sound event log merges the state and the sound messages.
  const soundLog = useSoundLog(
    snapshot.session_id,
    streamStatus?.state === 'connected' ? streamStatus.reconnects : -1,
  );
  const [stationPerf, setStationPerf] = useState<StationPerf | null>(null);
  const connected = streamStatus?.state === 'connected';
  // FR-NET-003: hide the controls that the role cannot use. The station checks each command.
  const role = streamStatus?.role ?? null;
  const permissions = streamStatus?.permissions ?? null;
  const access = useMemo(() => accessOf({ role, permissions }), [role, permissions]);
  const [signalChoice, setSignalChoice] = useSignalChoice(role);
  const can = (name: string) => allows(access, name);
  const sections = useMemo(() => settingsSections(access), [access]);
  const controlAccess = useMemo(() => controls(access), [access]);
  const settingsPageSections = useMemo(
    () => ({ ...sections, wizard: controlAccess.calibrationWizard, teach: controlAccess.teachShots }),
    [sections, controlAccess.calibrationWizard, controlAccess.teachShots],
  );
  // docs/13 §2: the address of the page has the view (FR-UI-011).
  const [selectedView, setView] = useViewAddress();
  // A role without a settings page sees the Live view (FR-NET-003).
  const view = selectedView === 'settings' && !sections.tab ? 'live' : selectedView;
  // "Open settings" of a readiness item or a banner opens the group that
  // fixes it (FR-SET-013). The hash change also selects the group when the
  // Settings view shows already.
  const openSettings = useCallback(
    (group: SettingsGroup) => {
      setView('settings');
      window.history.replaceState(null, '', `/${window.location.search}${settingsHash(group)}`);
      window.dispatchEvent(new HashChangeEvent('hashchange'));
    },
    [setView],
  );
  const openLive = useCallback(() => setView('live'), [setView]);
  // The target that the user selected in the Settings, or in the New session
  // dialog before "Calibrate"; `null` is the target in use (FR-SET-014).
  const [settingsTarget, setSettingsTarget] = useState<string | null>(null);
  const [historySelection, setHistorySelection] = useState<{ id: string | null; shot: number | null }>({
    id: null,
    shot: null,
  });
  const [error, setError] = useState('');
  const {
    form: newSession,
    creating,
    setCreating,
    targets,
    memory,
    followStation,
    showForm,
  } = useNewSession({
    setError,
    onCreated: (created) => station.current?.accept(created),
  });
  const openNewSession = () => {
    // The dialog is part of the Live view.
    setView('live');
    showForm();
  };
  const [showDeleted, setShowDeleted] = useState(false);
  const [summaryOpen, setSummaryOpen] = useState(false);
  // The latest rejected audio trigger, shown briefly in the live view.
  const [triggerNotice, setTriggerNotice] = useState<RejectedTrigger | null>(null);

  // The page connects once. The handlers always are those of the last render.
  const handlers = useLatest<LiveStationHandlers>({
    onStatus: setStreamStatus,
    onSnapshot: setSnapshot,
    onShots: (shots) => setSnapshot((current) => ({ ...current, shots })),
    onSessionChange: (targetId) => {
      setSettingsTarget(null);
      // Without a last session of this browser, the dialog starts with the
      // target of the station. Later messages keep the choice of the user.
      followStation(targetId);
    },
    onSessionEnd: () => setSummaryOpen(true),
    onMetricsPatch: () => setMetricPatches((count) => count + 1),
    onNote: sessionNotes.receive,
    onSound: soundLog.receive,
    onRejectedTrigger: setTriggerNotice,
    onPerf: setStationPerf,
    onUnavailable: () => setError(t('app.stationUnavailableStartOosst')),
    notify,
  });
  useEffect(() => {
    const live = startLiveStation(handlers, spikeDelayRef.current);
    station.current = live;
    return () => {
      station.current = null;
      live.stop();
    };
  }, [handlers, spikeDelayRef]);
  // Only the Live and Coach views show the live trace. The other views
  // compute it at most once per second, for the status footer (NFR-PERF-005).
  const liveTraceShown = view === 'live' || view === 'coach';
  useEffect(() => station.current?.setVisible(liveTraceShown), [liveTraceShown]);
  // A change of the spike delay connects the stream again with the new value.
  useEffect(() => {
    station.current?.stream.setSpikeDelay(spikeDelay);
  }, [spikeDelay]);

  useEffect(() => {
    if (face) station.current?.setTarget(face);
  }, [face]);

  useEffect(() => {
    station.current?.setControlMs(analysisPreferences.control_ms);
  }, [analysisPreferences.control_ms]);

  // FR-MET-002: the live metrics use the metric settings of the session, as
  // the shot rows do. Without a session they use the station settings.
  const stationSettings = useAppSettings();
  const metricSettings = JSON.stringify(snapshot.metric_settings ?? stationSettings);
  useEffect(() => {
    if (metricSettings !== 'null') station.current?.setMetricSettings(metricSettings);
  }, [metricSettings]);

  // Deleted shots keep their row but leave the target and statistics.
  const activeShots = useMemo(
    () => snapshot.shots.filter((shot) => shot.status !== 'deleted'),
    [snapshot.shots],
  );
  // Excluded shots stay in the list and on the target but leave the statistics (FR-SES-005).
  const countedShots = useMemo(() => statisticsShots(activeShots), [activeShots]);
  // The absolute-ten centre of 10a0 for each shot kind: the session MPI of
  // its kind group (docs/11 §2.2 default).
  const kindCenters = useMemo(
    () => JSON.parse(kind_centers_json(JSON.stringify(countedShots))) as KindCenters,
    [countedShots],
  );
  const nextKind = snapshot.shot_kind ?? 'practice';
  useEffect(() => {
    station.current?.setShots({ shots: activeShots, centers: kindCenters, nextKind });
  }, [activeShots, kindCenters, nextKind]);

  async function command(name: string, args: Record<string, unknown> = {}) {
    setError('');
    try {
      const sessionData = await requestJson<Snapshot>('/api/v1/session/action', {
        method: 'POST',
        body: JSON.stringify({ name, args }),
      });
      station.current?.accept(sessionData);
    } catch (reason) {
      setError(reason instanceof Error ? reason.message : t('app.stationCommandFailed'));
    }
  }

  // Stable callback so the memoised shot table does not re-render per frame.
  const commandRef = useLatest(command);
  const editShot = useMemo(
    () => (name: 'shot.delete' | 'shot.restore', shotId: number) =>
      void commandRef.current(name, { shot_id: shotId }),
    [commandRef],
  );
  const excludeShot = useMemo(
    () => (shot: Shot, excluded: boolean) =>
      void commandRef.current(excluded ? 'shot.exclude' : 'shot.include', {
        shot_id: shot.id ?? shot.number - 1,
      }),
    [commandRef],
  );

  /** Leaves the demo for the camera setup (FR-UI-010). */
  function setUpCamera() {
    if (sessionRuns(snapshot)) void command('session.end');
    openSettings('camera');
  }

  async function recordCameraShot() {
    setError('');
    try {
      const settings = await requestJson<CameraSettingsSnapshot>('/api/v1/settings');
      const cameraId = settings.selected_device_id;
      if (!cameraId) throw new Error(t('app.selectCameraSettingsFirst'));
      if (!settings.calibrations[`${cameraId}|${snapshot.target_id}`]) {
        throw new Error(t('app.lockCameraScaleSettings', { targetName }));
      }
      const sessionData = await requestJson<Snapshot>('/api/v1/session/camera-shot', {
        method: 'POST',
        body: JSON.stringify({}),
      });
      station.current?.accept(sessionData);
    } catch (reason) {
      setError(reason instanceof Error ? reason.message : t('app.cameraShotCaptureFailed'));
    }
  }

  const lastShot = activeShots.at(-1);
  // The station corrects the last shot that counts, not an excluded one.
  // After a target swap, the first shot on the new face starts it again.
  const correctedShot = shotsOnFace(countedShots.slice(-1), snapshot.faces, snapshot.target_id).at(0);
  const metricRevision = lastShot
    ? Math.min(snapshot.now_us ?? snapshot.elapsed_us, lastShot.t_us + 1_500_001)
    : 0;
  const liveShotCount = snapshot.shots.length;
  // Rejected triggers and station errors are toasts (FR-UI-004, A10).
  useEffect(() => {
    if (!triggerNotice) return;
    notify({
      tone: 'warn',
      label: t('app.rejectedShotTrigger'),
      key: 'trigger',
      timeoutMs: 6000,
      text:
        typeof triggerNotice.level === 'number'
          ? t('app.shotTriggerRejectedLevel', {
              level: triggerNotice.level.toFixed(1),
              reason: triggerNotice.reason,
            })
          : t('app.shotTriggerRejected', { reason: triggerNotice.reason }),
    });
  }, [triggerNotice, notify]);
  useEffect(() => {
    if (error && !creating)
      notify({ tone: 'error', label: t('app.stationMessage'), key: 'station-error', text: error });
  }, [error, creating, notify]);
  useEffect(() => {
    if (faceError !== null)
      notify({
        tone: 'error',
        label: t('app.stationMessage'),
        key: 'target-face',
        text: t('app.targetNotLoaded', { message: faceError }),
      });
  }, [faceError, notify]);
  // Tracking quality of the live trace (FR-TRK-005) for simulator sessions.
  useEffect(() => {
    const timer = window.setInterval(() => {
      const trace = station.current?.trace;
      const quality = trace
        ? (JSON.parse(trace.tracking_quality_json(10_000)) as { pct: number } | null)
        : null;
      setTraceTrackingPct(quality?.pct ?? null);
    }, 1000);
    return () => window.clearInterval(timer);
  }, []);
  // Shot placement correction: the corrected position of the last shot.
  // Another last shot (or session): leave the correction.
  const [correctionPoint, setCorrectionPoint] = useStateOf<AimPoint | null>(
    `${snapshot.session_id} ${correctedShot?.number}`,
    null,
  );
  // The station stores the change of a patch first. Patches that follow each
  // other give one read.
  useEffect(() => {
    const timer = window.setTimeout(() => setReadPatches(metricPatches), METRIC_PATCH_DELAY_MS);
    return () => window.clearTimeout(timer);
  }, [metricPatches]);
  const recordedMetrics = useLoad<MetricCollection>(
    snapshot.session_id && liveShotCount
      ? `/api/v1/history/sessions/${encodeURIComponent(snapshot.session_id)}/metrics?control_ms=${analysisPreferences.control_ms}`
      : null,
    {
      subject: snapshot.session_id ?? undefined,
      revision: [
        snapshot.status,
        liveShotCount,
        metricRevision,
        readPatches,
        snapshot.corrections?.length,
      ].join(),
    },
  );
  const liveMetricsError = recordedMetrics.error;
  const liveMetrics = liveMetricsError === null ? recordedMetrics.data : null;
  // Totals come from the core (FR-SCO-005); the UI only formats them.
  const totals = headlineTotals(snapshot.summary);
  const totalTenths = totals?.total_tenths ?? 0;
  const total = { total_tenths: totalTenths, total_int: totals?.total_int ?? 0 };
  const points = scoreMode === 'integer' ? total.total_int : totalTenths / 10;
  const average = totals?.shots ? (points / totals.shots).toFixed(1) : '—';
  const actions = snapshot.actions;
  // Before the first answer there is no name: another name would be wrong.
  const targetName =
    targets.find((item) => item.id === snapshot.target_id)?.name ?? face?.name ?? snapshot.target_id;
  // After a target swap, the target shows only the shots on this face.
  const faceShots = useMemo(
    () => shotsOnFace(activeShots, snapshot.faces, snapshot.target_id),
    [activeShots, snapshot.faces, snapshot.target_id],
  );
  const renderStyled = useCallback<LiveTargetProps['renderStyled']>(
    (settings, at, x, y) =>
      station.current && target ? styledTrace(station.current.trace, target, settings, at, x, y) : null,
    [target],
  );
  const sampleTimes = useCallback(
    () => (station.current ? (JSON.parse(station.current.trace.sample_times_json()) as number[]) : []),
    [],
  );
  const openHistory = useCallback(
    (shot: number | null) => {
      setHistorySelection({ id: snapshot.session_id, shot });
      setView('history');
    },
    [snapshot.session_id, setView],
  );

  const nudgeAvailable =
    Boolean(snapshot.session_id) &&
    !['ended', 'recovered', 'discarded'].includes(snapshot.status) &&
    can('calib.nudge');

  // FR-UI-003: one key listener. App, the target and the nudge pad handle the actions.
  useGlobalShortcuts(bindings, capturingKey, view);
  useShortcutAction((action) => {
    const running = snapshot.status === 'running';
    const live = running || snapshot.status === 'paused';
    if (action === 'help') setHelpOpen((open) => !open);
    else if (action === 'fullscreen')
      toggleFullscreen().catch((reason: unknown) =>
        notify({
          tone: 'warn',
          label: t('shortcuts.fullscreen'),
          key: 'fullscreen',
          text: t('shortcuts.fullscreenError', { message: errorMessage(reason) }),
        }),
      );
    else if (action === 'escape') {
      if (helpOpen) setHelpOpen(false);
      else if (creating) setCreating(false);
      else if (correctionPoint) setCorrectionPoint(null);
      else if (nudgeOpen) setNudgeOpen(false);
      else dispatchShortcut('fit');
    } else if (action === 'distance_mode') setDistanceMode(!distanceMode);
    else if (action === 'score_mode') setScoreMode(scoreMode === 'decimal' ? 'integer' : 'decimal');
    else if (action === 'open_session') setView('history');
    else if (
      action === 'new_session' &&
      can('session.new') &&
      (!snapshot.session_id || snapshot.status === 'ended' || snapshot.status === 'recovered')
    ) {
      openNewSession();
    } else if (action === 'pause_resume') {
      if (running && can('session.pause')) void command('session.pause');
      else if (snapshot.status === 'paused' && can('session.resume')) void command('session.resume');
    } else if (action === 'shot' && running) {
      if (snapshot.input_mode === 'simulator') {
        if (can('sim.shot')) void command('sim.shot');
      } else if (controlAccess.cameraShot) void recordCameraShot();
    } else if (action === 'undo' && actions?.undo && live && can('shot.undo')) void command('shot.undo');
    else if (action === 'next_phase' && actions?.next_phase && can('session.phase.next'))
      void command('session.phase.next');
    else if (action === 'preview' && actions?.preview && can('session.preview'))
      void command('session.preview', { on: !snapshot.preview });
    else if (
      action === 'adjust_last_shot' &&
      correctedShot &&
      snapshot.session_id &&
      can('calib.last_shot')
    ) {
      setView('live');
      setCorrectionPoint({ x_mm: correctedShot.x_mm, y_mm: correctedShot.y_mm });
    } else if (action === 'calibration_panel' && nudgeAvailable) {
      setView('live');
      setNudgeOpen(view !== 'live' || !nudgeOpen);
    }
  });

  // FR-PRO-003: the readiness of the target of the last session, when no session runs.
  const noSession = !sessionRuns(snapshot);
  // After a start of the station there is no last session: the last session
  // of this browser gives the target (FR-SES-012).
  const targetInUse = snapshot.session_id ? snapshot.target_id : (memory?.targetId ?? snapshot.target_id);
  const readiness = useReadiness(noSession && targetInUse ? targetInUse : null);
  const readinessIndicator = topBarIndicator({
    sessionRuns: !noSession,
    inputMode: snapshot.input_mode,
    readiness: readiness.readiness,
    error: Boolean(readiness.error),
  });
  // FR-UI-010: before the first session, a station without a complete camera
  // setup shows the start guide. It tells the next step, so there is no line.
  // A station with simulated devices is ready, and its guide offers the demo.
  const [guideHidden] = useGuideHidden();
  const missing = readiness.readiness ? missingForCamera(readiness.readiness).length : 0;
  const guide =
    !guideHidden &&
    !snapshot.session_id &&
    can('session.new') &&
    controlAccess.calibrationWizard &&
    readiness.readiness !== null &&
    (missing > 0 || readiness.readiness.calibration.simulated)
      ? readiness.readiness
      : null;
  // FR-PRO-003: a failed item gives one Live banner line with one "Open settings".
  const line =
    view === 'live' && (!guide || missing === 0) && readiness.readiness
      ? readinessLine(readiness.readiness, formatBytes)
      : null;
  const banners: Banner[] = withReadinessLine(
    stationBanners({
      doc: status.doc,
      pollError: status.pollError,
      settings: status.settings,
      thresholds: status.thresholds,
      snapshot,
      wasmCoreVersion: status.wasmCoreVersion,
      cameraStalled: status.cameraStalled,
      clockDifferenceMs: status.clockDifferenceMs,
      now_ms: now,
    }),
    line,
  )
    // The Settings view shows the missing scale and the wizard itself (FR-UI-004).
    .filter((banner) => !(hiddenBanners(view) ?? []).includes(banner.id))
    .map((banner) => {
      if (banner.id === READINESS_BANNER_ID)
        return line && sections.tab
          ? { ...banner, action: { label: t('app.openSettings'), onClick: () => openSettings(line.group) } }
          : banner;
      // A tablet in full screen has no reload control of its own.
      if (banner.id === 'version')
        return {
          ...banner,
          action: { label: t('viewError.reload'), onClick: () => window.location.reload() },
        };
      const group = bannerGroup(banner.id);
      return group
        ? { ...banner, action: { label: t('app.openSettings'), onClick: () => openSettings(group) } }
        : banner;
    });

  // The Live view and the Coach view use the same props (FR-COACH-001, A2).
  const targetProps: CoachPanelContext['targetView'] = {
    target,
    shots: faceShots,
    renderStyled,
    sampleTimes,
    sighter: snapshot.shot_kind === 'sighter',
  };
  const shotEdits = acceptsShotEdits(snapshot);
  const shotTableProps: CoachPanelContext['shotTable'] = {
    shots: showDeleted ? snapshot.shots : activeShots,
    onEdit: shotEdits && can('shot.delete') ? editShot : undefined,
    onExclude: shotEdits && can('shot.exclude') ? excludeShot : undefined,
    metrics: liveMetrics,
    running: snapshot.status === 'running',
    mode: scoreMode,
    onReplay: openHistory,
    eliminationPoints: snapshot.elimination_points,
    notes: shotNotes,
  };
  const statsProps: CoachPanelContext['stats'] = {
    shots: countedShots,
    metrics: liveMetrics,
    onShot: (number) => {
      setHistorySelection({ id: snapshot.session_id, shot: number });
      setView('history');
    },
  };
  /** A command of a Coach panel. It fails when the station is not connected. */
  const sendCommand = (name: string, args: Record<string, unknown>) =>
    station.current
      ? station.current.stream.command(name, args)
      : Promise.reject(new Error(t('app.stationNotConnected')));
  const cameraId = status.doc?.camera.selected_device_id ?? null;
  const liveGraphsProps: CoachPanelContext['liveGraphs'] = { controlMs: analysisPreferences.control_ms };
  const sessionControls = (
    <SessionControls
      snapshot={snapshot}
      can={can}
      cameraShot={controlAccess.cameraShot}
      onCommand={(name, args) => void command(name, args)}
      onCameraShot={() => void recordCameraShot()}
      onSummary={() => setSummaryOpen(true)}
    />
  );
  const sessionNotices = (
    <>
      {snapshot.status === 'discarded' && (
        <DiscardToast
          snapshot={snapshot}
          onUndo={can('session.discard.undo') ? () => void command('session.discard.undo') : undefined}
        />
      )}
      {snapshot.target_swap && ['running', 'paused'].includes(snapshot.status) && (
        <TargetSwapDialog
          key={`${snapshot.session_id ?? ''}|${snapshot.target_swap.to}`}
          swap={snapshot.target_swap}
          snapshot={snapshot}
          targetName={
            targets.find((item) => item.id === snapshot.target_swap?.to)?.name ?? snapshot.target_swap.to
          }
          canRelock={can('calib.wizard.start')}
          onConfirm={can('target.confirm') ? () => void command('target.confirm') : undefined}
          onSkip={can('timer.skip') ? () => void command('timer.skip') : undefined}
        />
      )}
      {summaryOpen && snapshot.status === 'ended' && (
        <SessionSummaryDialog
          snapshot={snapshot}
          targets={targets}
          shots={countedShots}
          metrics={liveMetrics}
          onClose={() => setSummaryOpen(false)}
          onDiscard={
            can('session.discard')
              ? () => {
                  if (window.confirm(t('app.deleteSessionPermanentlyYou'))) {
                    setSummaryOpen(false);
                    void command('session.discard', { confirm: true });
                  }
                }
              : undefined
          }
        />
      )}
    </>
  );

  return (
    <main
      className={`app-shell${view === 'live' ? ' live-mode' : ''}${view === 'live' && distanceMode ? ' distance-mode' : ''}`}
    >
      <TopBar
        view={view}
        onView={setView}
        settings={sections.tab}
        streamStatus={streamStatus}
        role={access.role}
        snapshot={snapshot}
        shots={activeShots.length}
        onHelp={() => setHelpOpen(true)}
      >
        <ReadinessIndicator
          key={readinessIndicator.kind}
          indicator={readinessIndicator}
          readiness={readiness.readiness}
          error={readiness.error}
          onOpenSettings={sections.tab ? openSettings : undefined}
        />
      </TopBar>
      <div id={MAIN_CONTENT_ID} className="main-content-start" tabIndex={-1} />
      <BannerStack banners={banners} unknown={hiddenBanners(view)} />

      {view === 'settings' ? (
        // FR-UI-008: the group counts the hidden settings that are not the default.
        <ViewBoundary key="settings">
          <HiddenSettingsGroup>
            <SettingsPage
              sections={settingsPageSections}
              onLive={openLive}
              target={settingsTarget ?? targetInUse}
              onTarget={setSettingsTarget}
            />
          </HiddenSettingsGroup>
        </ViewBoundary>
      ) : view === 'tools' ? (
        <ViewBoundary key="tools">
          <ToolsPage e2eP50Ms={streamStatus?.e2eP50Ms ?? null} e2eP95Ms={streamStatus?.e2eP95Ms ?? null} />
        </ViewBoundary>
      ) : view === 'diagnostics' ? (
        <ViewBoundary key="diagnostics">
          <DiagnosticsPage simulatorControls={can('sim.shot')} bundle={sections.network} />
        </ViewBoundary>
      ) : view === 'history' ? (
        <ViewBoundary key="history">
          <HistoryPage
            // A link of an earlier live session has no effect (FR-REP-001).
            initialSessionId={historySelection.id === snapshot.session_id ? historySelection.id : null}
            initialShotNumber={historySelection.id === snapshot.session_id ? historySelection.shot : null}
            controls={controlAccess}
            canSetKind={can('shot.set_kind')}
            runningSessionId={
              snapshot.status === 'running' || snapshot.status === 'paused' ? snapshot.session_id : null
            }
          />
        </ViewBoundary>
      ) : view === 'coach' ? (
        <ViewBoundary key="coach">
          {sessionNotices}
          <CoachView
            context={{
              snapshot,
              clock: sessionClock(snapshot.elapsed_us),
              target,
              countedShots,
              targetView: targetProps,
              shotTable: shotTableProps,
              stats: statsProps,
              liveGraphs: liveGraphsProps,
              camera: {
                deviceId: cameraId,
                fps: perfWindow(stationPerf, now)?.capture_fps ?? null,
                frameSize: cameraId ? frameSizeOf(status.settings, cameraId, snapshot.target_id) : null,
              },
              showDeleted,
              onShowDeleted: setShowDeleted,
              sessionControls,
              notes: sessionNotes.notes,
              notesError: sessionNotes.error,
              noteAccess: {
                add: can('annotation.add'),
                edit: can('annotation.edit'),
                delete: can('annotation.delete'),
              },
              onNoteCommand: sendCommand,
              soundEvents: soundLog.log.events,
              soundSnippets: {
                capped: snapshot.snippets_capped ?? 0,
                dropped: snapshot.snippets_dropped ?? 0,
              },
              soundAccess: {
                promote: can('shot.promote'),
                reject: can('shot.delete'),
                restore: can('shot.restore'),
              },
              onSoundCommand: sendCommand,
              shotAccess: {
                delete: can('shot.delete'),
                restore: can('shot.restore'),
                setKind: can('shot.set_kind'),
              },
              onShotCommand: sendCommand,
              // The nudge and the last-shot correction use the REST routes of the
              // Live view. These routes have the role class of their commands.
              calibrationAccess: {
                nudge: can('calib.nudge'),
                lastShot: can('calib.last_shot'),
                mpiZero: can('calib.mpi_zero'),
              },
              onCalibrationCommand: sendCommand,
              onSnapshot: (next) => station.current?.accept(next),
              // `POST /api/v1/audio/what-if` and `PATCH /api/v1/settings/app` are
              // `coach` routes, like `audio.set` (docs/17 §2).
              whatIfAccess: can('audio.set'),
              // The New session dialog is part of the Live view.
              onNewSession:
                can('session.new') &&
                (!snapshot.session_id || snapshot.status === 'ended' || snapshot.status === 'recovered')
                  ? openNewSession
                  : undefined,
            }}
          />
        </ViewBoundary>
      ) : (
        <ViewBoundary key="live">
          <section className="session-bar">
            <div className="session-identity">
              <h1>{snapshot.session_id ? snapshot.title : t('app.readyWhenYou')}</h1>
              <div className="session-meta">
                <span>
                  <CircleDot size={13} /> {targetName}
                </span>
                <span className={`status-dot status-${snapshot.status}`}>
                  {statusText(snapshot.status).toUpperCase()}
                </span>
                {snapshot.preset_name && <span data-testid="preset-name">{snapshot.preset_name}</span>}
                <TimerBar />
                <SignalOutput
                  choice={signalChoice}
                  onChoice={setSignalChoice}
                  active={
                    Boolean(snapshot.session_id) && ['created', 'running', 'paused'].includes(snapshot.status)
                  }
                />
                {snapshot.preview && sessionRuns(snapshot) && (
                  <span className="mode-flag">{t('app.preview')}</span>
                )}
                {snapshot.shot_kind === 'sighter' && <span className="mode-flag">{t('app.sighters')}</span>}
              </div>
            </div>
            <dl className="session-summary" aria-label={t('app.sessionSummary')}>
              <div>
                <dt>{t('app.time')}</dt>
                <dd className="summary-clock">{sessionClock(snapshot.elapsed_us)}</dd>
              </div>
              <div>
                <dt>{t('app.shots')}</dt>
                <dd data-testid="summary-shots">{totals?.shots ?? 0}</dd>
              </div>
              <div>
                <dt>{t('app.total')}</dt>
                <dd data-testid="summary-total" data-total-tenths={totalTenths}>
                  {formatTotal(total, scoreMode)}
                  <small> / {formatTotal(total, scoreMode === 'integer' ? 'decimal' : 'integer')}</small>
                </dd>
              </div>
              <div>
                <dt>{t('app.average')}</dt>
                <dd className="summary-average">{average}</dd>
              </div>
            </dl>
            <div className="session-actions" data-more={moreActions}>
              {/* A phone shows only the main controls until the user opens the others. */}
              <button
                className="button button-secondary icon-button more-actions"
                aria-label={t('app.moreControls')}
                aria-expanded={moreActions}
                title={t('app.moreControls')}
                onClick={() => setMoreActions(!moreActions)}
              >
                <Ellipsis size={17} />
              </button>
              {can('session.new') &&
              (!snapshot.session_id || snapshot.status === 'ended' || snapshot.status === 'recovered') ? (
                <button className="button button-primary" onClick={openNewSession}>
                  <Plus size={16} /> {t('app.newSession')}
                </button>
              ) : null}
              {shotEdits && correctedShot && !correctionPoint && can('calib.last_shot') && (
                <button
                  className="button button-secondary secondary-action"
                  title={t('app.moveLastShotWhere')}
                  onClick={() => setCorrectionPoint({ x_mm: correctedShot.x_mm, y_mm: correctedShot.y_mm })}
                >
                  <MousePointerClick size={16} /> {t('app.adjustLastShot')}
                </button>
              )}
              {nudgeAvailable && (
                <button
                  className={
                    nudgeOpen
                      ? 'button button-secondary icon-button secondary-action active'
                      : 'button button-secondary icon-button secondary-action'
                  }
                  aria-label={t('app.calibrationNudgePad')}
                  aria-pressed={nudgeOpen}
                  title={t('app.nudgeZeroK')}
                  onClick={() => setNudgeOpen(!nudgeOpen)}
                >
                  <Move size={16} />
                </button>
              )}
              <button
                className={
                  distanceMode
                    ? 'button button-secondary icon-button secondary-action active'
                    : 'button button-secondary icon-button secondary-action'
                }
                aria-label={t('app.distanceMode')}
                data-setting-key="display.distance_mode"
                aria-pressed={distanceMode}
                title={t('app.distanceModeLargePrint')}
                onClick={() => setDistanceMode(!distanceMode)}
              >
                <Monitor size={16} />
              </button>
              <ScoreModeSwitch />
              {sessionControls}
            </div>
          </section>

          {sessionNotices}
          {guide && (
            <StartGuide
              readiness={guide}
              targetId={snapshot.target_id}
              onSnapshot={(next) => station.current?.accept(next)}
              onOpenSettings={openSettings}
            />
          )}
          <section className="live-grid">
            <div className="target-panel">
              <DemoNotice
                sessionId={snapshot.session_id}
                running={!noSession}
                onSetup={controlAccess.calibrationWizard ? setUpCamera : undefined}
              />
              {nudgeOpen && nudgeAvailable && (
                <NudgePad
                  snapshot={snapshot}
                  onClose={() => setNudgeOpen(false)}
                  onApplied={(next) => station.current?.accept(next)}
                />
              )}
              {correctionPoint && correctedShot && target && (
                <ShotCorrection
                  target={target}
                  shots={countedShots}
                  inputMode={snapshot.input_mode}
                  point={correctionPoint}
                  onPoint={setCorrectionPoint}
                  onCancel={() => setCorrectionPoint(null)}
                  onApplied={(next) => {
                    setCorrectionPoint(null);
                    station.current?.accept(next);
                  }}
                />
              )}
              {/* An error here keeps the session controls (NFR-REL-007). The series and shot
                  choices belong to one session, so the key is the session. */}
              <ViewBoundary key={snapshot.session_id ?? ''}>
                <LiveTargetView
                  correction={
                    correctionPoint && correctedShot
                      ? {
                          shotNumber: correctedShot.number,
                          point: correctionPoint,
                          onPoint: setCorrectionPoint,
                        }
                      : null
                  }
                  {...targetProps}
                />
              </ViewBoundary>
            </div>

            <aside className="live-side">
              {distanceMode ? (
                <DistancePanel shots={activeShots} mode={scoreMode} elapsedUs={snapshot.elapsed_us} />
              ) : (
                <>
                  <ShotSummary
                    shots={activeShots}
                    metrics={liveMetrics}
                    mode={scoreMode}
                    eliminationPoints={snapshot.elimination_points}
                  />
                  <LivePanel
                    controlMs={analysisPreferences.control_ms}
                    onControlMs={(control_ms) => setAnalysisPreferences({ control_ms })}
                    lastShot={lastShot}
                  />
                  {showSensors && (
                    <ViewBoundary>
                      <SensorValues />
                    </ViewBoundary>
                  )}
                  <ViewBoundary>
                    <LiveGraphs {...liveGraphsProps} />
                  </ViewBoundary>
                  <section className="shots-section">
                    <div
                      className="side-tabs"
                      role="tablist"
                      aria-label={t('app.sessionPanels')}
                      onKeyDown={tabListKeyDown}
                    >
                      <button
                        role="tab"
                        aria-selected={sideTab === 'shots'}
                        className={sideTab === 'shots' ? 'side-tab active' : 'side-tab'}
                        onClick={() => setSideTab('shots')}
                      >
                        {t('app.shots')} <span>{activeShots.length}</span>
                      </button>
                      <button
                        role="tab"
                        aria-selected={sideTab === 'stats'}
                        className={sideTab === 'stats' ? 'side-tab active' : 'side-tab'}
                        onClick={() => setSideTab('stats')}
                      >
                        {t('app.statistics')}
                      </button>
                      <button
                        role="tab"
                        aria-selected={sideTab === 'graphs'}
                        className={sideTab === 'graphs' ? 'side-tab active' : 'side-tab'}
                        onClick={() => setSideTab('graphs')}
                      >
                        {t('app.sessionGraphs')}
                      </button>
                    </div>
                    {liveMetricsError && (
                      <div className="calibration-warning" role="status">
                        {t('app.metricsUnavailable', { liveMetricsError })}
                      </div>
                    )}
                    <ViewBoundary key={sideTab}>
                      <div className="side-tab-body">
                        {sideTab === 'shots' ? (
                          <>
                            <label className="show-deleted">
                              <input
                                type="checkbox"
                                checked={showDeleted}
                                onChange={(event) => setShowDeleted(event.target.checked)}
                              />{' '}
                              {t('app.showDeleted')}
                            </label>
                            <HoleDetection view={snapshot.hole_detection} shots={snapshot.shots} />
                            <RejectedShots
                              events={soundLog.log.events}
                              onPromote={
                                can('shot.promote')
                                  ? (id) => void command('shot.promote', { sound_event_id: id })
                                  : undefined
                              }
                              onRestore={
                                shotEdits && can('shot.restore')
                                  ? (shotId) => editShot('shot.restore', shotId)
                                  : undefined
                              }
                            />
                            <ShotTable {...shotTableProps} />
                          </>
                        ) : sideTab === 'stats' ? (
                          <SessionStats {...statsProps} />
                        ) : (
                          <>
                            <AnalysisOptions />
                            <AnalysisGraphs shots={countedShots} />
                          </>
                        )}
                      </div>
                    </ViewBoundary>
                  </section>
                </>
              )}
            </aside>
          </section>

          {creating && (
            <NewSessionDialog
              form={newSession}
              error={error}
              onClose={() => setCreating(false)}
              onOpenSettings={
                sections.tab
                  ? (group) => {
                      setCreating(false);
                      setSettingsTarget(newSession.selectedTarget);
                      openSettings(group);
                    }
                  : undefined
              }
            />
          )}
        </ViewBoundary>
      )}
      <StatusFooter
        connected={connected}
        streamStatus={streamStatus}
        snapshot={snapshot}
        status={status}
        traceTrackingPct={traceTrackingPct}
        perf={stationPerf}
      />
      {helpOpen && (
        <ShortcutHelp
          bindings={bindings}
          onBind={bind}
          onReset={resetShortcuts}
          onClose={() => setHelpOpen(false)}
          onCapture={setCapturingKey}
        />
      )}
    </main>
  );
}
