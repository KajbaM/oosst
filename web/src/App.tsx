import { memo, useEffect, useMemo, useRef, useState } from 'react';
import { LiveTrace, group_summary_json } from '../pkg/oosst_wasm';
import {
  Activity,
  Camera,
  CircleDot,
  Crosshair,
  History,
  MousePointerClick,
  Pause,
  Play,
  Plus,
  Radio,
  RotateCcw,
  Settings2,
  SkipForward,
  Square,
  Trash2,
  Undo2,
  Wifi,
  WifiOff,
} from 'lucide-react';
import { requestJson } from './api';
import CameraSettings from './CameraSettings';
import DiagnosticsView from './DiagnosticsView';
import HistoryView from './HistoryView';
import AnalysisOptions from './AnalysisOptions';
import AnalysisGraphs from './AnalysisGraphs';
import { formatMetricValue, metricDefinitions, useAnalysisPreferences } from './analysisPreferences';
import type { MetricCollection } from './analysisPreferences';
import { useTracePalette } from './displayPreferences';
import LiveGraphs from './LiveGraphs';
import LivePanel from './LivePanel';
import { formatScore } from './score';
import { settingSchema } from './settingsSchema';
import { StationStream, stationSocketUrl } from './stream';
import type { StreamStatus } from './stream';
import SessionStats from './SessionStats';
import ShotCorrection from './ShotCorrection';
import {
  DiscardToast,
  RejectedShots,
  SessionSummaryDialog,
  headlineTotals,
  shotLabel,
} from './SessionRuntime';
import TargetView from './TargetView';
import type {
  AimPoint,
  CameraSettingsSnapshot,
  LiveGraphPoint,
  LiveMetrics,
  PresetSummary,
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

interface ShotTableProps {
  shots: Shot[];
  metrics: MetricCollection | null;
  running: boolean;
  onReplay: (number: number) => void;
  /** Delete or restore a shot by engine id (FR-SES-006). */
  onEdit?: (name: 'shot.delete' | 'shot.restore', shotId: number) => void;
}

/** Session shot log; memoised so live trace frames do not re-render it. */
const ShotTable = memo(function ShotTable({ shots, metrics, running, onReplay, onEdit }: ShotTableProps) {
  const [preferences] = useAnalysisPreferences();
  const columns = metricDefinitions().filter((metric) => preferences.visible_metrics.includes(metric.key));
  const byNumber = new Map(metrics?.rows.map((row) => [row.number, row.metrics]));
  if (!shots.length)
    return (
      <div className="empty-row">
        <span className="empty-icon">
          <Crosshair size={18} />
        </span>
        <span>{running ? 'Your first shot will appear here.' : 'No shots recorded in this session.'}</span>
      </div>
    );
  return (
    <div className="table-scroll">
      <table>
        <thead>
          <tr>
            <th>NO.</th>
            <th>SCORE</th>
            <th>
              X<small>mm</small>
            </th>
            <th>
              Y<small>mm</small>
            </th>
            {columns.map((metric) => (
              <th key={metric.key} title={metric.unit ? `${metric.label} (${metric.unit})` : metric.label}>
                {metric.label}
                {metric.unit && <small>{metric.unit}</small>}
              </th>
            ))}
            <th>REPLAY</th>
            {onEdit && <th>EDIT</th>}
          </tr>
        </thead>
        <tbody>
          {[...shots].reverse().map((shot) => (
            <tr
              key={shot.number}
              className={shot.status === 'deleted' ? 'shot-deleted' : undefined}
              data-status={shot.status ?? 'valid'}
              data-kind={shot.kind ?? 'practice'}
            >
              <td className="shot-number">{shotLabel(shot)}</td>
              <td>
                <span className="score-pill">{formatScore(shot.score_tenths)}</span>
                {shot.inner_ten && <span className="x-mark">X</span>}
              </td>
              <td>{shot.x_mm.toFixed(2)}</td>
              <td>{shot.y_mm.toFixed(2)}</td>
              {columns.map((metric) => (
                <td key={metric.key}>
                  {formatMetricValue(byNumber.get(shot.number)?.[metric.key], metric.unit)}
                </td>
              ))}
              <td>
                <button
                  className="button button-secondary icon-button"
                  aria-label={`Replay shot ${shot.number}`}
                  title={`Replay shot ${shot.number}`}
                  onClick={() => onReplay(shot.number)}
                >
                  <Play size={13} />
                </button>
              </td>
              {onEdit && (
                <td>
                  {shot.status === 'deleted' ? (
                    <button
                      className="button button-secondary icon-button"
                      aria-label={`Restore shot ${shot.number}`}
                      title="Restore shot"
                      onClick={() => onEdit('shot.restore', shot.id ?? shot.number - 1)}
                    >
                      <RotateCcw size={13} />
                    </button>
                  ) : (
                    <button
                      className="button button-secondary icon-button"
                      aria-label={`Delete shot ${shot.number}`}
                      title="Delete shot"
                      onClick={() => onEdit('shot.delete', shot.id ?? shot.number - 1)}
                    >
                      <Trash2 size={13} />
                    </button>
                  )}
                </td>
              )}
            </tr>
          ))}
        </tbody>
      </table>
    </div>
  );
});

export default function App() {
  const [analysisPreferences, setAnalysisPreferences] = useAnalysisPreferences();
  const [palette] = useTracePalette();
  const [liveMetrics, setLiveMetrics] = useState<MetricCollection | null>(null);
  const [liveMetricsError, setLiveMetricsError] = useState('');
  const [snapshot, setSnapshot] = useState(defaultSnapshot);
  const [targets, setTargets] = useState<{ id: string; name: string }[]>([]);
  const [target, setTarget] = useState<Target | null>(null);
  const [liveView, setLiveView] = useState<LiveView | null>(null);
  const trace = liveView?.trace ?? null;
  const [sideTab, setSideTab] = useState<'shots' | 'stats' | 'graphs'>('shots');
  // Shot placement correction: the corrected position of the last shot.
  const [correctionPoint, setCorrectionPoint] = useState<AimPoint | null>(null);
  const paletteRef = useRef(palette);
  paletteRef.current = palette;
  const traceRef = useRef<LiveTrace | null>(null);
  const refreshRef = useRef<() => void>(() => {});
  const shotsRef = useRef<Shot[]>([]);
  const centerRef = useRef<{ x: number; y: number }>({ x: 0, y: 0 });
  const snapshotHandler = useRef<((snapshot: Snapshot) => void) | null>(null);
  const [streamStatus, setStreamStatus] = useState<StreamStatus | null>(null);
  const connected = streamStatus?.state === 'connected';
  const [view, setView] = useState<'live' | 'settings' | 'history' | 'diagnostics'>('live');
  const [historySelection, setHistorySelection] = useState<{ id: string | null; shot: number | null }>({
    id: null,
    shot: null,
  });
  const [creating, setCreating] = useState(false);
  const [presets, setPresets] = useState<PresetSummary[]>([]);
  const [presetId, setPresetId] = useState('free_training');
  const [showDeleted, setShowDeleted] = useState(false);
  const [summaryOpen, setSummaryOpen] = useState(false);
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
      // FR-SES-004: show the summary when this session ends.
      if (
        next.session_id === sessionId &&
        (status === 'running' || status === 'paused') &&
        next.status === 'ended'
      )
        setSummaryOpen(true);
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
      requestJson<PresetSummary[]>('/api/v1/presets'),
    ])
      .then(([sessionData, targetData, , traceSettings, presetData]) => {
        if (!active) return;
        setPresets(presetData);
        if (sessionId === undefined) acceptSnapshot(sessionData);
        setTargets(targetData);
        if (!receivedTraceSettings) acceptTraceSettings(traceSettings);
      })
      .catch(() => setError('Station unavailable. Start the OOSST station to connect.'));

    // oosst.v1 client (FR-NET-002, FR-NET-005): handshake, resume after a
    // reconnect, explicit gaps, clock sync and 1 Hz client.perf.
    const spikeDelay = settingSchema('display', 'spike_delay')?.default;
    const stream = new StationStream({
      url: stationSocketUrl(),
      spikeDelay: typeof spikeDelay === 'boolean' ? spikeDelay : true,
      onStatus: setStreamStatus,
      onEvent: (event: WireEvent) => {
        if (!active) return;
        if (event.type === 'aim.retract' && typeof event.data === 'object' && event.data !== null) {
          // FR-DET-009: the station marked a provisional sample as a spike. Remove it.
          const { seq } = event.data as { seq?: number };
          if (typeof seq === 'number' && liveTrace.retract_sample(seq)) refreshTrace();
        } else if (event.type === 'aim' && typeof event.data === 'object' && event.data !== null) {
          const point = event.data as AimPoint;
          if (typeof event.t_us === 'number' && typeof event.seq === 'number') {
            liveTrace.push_sample(point.x_mm, point.y_mm, event.t_us, event.seq);
            refreshTrace();
          }
        } else if (event.type === 'state' && isSnapshot(event.data)) {
          acceptSnapshot(event.data);
        } else if (event.type === 'shot.updated' && isShot(event.data)) {
          // Edits, renumbering and follow-through carry the full record.
          const updated = event.data;
          setSnapshot((current) => ({
            ...current,
            shots: current.shots.map((existing) => (existing.number === updated.number ? updated : existing)),
          }));
        } else if ((event.type === 'shot.created' || event.type === 'shot') && isShot(event.data)) {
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
      },
    });
    stream.start();
    return () => {
      active = false;
      window.cancelAnimationFrame(frame);
      stream.stop();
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

  // Deleted shots keep their row but leave the target and statistics.
  const activeShots = useMemo(
    () => snapshot.shots.filter((shot) => shot.status !== 'deleted'),
    [snapshot.shots],
  );
  // Session MPI: the absolute-ten centre of 10a0 (docs/11 §2.2 default).
  const sessionCenter = useMemo(() => {
    const group = JSON.parse(group_summary_json(JSON.stringify(activeShots))) as {
      mpi_x_mm: number | null;
      mpi_y_mm: number | null;
    };
    return { x: group.mpi_x_mm ?? 0, y: group.mpi_y_mm ?? 0 };
  }, [activeShots]);
  useEffect(() => {
    shotsRef.current = activeShots;
    centerRef.current = sessionCenter;
    refreshRef.current();
  }, [activeShots, sessionCenter]);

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
        body: JSON.stringify({ title, target_id: selectedTarget, input_mode: inputMode, preset: presetId }),
      });
      snapshotHandler.current?.(sessionData);
      setCreating(false);
    } catch (reason) {
      setError(reason instanceof Error ? reason.message : 'Could not create session.');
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
      setError(reason instanceof Error ? reason.message : 'Station command failed.');
    }
  }

  // Stable callback so the memoised shot table does not re-render per frame.
  const commandRef = useRef(command);
  commandRef.current = command;
  const editShot = useMemo(
    () => (name: 'shot.delete' | 'shot.restore', shotId: number) =>
      void commandRef.current(name, { shot_id: shotId }),
    [],
  );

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

  const lastShot = activeShots.at(-1);
  const metricRevision = lastShot
    ? Math.min(snapshot.now_us ?? snapshot.elapsed_us, lastShot.t_us + 1_500_001)
    : 0;
  const liveShotCount = snapshot.shots.length;
  useEffect(() => {
    if (!triggerNotice) return;
    const timer = window.setTimeout(() => setTriggerNotice(null), 6000);
    return () => window.clearTimeout(timer);
  }, [triggerNotice]);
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
  // Totals come from the core (FR-SCO-005); the UI only formats them.
  const totals = headlineTotals(snapshot.summary);
  const totalTenths = totals?.total_tenths ?? 0;
  const average = totals?.shots ? (totalTenths / totals.shots / 10).toFixed(1) : '—';
  const actions = snapshot.actions;
  const phaseLabel = snapshot.timer?.label ?? null;
  const remainingUs = snapshot.timer?.remaining_us ?? null;
  const targetName = targets.find((item) => item.id === snapshot.target_id)?.name ?? '10 m Air Pistol';

  return (
    <main className={view === 'live' ? 'app-shell live-mode' : 'app-shell'}>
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
          <span
            className={`connection ${connected ? 'is-online' : ''}`}
            data-stream-state={streamStatus?.state ?? 'connecting'}
            data-stream-protocol={streamStatus?.protocol ?? ''}
            data-stream-gaps={streamStatus?.gaps ?? 0}
            data-stream-reconnects={streamStatus?.reconnects ?? 0}
            data-aim-first-seq={streamStatus?.aimFirstSeq ?? ''}
            data-aim-last-seq={streamStatus?.aimLastSeq ?? ''}
            data-aim-received={streamStatus?.aimReceived ?? 0}
          >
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
        </div>
      </header>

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
                {snapshot.preset_name && <span data-testid="preset-name">{snapshot.preset_name}</span>}
                {phaseLabel && (
                  <span className="phase-label" aria-label="Current phase">
                    {phaseLabel}
                    {remainingUs !== null && ` · ${clock(remainingUs)} left`}
                  </span>
                )}
                {snapshot.preview && <span className="mode-flag">PREVIEW</span>}
                {snapshot.sighter && <span className="mode-flag">SIGHTERS</span>}
              </div>
            </div>
            <dl className="session-summary" aria-label="Session summary">
              <div>
                <dt>Time</dt>
                <dd className="summary-clock">{clock(snapshot.elapsed_us)}</dd>
              </div>
              <div>
                <dt>Shots</dt>
                <dd data-testid="summary-shots">{totals?.shots ?? 0}</dd>
              </div>
              <div>
                <dt>Total</dt>
                <dd data-testid="summary-total" data-total-tenths={totalTenths}>
                  {totals?.total_int ?? 0}
                  <small> / {formatScore(totalTenths)}</small>
                </dd>
              </div>
              <div>
                <dt>Average</dt>
                <dd className="summary-average">{average}</dd>
              </div>
            </dl>
            <div className="session-actions">
              {!snapshot.session_id || snapshot.status === 'ended' || snapshot.status === 'recovered' ? (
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
              {snapshot.status === 'created' && (
                <button className="button button-primary" onClick={() => void command('session.start')}>
                  <Play size={16} /> Start
                </button>
              )}
              {actions?.cancel && (
                <button className="button button-secondary" onClick={() => void command('session.cancel')}>
                  Cancel session
                </button>
              )}
              {actions?.undo && (snapshot.status === 'running' || snapshot.status === 'paused') && (
                <button
                  className="button button-secondary"
                  title="Delete the last valid shot (it can be restored)"
                  onClick={() => void command('shot.undo')}
                >
                  <Undo2 size={16} /> Undo shot
                </button>
              )}
              {(actions?.sighter || snapshot.sighter) && (
                <button
                  className="button button-secondary"
                  aria-pressed={Boolean(snapshot.sighter)}
                  onClick={() => void command('session.sighter', { on: !snapshot.sighter })}
                >
                  {snapshot.sighter ? 'Sighters on' : 'Sighters off'}
                </button>
              )}
              {(actions?.preview || snapshot.preview) && (
                <button
                  className="button button-secondary"
                  aria-pressed={Boolean(snapshot.preview)}
                  title="Track and show the trace without registering shots"
                  onClick={() => void command('session.preview', { on: !snapshot.preview })}
                >
                  {snapshot.preview ? 'Preview on' : 'Preview off'}
                </button>
              )}
              {actions?.next_phase && (
                <button
                  className="button button-secondary"
                  onClick={() => void command('session.phase.next')}
                >
                  <SkipForward size={16} /> Next phase
                </button>
              )}
              {(snapshot.status === 'ended' || snapshot.status === 'recovered') && (
                <button className="button button-secondary" onClick={() => setSummaryOpen(true)}>
                  Summary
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

          {snapshot.status === 'discarded' && (
            <DiscardToast snapshot={snapshot} onUndo={() => void command('session.discard.undo')} />
          )}
          {summaryOpen && snapshot.status === 'ended' && (
            <SessionSummaryDialog
              snapshot={snapshot}
              onClose={() => setSummaryOpen(false)}
              onDiscard={() => {
                if (window.confirm('Delete this session permanently? You can undo for 10 seconds.')) {
                  setSummaryOpen(false);
                  void command('session.discard', { confirm: true });
                }
              }}
            />
          )}
          {triggerNotice && (
            <div className="notice trigger-notice" role="status" aria-label="Rejected shot trigger">
              Shot trigger rejected
              {typeof triggerNotice.level === 'number'
                ? ` (${triggerNotice.level.toFixed(1)} dBFS)`
                : ''}: {triggerNotice.reason}
              <button onClick={() => setTriggerNotice(null)} aria-label="Dismiss trigger message">
                ×
              </button>
            </div>
          )}
          {error && (
            <div className="notice" role="status">
              {error}
              <button onClick={() => setError('')} aria-label="Dismiss message">
                ×
              </button>
            </div>
          )}

          <section className="live-grid">
            <div className="target-panel">
              {correctionPoint && lastShot && target && (
                <ShotCorrection
                  target={target}
                  shots={activeShots}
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
                shots={activeShots}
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
              />
            </div>

            <aside className="live-side">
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
                    Shots <span>{activeShots.length}</span>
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
                  {snapshot.status === 'running' && snapshot.input_mode === 'simulator' && (
                    <button className="text-action" onClick={() => void command('sim.shot')}>
                      <Plus size={14} /> Add simulated shot
                    </button>
                  )}
                </div>
                {liveMetricsError && (
                  <div className="calibration-warning" role="status">
                    Metrics unavailable: {liveMetricsError}
                  </div>
                )}
                <div className="side-tab-body">
                  {sideTab === 'shots' ? (
                    <>
                      <label className="show-deleted">
                        <input
                          type="checkbox"
                          checked={showDeleted}
                          onChange={(event) => setShowDeleted(event.target.checked)}
                        />{' '}
                        Show deleted
                      </label>
                      <RejectedShots
                        events={snapshot.sound_events ?? []}
                        onPromote={(id) => void command('shot.promote', { sound_event_id: id })}
                      />
                      <ShotTable
                        shots={showDeleted ? snapshot.shots : activeShots}
                        onEdit={snapshot.session_id ? editShot : undefined}
                        metrics={liveMetrics}
                        running={snapshot.status === 'running'}
                        onReplay={(number) => {
                          setHistorySelection({ id: snapshot.session_id, shot: number });
                          setView('history');
                        }}
                      />
                    </>
                  ) : sideTab === 'stats' ? (
                    <SessionStats
                      shots={activeShots}
                      metrics={liveMetrics}
                      onShot={(number) => {
                        setHistorySelection({ id: snapshot.session_id, shot: number });
                        setView('history');
                      }}
                    />
                  ) : (
                    <>
                      <AnalysisOptions />
                      <AnalysisGraphs shots={activeShots} />
                    </>
                  )}
                </div>
              </section>
            </aside>
          </section>

          <footer className="status-footer">
            <span>
              <i className={`footer-indicator ${connected ? 'active' : ''}`} />{' '}
              {connected
                ? 'STREAMING'
                : streamStatus?.state === 'reconnecting'
                  ? 'RECONNECTING'
                  : 'DISCONNECTED'}
            </span>
            {connected && streamStatus?.e2eP50Ms != null && (
              <span title="Live latency from sample time to this screen (p50 / p95), docs/17 §3.8">
                LATENCY{' '}
                <strong>
                  {Math.round(streamStatus.e2eP50Ms)} /{' '}
                  {Math.round(streamStatus.e2eP95Ms ?? streamStatus.e2eP50Ms)} ms
                </strong>
              </span>
            )}
            <span>
              TRACE SAMPLES <strong>{trace?.points ?? 0}</strong>
            </span>
            <span className="footer-right">
              {snapshot.input_mode === 'camera' ? 'CAMERA · LIVE AIM' : 'SIMULATED AIM TRACE · 30 FPS'}
            </span>
          </footer>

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
                  Mode
                  <select
                    aria-label="Session preset"
                    value={presetId}
                    onChange={(event) => setPresetId(event.target.value)}
                  >
                    {(presets.length ? presets : [{ id: 'free_training', name: 'Free training' }]).map(
                      (item) => (
                        <option key={item.id} value={item.id}>
                          {item.name}
                        </option>
                      ),
                    )}
                  </select>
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
    </main>
  );
}
