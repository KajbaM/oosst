import { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import { LiveTrace, group_summary_json } from '../pkg/oosst_wasm';
import {
  Activity,
  Camera,
  CircleDot,
  Crosshair,
  History,
  Keyboard,
  Monitor,
  MousePointerClick,
  Move,
  Pause,
  Play,
  Plus,
  Radio,
  Settings2,
  Square,
  Wifi,
  WifiOff,
} from 'lucide-react';
import { requestJson } from './api';
import CameraSettings from './CameraSettings';
import DiagnosticsView from './DiagnosticsView';
import HistoryView from './HistoryView';
import AnalysisOptions from './AnalysisOptions';
import AnalysisGraphs from './AnalysisGraphs';
import { useAnalysisPreferences } from './analysisPreferences';
import type { MetricCollection } from './analysisPreferences';
import CompositeView from './CompositeView';
import { BannerStack, useNotify, type Banner } from './Notifications';
import NudgePad from './NudgePad';
import { useScoreMode } from './scoreMode';
import ShortcutHelp from './ShortcutHelp';
import { useGlobalShortcuts, useShortcutAction, useShortcutBindings, dispatchShortcut } from './shortcuts';
import ShotSummary, { DistancePanel } from './ShotSummary';
import ShotTable from './ShotTable';
import { stationBanners, useStationStatus } from './stationStatus';
import StatusFooter from './StatusFooter';
import './LiveChrome.css';
import { boolCodec, useViewSetting } from './viewSettings';
import { useTracePalette } from './displayPreferences';
import LiveGraphs from './LiveGraphs';
import LivePanel from './LivePanel';
import { formatScore } from './score';
import SessionStats from './SessionStats';
import ShotCorrection from './ShotCorrection';
import TargetView from './TargetView';
import type {
  AimPoint,
  CameraSettingsSnapshot,
  LiveGraphPoint,
  LiveMetrics,
  Snapshot,
  Shot,
  Target,
  TraceRender,
  TraceSettingsConfig,
  WireEvent,
} from './types';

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

function isShot(value: unknown): value is Shot {
  return typeof value === 'object' && value !== null && 'score_tenths' in value;
}

function clock(elapsedUs: number): string {
  const totalSeconds = Math.floor(elapsedUs / 1_000_000);
  return `${String(Math.floor(totalSeconds / 60)).padStart(2, '0')}:${String(totalSeconds % 60).padStart(2, '0')}`;
}

interface LiveView {
  trace: TraceRender;
  live: LiveMetrics | null;
  graph: LiveGraphPoint[];
}

export default function App() {
  const [analysisPreferences, setAnalysisPreferences] = useAnalysisPreferences();
  const notify = useNotify();
  const status = useStationStatus();
  const [scoreMode, setScoreMode] = useScoreMode();
  const [distanceMode, setDistanceMode] = useViewSetting('live', 'distance_mode', boolCodec, false);
  const { bindings, bind, reset: resetShortcuts } = useShortcutBindings();
  const [helpOpen, setHelpOpen] = useState(false);
  const [capturingKey, setCapturingKey] = useState(false);
  const [nudgeOpen, setNudgeOpen] = useState(false);
  const [traceTrackingPct, setTraceTrackingPct] = useState<number | null>(null);
  const [palette] = useTracePalette();
  const [liveMetrics, setLiveMetrics] = useState<MetricCollection | null>(null);
  const [liveMetricsError, setLiveMetricsError] = useState('');
  const [snapshot, setSnapshot] = useState(defaultSnapshot);
  const [targets, setTargets] = useState<{ id: string; name: string }[]>([]);
  const [target, setTarget] = useState<Target | null>(null);
  const [liveView, setLiveView] = useState<LiveView | null>(null);
  const trace = liveView?.trace ?? null;
  const [sideTab, setSideTab] = useState<'shots' | 'stats' | 'graphs' | 'composite'>('shots');
  // Shot placement correction: the corrected position of the last shot.
  const [correctionPoint, setCorrectionPoint] = useState<AimPoint | null>(null);
  const paletteRef = useRef(palette);
  paletteRef.current = palette;
  const traceRef = useRef<LiveTrace | null>(null);
  const refreshRef = useRef<() => void>(() => {});
  const shotsRef = useRef<Shot[]>([]);
  const centerRef = useRef<{ x: number; y: number }>({ x: 0, y: 0 });
  const snapshotHandler = useRef<((snapshot: Snapshot) => void) | null>(null);
  const [connected, setConnected] = useState(false);
  const [view, setView] = useState<'live' | 'settings' | 'history' | 'diagnostics'>('live');
  const [historySelection, setHistorySelection] = useState<{ id: string | null; shot: number | null }>({
    id: null,
    shot: null,
  });
  const [creating, setCreating] = useState(false);
  const [title, setTitle] = useState('Practice session');
  const [inputMode, setInputMode] = useState<'simulator' | 'camera'>('simulator');
  const [selectedTarget, setSelectedTarget] = useState(defaultSnapshot.target_id);
  const [error, setError] = useState('');
  // The latest rejected audio trigger, shown briefly in the live view.
  const [triggerNotice, setTriggerNotice] = useState<{ reason: string; level?: number; id: number } | null>(
    null,
  );

  useEffect(() => {
    let active = true;
    const liveTrace = new LiveTrace();
    traceRef.current = liveTrace;
    // Coalesce refreshes to one per animation frame: aim events can arrive
    // faster than the display refresh.
    let frame = 0;
    const computeView = () => {
      frame = 0;
      if (!active) return;
      const render = JSON.parse(liveTrace.render_json(paletteRef.current === 'classic')) as TraceRender;
      const shot =
        render.shot_t_us === null
          ? undefined
          : shotsRef.current.find((candidate) => candidate.t_us === render.shot_t_us);
      const live = JSON.parse(
        liveTrace.live_metrics_json(
          centerRef.current.x,
          centerRef.current.y,
          shot?.x_mm ?? Number.NaN,
          shot?.y_mm ?? Number.NaN,
        ),
      ) as LiveMetrics | null;
      const graph = JSON.parse(liveTrace.live_graph_json()) as LiveGraphPoint[];
      setLiveView({ trace: render, live, graph });
    };
    const refreshTrace = () => {
      if (!frame) frame = window.requestAnimationFrame(computeView);
    };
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
    const acceptSnapshot = (next: Snapshot) => {
      if (next.session_id !== sessionId || next.target_id !== targetId) {
        liveTrace.reset();
        lastShotNumber = 0;
      } else if (status === 'running' && (next.status === 'paused' || next.status === 'ended')) {
        liveTrace.end_episode();
      }
      sessionId = next.session_id;
      targetId = next.target_id;
      status = next.status;
      liveTrace.advance(next.elapsed_us);
      for (const shot of next.shots) {
        if (shot.number > lastShotNumber) liveTrace.observe_shot(shot.t_us);
        lastShotNumber = Math.max(lastShotNumber, shot.number);
      }
      setSnapshot(next);
      setSelectedTarget(next.target_id);
      refreshTrace();
    };
    snapshotHandler.current = acceptSnapshot;
    refreshTrace();
    void Promise.all([
      requestJson<Snapshot>('/api/v1/session'),
      requestJson<{ id: string; name: string }[]>('/api/v1/targets'),
      requestJson<CameraSettingsSnapshot>('/api/v1/settings'),
      requestJson<TraceSettingsConfig>('/api/v1/settings/trace'),
    ])
      .then(([sessionData, targetData, , traceSettings]) => {
        if (!active) return;
        if (sessionId === undefined) acceptSnapshot(sessionData);
        setTargets(targetData);
        if (!receivedTraceSettings) acceptTraceSettings(traceSettings);
      })
      .catch(() => setError('Station unavailable. Start the OOSST station to connect.'));

    const protocol = window.location.protocol === 'https:' ? 'wss:' : 'ws:';
    const socket = new WebSocket(`${protocol}//${window.location.host}/api/v1/ws`);
    socket.onopen = () => setConnected(true);
    socket.onclose = () => setConnected(false);
    socket.onerror = () => setConnected(false);
    socket.onmessage = (message) => {
      if (!active) return;
      const event = JSON.parse(message.data) as WireEvent;
      if (event.type === 'aim' && typeof event.data === 'object' && event.data !== null) {
        const point = event.data as AimPoint;
        if (typeof event.t_us === 'number' && typeof event.seq === 'number') {
          liveTrace.push_sample(point.x_mm, point.y_mm, event.t_us, event.seq);
          refreshTrace();
        }
      } else if (event.type === 'state' && isSnapshot(event.data)) {
        acceptSnapshot(event.data);
      } else if (event.type === 'shot' && isShot(event.data)) {
        const shot = event.data;
        liveTrace.observe_shot(event.t_us ?? shot.t_us);
        lastShotNumber = Math.max(lastShotNumber, shot.number);
        refreshTrace();
        setSnapshot((current) => ({
          ...current,
          shots: current.shots.some((existing) => existing.number === shot.number)
            ? current.shots
            : [...current.shots, shot],
        }));
      } else if (event.type === 'trace_settings' && typeof event.data === 'object' && event.data !== null) {
        receivedTraceSettings = true;
        acceptTraceSettings(event.data as TraceSettingsConfig, event.t_us ?? 0);
      } else if (event.type === 'correction' && typeof event.data === 'object' && event.data !== null) {
        // FR-CAL-014: the station moved stored samples in scope; move ours too.
        const plan = event.data as { dx_mm: number; dy_mm: number; from_us: number | null };
        liveTrace.translate_from(plan.dx_mm, plan.dy_mm, plan.from_us ?? Number.NaN);
        refreshTrace();
      } else if (event.type === 'trigger' && typeof event.data === 'object' && event.data !== null) {
        const decision = event.data as { accepted: boolean; reason: string; level_dbfs?: number };
        if (!decision.accepted)
          setTriggerNotice({
            reason: decision.reason,
            level: decision.level_dbfs,
            id: event.seq ?? Date.now(),
          });
      } else if (event.type === 'tracking_lost') {
        liveTrace.observe_absence(event.t_us ?? 0);
        refreshTrace();
      } else if (event.type === 'error') {
        setError((event.data as { message?: string })?.message ?? 'Station error');
      } else if (event.type === 'gap') {
        liveTrace.break_path();
        refreshTrace();
        setError('A live stream gap was reported by the station.');
      }
    };
    return () => {
      active = false;
      window.cancelAnimationFrame(frame);
      socket.close();
      traceRef.current = null;
      snapshotHandler.current = null;
      liveTrace.free();
    };
  }, []);

  useEffect(() => {
    let active = true;
    void requestJson<Target>(`/api/v1/targets/${snapshot.target_id}`)
      .then((data) => {
        if (active) {
          setTarget(data);
          traceRef.current?.configure_target_json(JSON.stringify(data));
          refreshRef.current();
        }
      })
      .catch(() => {
        if (active) setTarget(null);
      });
    return () => {
      active = false;
    };
  }, [snapshot.target_id]);

  useEffect(() => {
    try {
      traceRef.current?.set_control_ms(analysisPreferences.control_ms);
    } catch {
      // Stored preferences are validated against the same schema range.
    }
    refreshRef.current();
  }, [analysisPreferences.control_ms]);

  useEffect(() => {
    refreshRef.current();
  }, [palette]);

  // Session MPI: the absolute-ten centre of 10a0 (docs/11 §2.2 default).
  const sessionCenter = useMemo(() => {
    const group = JSON.parse(group_summary_json(JSON.stringify(snapshot.shots))) as {
      mpi_x_mm: number | null;
      mpi_y_mm: number | null;
    };
    return { x: group.mpi_x_mm ?? 0, y: group.mpi_y_mm ?? 0 };
  }, [snapshot.shots]);
  useEffect(() => {
    shotsRef.current = snapshot.shots;
    centerRef.current = sessionCenter;
    refreshRef.current();
  }, [snapshot.shots, sessionCenter]);

  async function createSession(event: React.FormEvent<HTMLFormElement>) {
    event.preventDefault();
    setError('');
    try {
      if (inputMode === 'camera') {
        const settings = await requestJson<CameraSettingsSnapshot>('/api/v1/settings');
        const cameraId = settings.selected_device_id;
        if (!cameraId) throw new Error('Select a camera in Settings first.');
        if (!settings.calibrations[`${cameraId}|${selectedTarget}`]) {
          throw new Error('Lock the camera scale for this target in Settings first.');
        }
      }
      const sessionData = await requestJson<Snapshot>('/api/v1/session', {
        method: 'POST',
        body: JSON.stringify({ title, target_id: selectedTarget, input_mode: inputMode }),
      });
      snapshotHandler.current?.(sessionData);
      setCreating(false);
    } catch (reason) {
      setError(reason instanceof Error ? reason.message : 'Could not create session.');
    }
  }

  async function command(name: string) {
    setError('');
    try {
      const sessionData = await requestJson<Snapshot>('/api/v1/session/action', {
        method: 'POST',
        body: JSON.stringify({ name }),
      });
      snapshotHandler.current?.(sessionData);
    } catch (reason) {
      setError(reason instanceof Error ? reason.message : 'Station command failed.');
    }
  }

  async function recordCameraShot() {
    setError('');
    try {
      const settings = await requestJson<CameraSettingsSnapshot>('/api/v1/settings');
      const cameraId = settings.selected_device_id;
      if (!cameraId) throw new Error('Select a camera in Settings first.');
      if (!settings.calibrations[`${cameraId}|${snapshot.target_id}`]) {
        throw new Error(`Lock the camera scale for ${targetName} in Settings first.`);
      }
      const sessionData = await requestJson<Snapshot>('/api/v1/session/camera-shot', {
        method: 'POST',
        body: JSON.stringify({}),
      });
      snapshotHandler.current?.(sessionData);
    } catch (reason) {
      setError(reason instanceof Error ? reason.message : 'Camera shot capture failed.');
    }
  }

  const lastShot = snapshot.shots.at(-1);
  const metricRevision = lastShot ? Math.min(snapshot.elapsed_us, lastShot.t_us + 1_500_001) : 0;
  const liveShotCount = snapshot.shots.length;
  // Rejected triggers and station errors are toasts (FR-UI-004, A10).
  useEffect(() => {
    if (!triggerNotice) return;
    notify({
      tone: 'warn',
      label: 'Rejected shot trigger',
      key: 'trigger',
      timeoutMs: 6000,
      text: `Shot trigger rejected${
        typeof triggerNotice.level === 'number' ? ` (${triggerNotice.level.toFixed(1)} dBFS)` : ''
      }: ${triggerNotice.reason}`,
    });
  }, [triggerNotice, notify]);
  useEffect(() => {
    if (error && !creating)
      notify({ tone: 'error', label: 'Station message', key: 'station-error', text: error });
  }, [error, creating, notify]);
  // Tracking quality of the live trace (FR-TRK-005), for simulator sessions.
  useEffect(() => {
    const timer = window.setInterval(() => {
      const quality = traceRef.current
        ? (JSON.parse(traceRef.current.tracking_quality_json(10_000)) as { pct: number } | null)
        : null;
      setTraceTrackingPct(quality?.pct ?? null);
    }, 1000);
    return () => window.clearInterval(timer);
  }, []);
  // A new shot (or session) changes which shot is "last": leave correction.
  useEffect(() => setCorrectionPoint(null), [liveShotCount, snapshot.session_id]);
  useEffect(() => {
    if (!snapshot.session_id || !liveShotCount) {
      setLiveMetrics(null);
      setLiveMetricsError('');
      return;
    }
    let active = true;
    void requestJson<MetricCollection>(
      `/api/v1/history/sessions/${encodeURIComponent(snapshot.session_id)}/metrics?control_ms=${analysisPreferences.control_ms}`,
    )
      .then((metrics) => {
        if (active) {
          setLiveMetrics(metrics);
          setLiveMetricsError('');
        }
      })
      .catch((reason: unknown) => {
        if (active) {
          setLiveMetrics(null);
          setLiveMetricsError(reason instanceof Error ? reason.message : 'Recorded metrics unavailable');
        }
      });
    return () => {
      active = false;
    };
  }, [
    snapshot.session_id,
    snapshot.status,
    liveShotCount,
    metricRevision,
    analysisPreferences.control_ms,
    snapshot.corrections?.length,
  ]);
  const totalTenths = snapshot.shots.reduce((total, shot) => total + shot.score_tenths, 0);
  const average = snapshot.shots.length ? (totalTenths / snapshot.shots.length / 10).toFixed(1) : '—';
  const targetName = targets.find((item) => item.id === snapshot.target_id)?.name ?? '10 m Air Pistol';
  const sampleTimes = useCallback(
    () => (traceRef.current ? (JSON.parse(traceRef.current.sample_times_json()) as number[]) : []),
    [],
  );
  const openHistory = (shot: number | null) => {
    setHistorySelection({ id: snapshot.session_id, shot });
    setView('history');
  };

  // FR-UI-003: one key listener; actions go to App, the target and the nudge pad.
  useGlobalShortcuts(bindings, capturingKey);
  useShortcutAction((action) => {
    const running = snapshot.status === 'running';
    if (action === 'help') setHelpOpen((open) => !open);
    else if (action === 'escape') {
      if (helpOpen) setHelpOpen(false);
      else if (creating) setCreating(false);
      else if (correctionPoint) setCorrectionPoint(null);
      else if (nudgeOpen) setNudgeOpen(false);
      else dispatchShortcut('fit');
    } else if (action === 'distance_mode') setDistanceMode(!distanceMode);
    else if (action === 'score_mode') setScoreMode(scoreMode === 'decimal' ? 'integer' : 'decimal');
    else if (action === 'open_session') setView('history');
    else if (action === 'new_session' && (!snapshot.session_id || snapshot.status === 'ended')) {
      setView('live');
      setError('');
      setCreating(true);
    } else if (action === 'pause_resume') {
      if (running) void command('session.pause');
      else if (snapshot.status === 'paused') void command('session.resume');
    } else if (action === 'shot' && running) {
      if (snapshot.input_mode === 'simulator') void command('sim.shot');
      else void recordCameraShot();
    } else if (action === 'adjust_last_shot' && lastShot && snapshot.session_id) {
      setView('live');
      setCorrectionPoint({ x_mm: lastShot.x_mm, y_mm: lastShot.y_mm });
    } else if (action === 'calibration_panel' && snapshot.session_id) setNudgeOpen(!nudgeOpen);
  });

  const banners: Banner[] = stationBanners({
    doc: status.doc,
    pollError: status.pollError,
    settings: status.settings,
    thresholds: status.thresholds,
    snapshot,
    wasmCoreVersion: status.wasmCoreVersion,
    cameraStalled: status.cameraStalled,
    now_ms: Date.now(),
  }).map((banner) =>
    banner.id === 'calibration' || banner.id === 'camera'
      ? { ...banner, action: { label: 'Open settings', onClick: () => setView('settings') } }
      : banner,
  );

  return (
    <main
      className={`app-shell${view === 'live' ? ' live-mode' : ''}${view === 'live' && distanceMode ? ' distance-mode' : ''}`}
    >
      <header className="topbar">
        <a className="wordmark" href="/" aria-label="OOSST live training">
          <span className="wordmark-mark">
            <Crosshair size={19} strokeWidth={2.2} />
          </span>
          <span>
            OOSST<span className="wordmark-sub">RANGE STATION</span>
          </span>
        </a>
        <div className="topbar-right">
          <div className="view-switch" role="tablist" aria-label="Station views">
            <button
              role="tab"
              aria-selected={view === 'live'}
              className={view === 'live' ? 'view-tab active' : 'view-tab'}
              onClick={() => setView('live')}
            >
              <Crosshair size={14} /> Live
            </button>
            <button
              role="tab"
              aria-selected={view === 'settings'}
              className={view === 'settings' ? 'view-tab active' : 'view-tab'}
              onClick={() => setView('settings')}
            >
              <Settings2 size={14} /> Settings
            </button>
            <button
              role="tab"
              aria-selected={view === 'history'}
              className={view === 'history' ? 'view-tab active' : 'view-tab'}
              onClick={() => setView('history')}
            >
              <History size={14} /> History
            </button>
            <button
              role="tab"
              aria-selected={view === 'diagnostics'}
              className={view === 'diagnostics' ? 'view-tab active' : 'view-tab'}
              onClick={() => setView('diagnostics')}
            >
              <Activity size={14} /> Diagnostics
            </button>
          </div>
          <span className="topbar-divider" />
          <span className={`connection ${connected ? 'is-online' : ''}`}>
            {connected ? <Wifi size={15} /> : <WifiOff size={15} />}
            {connected ? 'STATION CONNECTED' : 'WAITING FOR STATION'}
          </span>
          <span className="topbar-divider" />
          <span className="local-badge">
            <Radio size={14} />{' '}
            {snapshot.status === 'idle' || snapshot.status === 'ended'
              ? 'READY'
              : snapshot.input_mode === 'camera'
                ? 'CAMERA INPUT'
                : 'SIMULATOR'}
          </span>
          {view !== 'live' && snapshot.session_id && (
            <span className={`topbar-session status-${snapshot.status}`} aria-label="Session status">
              {snapshot.status} · {clock(snapshot.elapsed_us)} · {snapshot.shots.length} sh
            </span>
          )}
          <button
            type="button"
            className="topbar-help"
            aria-label="Keyboard shortcuts"
            title="Keyboard shortcuts (?)"
            onClick={() => setHelpOpen(true)}
          >
            <Keyboard size={15} />
          </button>
        </div>
      </header>
      <BannerStack banners={banners} />

      {view === 'settings' ? (
        <CameraSettings />
      ) : view === 'diagnostics' ? (
        <DiagnosticsView />
      ) : view === 'history' ? (
        <HistoryView initialSessionId={historySelection.id} initialShotNumber={historySelection.shot} />
      ) : (
        <>
          <section className="session-bar">
            <div className="session-identity">
              <h1>{snapshot.session_id ? snapshot.title : 'Ready when you are'}</h1>
              <div className="session-meta">
                <span>
                  <CircleDot size={13} /> {targetName}
                </span>
                <span className={`status-dot status-${snapshot.status}`}>
                  {snapshot.status.toUpperCase()}
                </span>
              </div>
            </div>
            <dl className="session-summary" aria-label="Session summary">
              <div>
                <dt>Time</dt>
                <dd className="summary-clock">{clock(snapshot.elapsed_us)}</dd>
              </div>
              <div>
                <dt>Shots</dt>
                <dd>{snapshot.shots.length}</dd>
              </div>
              <div>
                <dt>Total</dt>
                <dd>
                  {snapshot.shots.reduce((sum, shot) => sum + shot.score_int, 0)}
                  <small> / {formatScore(totalTenths)}</small>
                </dd>
              </div>
              <div>
                <dt>Average</dt>
                <dd className="summary-average">{average}</dd>
              </div>
            </dl>
            <div className="session-actions">
              {!snapshot.session_id || snapshot.status === 'ended' ? (
                <button
                  className="button button-primary"
                  onClick={() => {
                    setError('');
                    setCreating(true);
                  }}
                >
                  <Plus size={16} /> New session
                </button>
              ) : null}
              {snapshot.session_id && lastShot && !correctionPoint && (
                <button
                  className="button button-secondary"
                  title="Move the last shot to where it really landed and correct the calibration"
                  onClick={() => setCorrectionPoint({ x_mm: lastShot.x_mm, y_mm: lastShot.y_mm })}
                >
                  <MousePointerClick size={16} /> Adjust last shot
                </button>
              )}
              {snapshot.session_id && snapshot.status !== 'ended' && (
                <button
                  className={
                    nudgeOpen
                      ? 'button button-secondary icon-button active'
                      : 'button button-secondary icon-button'
                  }
                  aria-label="Calibration nudge pad"
                  aria-pressed={nudgeOpen}
                  title="Nudge the zero (K)"
                  onClick={() => setNudgeOpen(!nudgeOpen)}
                >
                  <Move size={16} />
                </button>
              )}
              <button
                className={
                  distanceMode
                    ? 'button button-secondary icon-button active'
                    : 'button button-secondary icon-button'
                }
                aria-label="Distance mode"
                aria-pressed={distanceMode}
                title="Distance mode: large print for the shooting position (F2)"
                onClick={() => setDistanceMode(!distanceMode)}
              >
                <Monitor size={16} />
              </button>
              {snapshot.status === 'created' && (
                <button className="button button-primary" onClick={() => void command('session.start')}>
                  <Play size={16} /> Start
                </button>
              )}
              {snapshot.status === 'running' && (
                <>
                  {snapshot.input_mode === 'simulator' ? (
                    <button className="button button-secondary" onClick={() => void command('sim.shot')}>
                      <Crosshair size={16} /> Simulate shot
                    </button>
                  ) : (
                    <button className="button button-secondary" onClick={() => void recordCameraShot()}>
                      <Camera size={16} /> Capture camera shot
                    </button>
                  )}
                  <button
                    className="button button-secondary icon-button"
                    aria-label="Pause session"
                    title="Pause session"
                    onClick={() => void command('session.pause')}
                  >
                    <Pause size={17} />
                  </button>
                  <button
                    className="button button-danger icon-button"
                    aria-label="End session"
                    title="End session"
                    onClick={() => void command('session.end')}
                  >
                    <Square size={15} />
                  </button>
                </>
              )}
              {snapshot.status === 'paused' && (
                <>
                  <button className="button button-primary" onClick={() => void command('session.resume')}>
                    <Play size={16} /> Resume
                  </button>
                  <button
                    className="button button-danger icon-button"
                    aria-label="End session"
                    title="End session"
                    onClick={() => void command('session.end')}
                  >
                    <Square size={15} />
                  </button>
                </>
              )}
            </div>
          </section>

          <section className="live-grid">
            <div className="target-panel">
              {nudgeOpen && snapshot.session_id && (
                <NudgePad
                  snapshot={snapshot}
                  onClose={() => setNudgeOpen(false)}
                  onApplied={(next) => snapshotHandler.current?.(next)}
                />
              )}
              {correctionPoint && lastShot && target && (
                <ShotCorrection
                  target={target}
                  shots={snapshot.shots}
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
              <TargetView
                correction={
                  correctionPoint && lastShot
                    ? { shotNumber: lastShot.number, point: correctionPoint, onPoint: setCorrectionPoint }
                    : null
                }
                target={target}
                trace={trace}
                shots={snapshot.shots}
                live={liveView?.live ?? null}
                renderStyled={(settings, at, x, y, classic) =>
                  traceRef.current && target
                    ? (JSON.parse(
                        traceRef.current.render_styled_json(
                          JSON.stringify(target),
                          JSON.stringify(settings),
                          classic,
                          x,
                          y,
                          at ?? -1,
                        ),
                      ) as TraceRender)
                    : null
                }
                renderReplay={(at, classic) =>
                  traceRef.current
                    ? (JSON.parse(traceRef.current.replay_json(classic, at)) as TraceRender)
                    : null
                }
                sampleTimes={sampleTimes}
              />
            </div>

            <aside className="live-side">
              {distanceMode ? (
                <DistancePanel shots={snapshot.shots} mode={scoreMode} elapsedUs={snapshot.elapsed_us} />
              ) : (
                <>
                  <ShotSummary shots={snapshot.shots} metrics={liveMetrics} mode={scoreMode} />
                  <LivePanel
                    live={liveView?.live ?? null}
                    controlMs={analysisPreferences.control_ms}
                    onControlMs={(control_ms) => setAnalysisPreferences({ control_ms })}
                    lastShot={lastShot}
                  />
                  <LiveGraphs
                    points={liveView?.graph ?? []}
                    atShot={Boolean(liveView?.live?.at_shot)}
                    controlMs={analysisPreferences.control_ms}
                  />
                  <section className="shots-section">
                    <div className="side-tabs" role="tablist" aria-label="Session panels">
                      <button
                        role="tab"
                        aria-selected={sideTab === 'shots'}
                        className={sideTab === 'shots' ? 'side-tab active' : 'side-tab'}
                        onClick={() => setSideTab('shots')}
                      >
                        Shots <span>{snapshot.shots.length}</span>
                      </button>
                      <button
                        role="tab"
                        aria-selected={sideTab === 'stats'}
                        className={sideTab === 'stats' ? 'side-tab active' : 'side-tab'}
                        onClick={() => setSideTab('stats')}
                      >
                        Statistics
                      </button>
                      <button
                        role="tab"
                        aria-selected={sideTab === 'graphs'}
                        className={sideTab === 'graphs' ? 'side-tab active' : 'side-tab'}
                        onClick={() => setSideTab('graphs')}
                      >
                        Session graphs
                      </button>
                      <button
                        role="tab"
                        aria-selected={sideTab === 'composite'}
                        className={sideTab === 'composite' ? 'side-tab active' : 'side-tab'}
                        onClick={() => setSideTab('composite')}
                      >
                        Composite
                      </button>
                    </div>
                    {liveMetricsError && (
                      <div className="calibration-warning" role="status">
                        Metrics unavailable: {liveMetricsError}
                      </div>
                    )}
                    <div className="side-tab-body">
                      {sideTab === 'shots' ? (
                        <ShotTable
                          shots={snapshot.shots}
                          metrics={liveMetrics}
                          running={snapshot.status === 'running'}
                          mode={scoreMode}
                          onReplay={openHistory}
                        />
                      ) : sideTab === 'stats' ? (
                        <SessionStats
                          shots={snapshot.shots}
                          metrics={liveMetrics}
                          onShot={(number) => {
                            setHistorySelection({ id: snapshot.session_id, shot: number });
                            setView('history');
                          }}
                        />
                      ) : sideTab === 'composite' ? (
                        <CompositeView shots={snapshot.shots} target={target} />
                      ) : (
                        <>
                          <AnalysisOptions />
                          <AnalysisGraphs shots={snapshot.shots} />
                        </>
                      )}
                    </div>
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
              <form
                className="session-dialog"
                onSubmit={(event) => void createSession(event)}
                aria-label="New session"
              >
                <div className="dialog-heading">
                  <div>
                    <span className="eyebrow">SESSION SETUP</span>
                    <h2>New session</h2>
                  </div>
                  <button
                    type="button"
                    className="close-button"
                    onClick={() => setCreating(false)}
                    aria-label="Close dialog"
                  >
                    ×
                  </button>
                </div>
                <label>
                  Session name
                  <input
                    value={title}
                    onChange={(event) => setTitle(event.target.value)}
                    required
                    maxLength={80}
                  />
                </label>
                <label>
                  Target
                  <select value={selectedTarget} onChange={(event) => setSelectedTarget(event.target.value)}>
                    {targets.map((item) => (
                      <option key={item.id} value={item.id}>
                        {item.name}
                      </option>
                    ))}
                  </select>
                </label>
                <label>Input source</label>
                <div className="input-mode-switch" role="group" aria-label="Session input source">
                  <button
                    type="button"
                    className={inputMode === 'simulator' ? 'input-mode-option active' : 'input-mode-option'}
                    aria-pressed={inputMode === 'simulator'}
                    onClick={() => setInputMode('simulator')}
                  >
                    <Radio size={15} /> Simulator
                  </button>
                  <button
                    type="button"
                    className={inputMode === 'camera' ? 'input-mode-option active' : 'input-mode-option'}
                    aria-pressed={inputMode === 'camera'}
                    onClick={() => setInputMode('camera')}
                  >
                    <Camera size={15} /> Camera
                  </button>
                </div>
                {error && (
                  <div className="dialog-error" role="alert">
                    {error}
                  </div>
                )}
                <p className="dialog-hint">
                  {inputMode === 'simulator'
                    ? 'Synthetic trace and shots for practice and evaluation.'
                    : 'Camera tracking with native threshold audio. Audio capture must be enabled; timing is approximate until A/V calibration.'}
                </p>
                <div className="dialog-actions">
                  <button
                    type="button"
                    className="button button-secondary"
                    onClick={() => setCreating(false)}
                  >
                    Cancel
                  </button>
                  <button className="button button-primary" type="submit">
                    <Plus size={16} /> Create session
                  </button>
                </div>
              </form>
            </div>
          )}
        </>
      )}
      <StatusFooter
        connected={connected}
        snapshot={snapshot}
        status={status}
        traceTrackingPct={traceTrackingPct}
        tracePoints={trace?.points ?? 0}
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
