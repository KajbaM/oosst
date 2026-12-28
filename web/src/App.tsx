import { memo, useCallback, useEffect, useMemo, useRef, useState } from 'react';
import { LiveTrace, kind_centers_json } from '../pkg/oosst_wasm';
import {
  Activity,
  CircleDot,
  Crosshair,
  Ellipsis,
  History,
  Keyboard,
  LayoutGrid,
  Monitor,
  MousePointerClick,
  Move,
  Plus,
  Settings2,
  Wifi,
  Wrench,
  WifiOff,
  X,
} from 'lucide-react';
import { accessOf, allows, controls, settingsSections } from './access';
import LanguageSelect from './LanguageSelect';
import ReadinessIndicator from './ReadinessIndicator';
import {
  READINESS_BANNER_ID,
  readinessLine,
  sessionRuns,
  topBarIndicator,
  withReadinessLine,
} from './readiness';
import { useReadiness } from './readinessPoll';
import { errorMessage, requestJson } from './api';
import { useAppSetting, useAppSettings } from './appSettings';
import { dialogPreset } from './newSessionPreset';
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
import ThemeSelect from './ThemeSelect';
import HelpLink from './HelpLink';
import HoleDetection from './HoleDetection';
import LiveGraphs from './LiveGraphs';
import LivePanel from './LivePanel';
import { pushAim, retractAim } from './liveAim';
import { showInView } from './showInView';
import { t } from './i18n';
import { DialogFocus, MAIN_CONTENT_ID, tabListKeyDown } from './keyboard';
import { announcePairingEvent, isPairingEvent, pairingToast } from './pairing';
import { defaultAt } from './settingsSchema';
import { isNoteEvent, notesByShot, useSessionNotes } from './notes';
import { LiveShots } from './liveShots';
import { StationStream, laneLabel, stationSocketUrl } from './stream';
import type { StreamStatus } from './stream';
import SessionInputSource, { missingForCamera, type InputMode } from './SessionInputSource';
import StartGuide, { DemoNotice, useGuideHidden } from './StartGuide';
import SessionMoreDetails from './SessionMoreDetails';
import { rememberedPreset, useSessionMemory } from './sessionMemory';
import { emptySetup, setupRequest, type SessionSetup } from './SessionSetupFields';
import SessionStats from './SessionStats';
import SessionControls from './SessionControls';
import CoachView from './coach/CoachView';
import { frameSizeOf } from './previewOrientation';
import type { CoachPanelContext } from './coach/panels';
import { useSoundLog } from './soundLog';
import ShotCorrection from './ShotCorrection';
import { DiscardToast, RejectedShots, SessionSummaryDialog, headlineTotals } from './SessionRuntime';
import LiveTargetView, { type LiveTargetProps } from './LiveTargetView';
import { liveView } from './liveView';
import { styledTrace } from './traceSegments';
import { emptyMetaText, metaRequest, type SessionMetaText } from './sessionMeta';
import TimerBar from './TimerBar';
import TargetSwapDialog from './TargetSwapDialog';
import SignalOutput, { useSignalChoice } from './SignalOutput';
import { signalOutput } from './cueOutput';
import { liveTimer } from './timerCountdown';
import { liveSensors } from './sensors/liveSensors';
import SensorValues from './sensors/SensorValues';
import { SENSOR_VALUES_VIEW } from './sensors/sensorView';
import { createTraceRefresh, type TraceRefresh } from './traceRefresh';
import type {
  AimPoint,
  CameraSettingsSnapshot,
  LiveMetrics,
  PresetSummary,
  Snapshot,
  Shot,
  ShotKind,
  Target,
  TimerView,
  TraceState,
  TraceSettingsConfig,
  WireEvent,
} from './types';

/** The live 10a0 centre in mm of each shot kind (`kind_centers_json`). */
type KindCenters = Partial<Record<ShotKind, [number, number]>>;
import { withProjectile } from './targetFace';
import { useLatest } from './useLatest';
import { useNow } from './useNow';
import { useLoad } from './useLoad';
import { useStateOf } from './useStateOf';

// The refresh interval of the live trace in a view that does not show it
// (only the status footer reads it there, NFR-PERF-005).
const HIDDEN_TRACE_REFRESH_MS = 1000;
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

function isSnapshot(value: unknown): value is Snapshot {
  return typeof value === 'object' && value !== null && 'status' in value && 'shots' in value;
}

function isTimerView(value: unknown): value is TimerView {
  return typeof value === 'object' && value !== null && 'timer_running' in value && 'remaining_us' in value;
}

function isRecord(value: unknown): value is Record<string, unknown> {
  return typeof value === 'object' && value !== null;
}

function isShot(value: unknown): value is Shot {
  return typeof value === 'object' && value !== null && 'score_tenths' in value;
}

function clock(elapsedUs: number): string {
  const totalSeconds = Math.floor(elapsedUs / 1_000_000);
  return `${String(Math.floor(totalSeconds / 60)).padStart(2, '0')}:${String(totalSeconds % 60).padStart(2, '0')}`;
}

export default function App() {
  const [analysisPreferences, setAnalysisPreferences] = useAnalysisPreferences();
  const notify = useNotify();
  const notifyRef = useLatest(notify);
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
  const sessionStatusRef = useLatest(snapshot.status);
  const [targets, setTargets] = useState<{ id: string; name: string }[]>([]);
  const [face, setFace] = useState<Target | null>(null);
  // FR-SCO-006: the shots, the correction and the trace colours use the
  // effective projectile of the session.
  const target = useMemo(() => withProjectile(face, snapshot.projectile_mm), [face, snapshot.projectile_mm]);
  const [sideTab, setSideTab] = useState<'shots' | 'stats' | 'graphs'>('shots');
  const traceRef = useRef<LiveTrace | null>(null);
  const refreshRef = useRef<() => void>(() => {});
  const shotsRef = useRef<Shot[]>([]);
  const centersRef = useRef<KindCenters>({});
  const nextKindRef = useRef<ShotKind>('practice');
  const snapshotHandler = useRef<((snapshot: Snapshot) => void) | null>(null);
  const [streamStatus, setStreamStatus] = useState<StreamStatus | null>(null);
  const streamRef = useRef<StationStream | null>(null);
  // FR-COACH-005: the notes of the session. A new connection reads them again.
  const sessionNotes = useSessionNotes(
    snapshot.session_id,
    streamStatus?.state === 'connected' ? streamStatus.reconnects : -1,
  );
  const receiveNote = useLatest(sessionNotes.receive);
  const shotNotes = useMemo(() => notesByShot(sessionNotes.notes), [sessionNotes.notes]);
  // FR-COACH-006: the sound event log merges the state and the sound messages.
  const soundLog = useSoundLog(
    snapshot.session_id,
    streamStatus?.state === 'connected' ? streamStatus.reconnects : -1,
  );
  const receiveSound = useLatest(soundLog.receive);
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
  // Only the Live and Coach views show the live trace. The other views
  // compute it at most once per second, for the status footer (NFR-PERF-005).
  const liveTraceShown = view === 'live' || view === 'coach';
  const liveTraceShownRef = useRef(liveTraceShown);
  const traceRefreshRef = useRef<TraceRefresh | null>(null);
  useEffect(() => {
    liveTraceShownRef.current = liveTraceShown;
    traceRefreshRef.current?.setVisible(liveTraceShown);
  }, [liveTraceShown]);
  const [historySelection, setHistorySelection] = useState<{ id: string | null; shot: number | null }>({
    id: null,
    shot: null,
  });
  const [creating, setCreating] = useState(false);
  // The dialog is part of the Live view. Each new session starts with the
  // camera, also after a session with the simulator (FR-SES-001).
  const openNewSession = () => {
    setView('live');
    setError('');
    setInputMode('camera');
    setCreating(true);
  };
  const newSessionRef = useRef<HTMLFormElement | null>(null);
  const [presets, setPresets] = useState<PresetSummary[]>([]);
  // The choice of the user in the dialog; `null` uses the station setting.
  const [chosenPreset, setChosenPreset] = useState<string | null>(null);
  // The dialog starts with the choices of the last session (FR-SES-012).
  const [memory, setMemory] = useSessionMemory();
  const defaultPreset = useAppSetting<string>('session.default_preset');
  const presetId = dialogPreset(
    chosenPreset ?? rememberedPreset(memory, defaultPreset),
    defaultPreset,
    presets,
  );
  // Read the presets again when the New session dialog opens: Settings →
  // Presets can add or delete a custom preset (FR-MOD-005).
  useEffect(() => {
    if (!creating) return;
    let active = true;
    requestJson<PresetSummary[]>('/api/v1/presets')
      .then((items) => {
        if (!active) return;
        setPresets(items);
      })
      // The list of the last read stays; the station checks the id at session.new.
      .catch(() => undefined);
    // Settings → Targets can add or delete a custom target (FR-SCO-008).
    requestJson<{ id: string; name: string }[]>('/api/v1/targets')
      .then((items) => {
        if (!active) return;
        setTargets(items);
        // The target of the last session can be a deleted custom target.
        setSelectedTarget((id) => (items.some((item) => item.id === id) ? id : defaultSnapshot.target_id));
      })
      .catch(() => undefined);
    return () => {
      active = false;
    };
  }, [creating]);
  const [setup, setSetup] = useState<SessionSetup>({
    ...emptySetup,
    shooterId: memory?.shooterId ?? '',
    disciplineId: memory?.disciplineId ?? '',
  });
  const [showDeleted, setShowDeleted] = useState(false);
  const [summaryOpen, setSummaryOpen] = useState(false);
  const [title, setTitle] = useState(memory?.title ?? t('app.practiceSession'));
  const [metaText, setMetaText] = useState<SessionMetaText>(emptyMetaText);
  const [inputMode, setInputMode] = useState<InputMode>('camera');
  const [selectedTarget, setSelectedTarget] = useState(memory?.targetId ?? defaultSnapshot.target_id);
  const memoryRef = useRef(memory);
  useEffect(() => {
    memoryRef.current = memory;
  }, [memory]);
  const [error, setError] = useState('');
  // Each failed "Create session" scrolls to its error, also when the same
  // error is still there. An error of the stream does not scroll the form.
  const [createFailures, setCreateFailures] = useState(0);
  const createErrorRef = useRef<HTMLDivElement>(null);
  useEffect(() => {
    if (createFailures > 0) showInView(createErrorRef.current);
  }, [createFailures]);
  // The latest rejected audio trigger, shown briefly in the live view.
  const [triggerNotice, setTriggerNotice] = useState<{ reason: string; level?: number; id: number } | null>(
    null,
  );

  useEffect(() => {
    let active = true;
    const liveTrace = new LiveTrace();
    traceRef.current = liveTrace;
    const computeView = () => {
      if (!active) return;
      const render = JSON.parse(liveTrace.state_json()) as TraceState;
      const shot =
        render.shot_t_us === null
          ? undefined
          : shotsRef.current.find((candidate) => candidate.t_us === render.shot_t_us);
      const [centerX, centerY] = centersRef.current[shot?.kind ?? nextKindRef.current] ?? [0, 0];
      const live = JSON.parse(
        liveTrace.live_metrics_json(centerX, centerY, shot?.x_mm ?? Number.NaN, shot?.y_mm ?? Number.NaN),
      ) as LiveMetrics | null;
      liveView.set({ trace: render, live, graph: liveTrace.live_graph() });
    };
    // Coalesce refreshes to one per animation frame (aim events can arrive
    // faster than the display refresh), or to one per second in a view
    // without the live trace.
    const traceRefresh = createTraceRefresh({
      compute: computeView,
      visible: liveTraceShownRef.current,
      backgroundMs: HIDDEN_TRACE_REFRESH_MS,
    });
    traceRefreshRef.current = traceRefresh;
    const refreshTrace = () => traceRefresh.request();
    refreshRef.current = refreshTrace;
    let sessionId: string | null | undefined;
    let targetId: string | undefined;
    let status: Snapshot['status'] | undefined;
    let lastShotNumber = 0;
    let receivedTraceSettings = false;
    const acceptTraceSettings = (settings: TraceSettingsConfig, at = 0) => {
      liveTrace.advance(at);
      liveTrace.set_outside_hold_ms(settings.outside_hold_ms);
      refreshTrace();
    };
    // FR-NET-010: `state` has only the last shots; this keeps the full list.
    const liveShots = new LiveShots({
      load: () => requestJson<Snapshot>('/api/v1/session'),
      loaded: (loaded) => {
        if (active) acceptSnapshot(loaded);
      },
    });
    // Each event gives its own toast, also with the same text (FR-UI-004, A10).
    const announceStationError = (text: string) =>
      notifyRef.current({ tone: 'error', label: t('app.stationMessage'), key: 'station-error', text });
    const showLiveShots = () => setSnapshot((current) => ({ ...current, shots: liveShots.shots }));
    const acceptSnapshot = (received: Snapshot) => {
      const next: Snapshot = { ...received, shots: liveShots.accept(received) };
      if (next.session_id !== sessionId || next.target_id !== targetId) {
        liveTrace.reset();
        lastShotNumber = 0;
        setSettingsTarget(null);
        // Without a last session of this browser, the dialog starts with the
        // target of the station. Later messages keep the choice of the user.
        if (!memoryRef.current) setSelectedTarget(next.target_id);
      } else if (status === 'running' && (next.status === 'paused' || next.status === 'ended')) {
        liveTrace.end_episode();
      }
      // FR-SES-004: show the summary when this session ends.
      if (
        next.session_id === sessionId &&
        (status === 'running' || status === 'paused') &&
        next.status === 'ended'
      )
        setSummaryOpen(true);
      // The cues of the former session have another session clock (FR-MOD-004).
      if (sessionId && next.session_id !== sessionId) signalOutput.sessionChanged();
      sessionId = next.session_id;
      targetId = next.target_id;
      status = next.status;
      // Trace samples use the session clock (pauses included).
      liveTrace.advance(next.now_us ?? next.elapsed_us);
      for (const shot of next.shots) {
        if (shot.number > lastShotNumber) liveTrace.observe_shot(shot.t_us);
        lastShotNumber = Math.max(lastShotNumber, shot.number);
      }
      setSnapshot(next);
      receiveSound.current({ snapshot: next });
      liveTimer.set(next.timer);
      refreshTrace();
    };
    snapshotHandler.current = acceptSnapshot;
    refreshTrace();
    void Promise.all([
      requestJson<Snapshot>('/api/v1/session'),
      requestJson<{ id: string; name: string }[]>('/api/v1/targets'),
      requestJson<CameraSettingsSnapshot>('/api/v1/settings'),
      requestJson<TraceSettingsConfig>('/api/v1/settings/trace'),
      requestJson<PresetSummary[]>('/api/v1/presets'),
    ])
      .then(([sessionData, targetData, , traceSettings, presetData]) => {
        if (!active) return;
        setPresets(presetData);
        if (sessionId === undefined) acceptSnapshot(sessionData);
        setTargets(targetData);
        if (!receivedTraceSettings) acceptTraceSettings(traceSettings);
      })
      .catch(() => setError(t('app.stationUnavailableStartOosst')));

    // oosst.v1 client (FR-NET-002, FR-NET-005): handshake, resume after a
    // reconnect, explicit gaps, clock sync and 1 Hz client.perf.
    const stream = new StationStream({
      url: stationSocketUrl(),
      sensors: liveSensors,
      spikeDelay: spikeDelayRef.current,
      onStatus: setStreamStatus,
      // FR-MOD-004: a new clock sample can move the time of a scheduled cue.
      onClock: () => signalOutput.clockChanged(),
      onEvent: (event: WireEvent) => {
        if (!active) return;
        if (event.type === 'aim.retract') {
          // FR-DET-009: the station marked a provisional sample as a spike. Remove it.
          if (retractAim(liveTrace, event)) refreshTrace();
        } else if (event.type === 'aim') {
          // FR-DET-010: the flags mark an interpolated join (dashed).
          if (pushAim(liveTrace, event)) refreshTrace();
        } else if (event.type === 'state' && isSnapshot(event.data)) {
          acceptSnapshot(event.data);
        } else if (event.type === 'timer' && isTimerView(event.data)) {
          // FR-LIVE-005: the core timer view, 4 times per second. Only the
          // timer bar reads it, so the live view does not render again.
          liveTimer.set(event.data);
        } else if (isNoteEvent(event)) {
          // FR-COACH-005: a note was created, edited or deleted.
          receiveNote.current(event);
        } else if (event.type === 'sound' || event.type === 'sound.updated') {
          // FR-SHOT-010: a decision with its envelope, or a later change of it.
          receiveSound.current({ message: event.data });
        } else if (event.type === 'signal.cue') {
          // FR-MOD-004: schedule the cue at its time on the client clock.
          signalOutput.receive(event.data);
        } else if (event.type === 'shot.updated' || event.type === 'shot.metrics_patch') {
          // Edits, renumbering, follow-through and MPI metrics (FR-NET-010).
          if (liveShots.applyShotMessage(event.type, event.data)) showLiveShots();
          if (event.type === 'shot.metrics_patch') setMetricPatches((count) => count + 1);
        } else if ((event.type === 'shot.created' || event.type === 'shot') && isShot(event.data)) {
          const shot = event.data;
          // FR-TRK-006: in a rapid-fire window the trace takes the next shot.
          const until = (event.data as { more_shots_until_us?: number }).more_shots_until_us;
          liveTrace.observe_shot_in_window(event.t_us ?? shot.t_us, until ?? Number.NaN);
          lastShotNumber = Math.max(lastShotNumber, shot.number);
          refreshTrace();
          if (liveShots.applyShotMessage(event.type, event.data)) showLiveShots();
        } else if (event.type === 'trace_settings' && typeof event.data === 'object' && event.data !== null) {
          receivedTraceSettings = true;
          acceptTraceSettings(event.data as TraceSettingsConfig, event.t_us ?? 0);
        } else if (event.type === 'correction' && typeof event.data === 'object' && event.data !== null) {
          // FR-CAL-014: the station moved stored samples in scope; move ours too.
          const plan = event.data as { dx_mm: number; dy_mm: number; from_us: number | null };
          liveTrace.translate_from(plan.dx_mm, plan.dy_mm, plan.from_us ?? Number.NaN);
          refreshTrace();
        } else if (event.type === 'trigger' && typeof event.data === 'object' && event.data !== null) {
          const decision = event.data as {
            accepted: boolean;
            reason: string;
            reason_code?: string | null;
            level_dbfs?: number;
          };
          // Without a session, no sound can be a shot, and the microphone
          // settings still show the sound (A10). A session that waits for
          // Start has the same reason code: there the user can miss a shot.
          const waitsForStart = sessionStatusRef.current === 'created';
          if (!decision.accepted && (decision.reason_code !== 'no_session' || waitsForStart))
            setTriggerNotice({
              reason: decision.reason,
              level: decision.level_dbfs,
              id: event.seq ?? Date.now(),
            });
        } else if (event.type === 'perf' && typeof event.data === 'object' && event.data !== null) {
          // FR-NET-005: the station perf channel feeds the footer (1 Hz).
          setStationPerf({ ...(event.data as Omit<StationPerf, 'received_ms'>), received_ms: Date.now() });
        } else if (event.type === 'tracking_lost') {
          liveTrace.observe_absence(event.t_us ?? 0);
          refreshTrace();
        } else if (isPairingEvent(event.type)) {
          // FR-UI-004: only owner connections receive pairing events (docs/17 §4.8).
          const pairing = { type: event.type, data: isRecord(event.data) ? event.data : {} };
          announcePairingEvent(pairing);
          notifyRef.current(pairingToast(pairing, event.seq));
        } else if (event.type === 'error') {
          announceStationError((event.data as { message?: string })?.message ?? t('app.stationError'));
        } else if (event.type === 'gap') {
          // A missed `shot` or `state` message: load the shot list again.
          liveShots.gap(event.ch);
          liveTrace.break_path();
          refreshTrace();
          announceStationError(t('app.liveStreamGapWas'));
        }
      },
    });
    signalOutput.attach(stream);
    streamRef.current = stream;
    stream.start();
    return () => {
      active = false;
      streamRef.current = null;
      signalOutput.attach(null);
      traceRefresh.dispose();
      traceRefreshRef.current = null;
      stream.stop();
      traceRef.current = null;
      snapshotHandler.current = null;
      liveView.set(null);
      liveTrace.free();
    };
  }, [notifyRef, receiveNote, receiveSound, sessionStatusRef, spikeDelayRef]);

  // A change of the spike delay connects the stream again with the new value.
  useEffect(() => {
    streamRef.current?.setSpikeDelay(spikeDelay);
  }, [spikeDelay]);

  useEffect(() => {
    let active = true;
    void requestJson<Target>(`/api/v1/targets/${snapshot.target_id}`)
      .then((data) => {
        if (active) {
          setFace(data);
          traceRef.current?.configure_target_json(JSON.stringify(data));
          refreshRef.current();
        }
      })
      .catch(() => {
        if (active) setFace(null);
      });
    return () => {
      active = false;
    };
    // The user can edit a custom target between two sessions: each session
    // reads its face again.
  }, [snapshot.session_id, snapshot.target_id]);

  useEffect(() => {
    try {
      traceRef.current?.set_control_ms(analysisPreferences.control_ms);
    } catch {
      // Stored preferences are validated against the same schema range.
    }
    refreshRef.current();
  }, [analysisPreferences.control_ms]);

  // FR-MET-002: the live metrics use the metric settings of the session, as
  // the shot rows do. Without a session they use the station settings.
  const stationSettings = useAppSettings();
  const metricSettings = JSON.stringify(snapshot.metric_settings ?? stationSettings);
  useEffect(() => {
    if (metricSettings === 'null') return;
    traceRef.current?.set_metric_settings_json(metricSettings);
    refreshRef.current();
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
    shotsRef.current = activeShots;
    centersRef.current = kindCenters;
    nextKindRef.current = nextKind;
    refreshRef.current();
  }, [activeShots, kindCenters, nextKind]);

  async function createSession(event: React.FormEvent<HTMLFormElement>) {
    event.preventDefault();
    setError('');
    try {
      const meta = metaRequest(metaText);
      if (!meta) throw new Error(t('session.conditionsError'));
      const sessionData = await requestJson<Snapshot>('/api/v1/session', {
        method: 'POST',
        body: JSON.stringify({
          title,
          target_id: selectedTarget,
          input_mode: inputMode,
          preset: presetId,
          ...setupRequest(setup),
          ...meta,
        }),
      });
      snapshotHandler.current?.(sessionData);
      setCreating(false);
      setMemory({
        title,
        targetId: selectedTarget,
        presetId,
        defaultPreset,
        shooterId: setup.shooterId,
        disciplineId: setup.disciplineId,
      });
      setChosenPreset(null);
      // The notes, tags and conditions belong to one session (FR-SES-008).
      setMetaText(emptyMetaText);
    } catch (reason) {
      setError(reason instanceof Error ? reason.message : t('app.couldNotCreateSession'));
      setCreateFailures((count) => count + 1);
    }
  }

  async function command(name: string, args: Record<string, unknown> = {}) {
    setError('');
    try {
      const sessionData = await requestJson<Snapshot>('/api/v1/session/action', {
        method: 'POST',
        body: JSON.stringify({ name, args }),
      });
      snapshotHandler.current?.(sessionData);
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
      snapshotHandler.current?.(sessionData);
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
  // Tracking quality of the live trace (FR-TRK-005) for simulator sessions.
  useEffect(() => {
    const timer = window.setInterval(() => {
      const quality = traceRef.current
        ? (JSON.parse(traceRef.current.tracking_quality_json(10_000)) as { pct: number } | null)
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
  const targetName =
    targets.find((item) => item.id === snapshot.target_id)?.name ?? t('app.defaultTargetName');
  // After a target swap, the target shows only the shots on this face.
  const faceShots = useMemo(
    () => shotsOnFace(activeShots, snapshot.faces, snapshot.target_id),
    [activeShots, snapshot.faces, snapshot.target_id],
  );
  const renderStyled = useCallback<LiveTargetProps['renderStyled']>(
    (settings, at, x, y) =>
      traceRef.current && target ? styledTrace(traceRef.current, target, settings, at, x, y) : null,
    [target],
  );
  const sampleTimes = useCallback(
    () => (traceRef.current ? (JSON.parse(traceRef.current.sample_times_json()) as number[]) : []),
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
    Boolean(snapshot.session_id) && !['ended', 'recovered'].includes(snapshot.status) && can('calib.nudge');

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
    else if (action === 'preview' && (actions?.preview || snapshot.preview) && can('session.preview'))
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
  const [guideHidden] = useGuideHidden();
  const guide =
    !guideHidden &&
    !snapshot.session_id &&
    can('session.new') &&
    controlAccess.calibrationWizard &&
    readiness.readiness !== null &&
    missingForCamera(readiness.readiness).length > 0
      ? readiness.readiness
      : null;
  // FR-PRO-003: a failed item gives one Live banner line with one "Open settings".
  const line =
    view === 'live' && !guide && readiness.readiness ? readinessLine(readiness.readiness, formatBytes) : null;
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
  const shotTableProps: CoachPanelContext['shotTable'] = {
    shots: showDeleted ? snapshot.shots : activeShots,
    onEdit: snapshot.session_id && can('shot.delete') ? editShot : undefined,
    onExclude: snapshot.session_id && can('shot.exclude') ? excludeShot : undefined,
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
      <header className="topbar">
        <a
          className="skip-link"
          href={`#${MAIN_CONTENT_ID}`}
          onClick={(event) => {
            // The link moves the focus only: the hash selects the Settings group and the tool.
            event.preventDefault();
            document.getElementById(MAIN_CONTENT_ID)?.focus();
          }}
        >
          {t('app.skipToContent')}
        </a>
        <a className="wordmark" href="/" aria-label={t('app.oosstLiveTraining')}>
          <span className="wordmark-mark">
            <Crosshair size={19} strokeWidth={2.2} />
          </span>
          <span>
            {t('app.oosst')}
            <span className="wordmark-sub">{t('app.rangeStation')}</span>
          </span>
        </a>
        <div className="topbar-right">
          <div
            className="view-switch"
            role="tablist"
            aria-label={t('app.stationViews')}
            onKeyDown={tabListKeyDown}
          >
            <button
              role="tab"
              aria-selected={view === 'live'}
              className={view === 'live' ? 'view-tab active' : 'view-tab'}
              onClick={() => setView('live')}
            >
              <Crosshair size={14} /> {t('app.live')}
            </button>
            <button
              role="tab"
              aria-selected={view === 'coach'}
              className={view === 'coach' ? 'view-tab active' : 'view-tab'}
              onClick={() => setView('coach')}
            >
              <LayoutGrid size={14} /> {t('coach.tab')}
            </button>
            {sections.tab && (
              <button
                role="tab"
                aria-selected={view === 'settings'}
                className={view === 'settings' ? 'view-tab active' : 'view-tab'}
                onClick={() => setView('settings')}
              >
                <Settings2 size={14} /> {t('app.settings')}
              </button>
            )}
            <button
              role="tab"
              aria-selected={view === 'history'}
              className={view === 'history' ? 'view-tab active' : 'view-tab'}
              onClick={() => setView('history')}
            >
              <History size={14} /> {t('app.history')}
            </button>
            <button
              role="tab"
              aria-selected={view === 'tools'}
              className={view === 'tools' ? 'view-tab active' : 'view-tab'}
              onClick={() => setView('tools')}
            >
              <Wrench size={14} /> {t('app.tools')}
            </button>
            <button
              role="tab"
              aria-selected={view === 'diagnostics'}
              className={view === 'diagnostics' ? 'view-tab active' : 'view-tab'}
              onClick={() => setView('diagnostics')}
            >
              <Activity size={14} /> {t('app.diagnostics')}
            </button>
          </div>
          <span className="topbar-divider" />
          <HelpLink page={view} label={t('help.short')} />
          <ThemeSelect />
          <LanguageSelect />
          {streamStatus?.station && (
            <span
              className="lane-badge"
              aria-label={t('app.lane')}
              title={`${t('app.laneNameNumber')}: ${laneLabel({ name: streamStatus.station.name, number: streamStatus.station.lane_number })}`}
            >
              {laneLabel({ name: streamStatus.station.name, number: streamStatus.station.lane_number })}
            </span>
          )}
          {access.role && (
            <span className="role-badge" aria-label={t('role.label')} data-role={access.role}>
              {t(`role.${access.role}`)}
            </span>
          )}
          <span
            className={`connection ${connected ? 'is-online' : ''}`}
            data-stream-state={streamStatus?.state ?? 'connecting'}
            data-stream-protocol={streamStatus?.protocol ?? ''}
            data-stream-gaps={streamStatus?.gaps ?? 0}
            data-stream-reconnects={streamStatus?.reconnects ?? 0}
            data-aim-first-seq={streamStatus?.aimFirstSeq ?? ''}
            data-aim-last-seq={streamStatus?.aimLastSeq ?? ''}
            data-aim-received={streamStatus?.aimReceived ?? 0}
            title={connected ? t('app.stationConnected') : undefined}
          >
            {connected ? <Wifi size={15} /> : <WifiOff size={15} />}
            <span className="connection-text">
              {connected ? t('app.stationConnected') : t('app.waitingStation')}
            </span>
          </span>
          <span className="topbar-divider" />
          <ReadinessIndicator
            key={readinessIndicator.kind}
            indicator={readinessIndicator}
            readiness={readiness.readiness}
            error={readiness.error}
            onOpenSettings={sections.tab ? openSettings : undefined}
          />
          {view !== 'live' && snapshot.session_id && (
            <span className={`topbar-session status-${snapshot.status}`} aria-label={t('app.sessionStatus')}>
              {t('app.sessionStatusLine', {
                status: snapshot.status,
                clock: clock(snapshot.elapsed_us),
                shots: activeShots.length,
              })}
            </span>
          )}
          <button
            type="button"
            className="topbar-help"
            aria-label={t('app.keyboardShortcuts')}
            title={t('app.keyboardShortcutsTitle')}
            onClick={() => setHelpOpen(true)}
          >
            <Keyboard size={15} />
          </button>
        </div>
      </header>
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
              clock: clock(snapshot.elapsed_us),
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
              onNoteCommand: (name, args) =>
                streamRef.current
                  ? streamRef.current.command(name, args)
                  : Promise.reject(new Error(t('app.stationNotConnected'))),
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
              onSoundCommand: (name, args) =>
                streamRef.current
                  ? streamRef.current.command(name, args)
                  : Promise.reject(new Error(t('app.stationNotConnected'))),
              shotAccess: {
                delete: can('shot.delete'),
                restore: can('shot.restore'),
                setKind: can('shot.set_kind'),
              },
              onShotCommand: (name, args) =>
                streamRef.current
                  ? streamRef.current.command(name, args)
                  : Promise.reject(new Error(t('app.stationNotConnected'))),
              // The nudge and the last-shot correction use the REST routes of the
              // Live view. These routes have the role class of their commands.
              calibrationAccess: {
                nudge: can('calib.nudge'),
                lastShot: can('calib.last_shot'),
                mpiZero: can('calib.mpi_zero'),
              },
              onCalibrationCommand: (name, args) =>
                streamRef.current
                  ? streamRef.current.command(name, args)
                  : Promise.reject(new Error(t('app.stationNotConnected'))),
              onSnapshot: (next) => snapshotHandler.current?.(next),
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
                  {snapshot.status.toUpperCase()}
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
                {snapshot.preview && <span className="mode-flag">{t('app.preview')}</span>}
                {snapshot.shot_kind === 'sighter' && <span className="mode-flag">{t('app.sighters')}</span>}
              </div>
            </div>
            <dl className="session-summary" aria-label={t('app.sessionSummary')}>
              <div>
                <dt>{t('app.time')}</dt>
                <dd className="summary-clock">{clock(snapshot.elapsed_us)}</dd>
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
              {snapshot.session_id && correctedShot && !correctionPoint && can('calib.last_shot') && (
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
              onSnapshot={(next) => snapshotHandler.current?.(next)}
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
                  onApplied={(next) => snapshotHandler.current?.(next)}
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
                    snapshotHandler.current?.(next);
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
                                can('shot.restore') ? (shotId) => editShot('shot.restore', shotId) : undefined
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
            <div
              className="dialog-backdrop"
              role="presentation"
              onMouseDown={(event) => {
                if (event.target === event.currentTarget) setCreating(false);
              }}
            >
              <DialogFocus target={newSessionRef} onEscape={() => setCreating(false)} />
              <form
                ref={newSessionRef}
                className="session-dialog"
                onSubmit={(event) => void createSession(event)}
                aria-label={t('app.newSession')}
              >
                <div className="dialog-heading">
                  <div>
                    <h2>{t('app.newSession')}</h2>
                  </div>
                  <button
                    type="button"
                    className="close-button"
                    onClick={() => setCreating(false)}
                    aria-label={t('app.closeDialog')}
                  >
                    <X size={16} />
                  </button>
                </div>
                <SessionInputSource
                  value={inputMode}
                  setValue={setInputMode}
                  targetId={selectedTarget}
                  onOpenSettings={
                    sections.tab
                      ? (group) => {
                          setCreating(false);
                          setSettingsTarget(selectedTarget);
                          openSettings(group);
                        }
                      : undefined
                  }
                />
                <label>
                  {t('app.target')}
                  <select value={selectedTarget} onChange={(event) => setSelectedTarget(event.target.value)}>
                    {targets.map((item) => (
                      <option key={item.id} value={item.id}>
                        {item.name}
                      </option>
                    ))}
                  </select>
                </label>
                <label>
                  {t('app.mode')}
                  <select
                    aria-label={t('app.sessionPreset')}
                    value={presetId}
                    onChange={(event) => setChosenPreset(event.target.value)}
                  >
                    {(presets.length ? presets : [{ id: 'free_training', name: t('app.freeTraining') }]).map(
                      (item) => (
                        <option key={item.id} value={item.id}>
                          {item.name}
                        </option>
                      ),
                    )}
                  </select>
                </label>
                <label>
                  {t('app.sessionName')}
                  <input
                    value={title}
                    data-autofocus
                    onChange={(event) => setTitle(event.target.value)}
                    required
                    maxLength={80}
                  />
                </label>
                <SessionMoreDetails
                  setup={setup}
                  setSetup={setSetup}
                  metaText={metaText}
                  setMetaText={setMetaText}
                  onTarget={setSelectedTarget}
                />
                {error && (
                  <div className="dialog-error" role="alert" ref={createErrorRef}>
                    {error}
                  </div>
                )}
                <div className="dialog-actions">
                  <button
                    type="button"
                    className="button button-secondary"
                    onClick={() => setCreating(false)}
                  >
                    {t('app.cancel')}
                  </button>
                  <button className="button button-primary" type="submit">
                    <Plus size={16} /> {t('app.createSession')}
                  </button>
                </div>
              </form>
            </div>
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
