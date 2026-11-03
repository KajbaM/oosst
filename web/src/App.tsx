import { useEffect, useRef, useState } from 'react';
import { LiveTrace } from '../pkg/oosst_wasm';
import {
  Activity,
  Camera,
  CircleDot,
  Crosshair,
  History,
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
import HistoryView from './HistoryView';
import AnalysisOptions from './AnalysisOptions';
import AnalysisGraphs from './AnalysisGraphs';
import { formatMetric, metricDefinitions, useAnalysisPreferences } from './analysisPreferences';
import type { MetricCollection } from './analysisPreferences';
import { useDisplayPreferences } from './displayPreferences';
import { formatScore } from './score';
import TargetView from './TargetView';
import type {
  AimPoint,
  CameraSettingsSnapshot,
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

export default function App() {
  const [analysisPreferences] = useAnalysisPreferences();
  const [displayPreferences] = useDisplayPreferences();
  const [liveMetrics, setLiveMetrics] = useState<MetricCollection | null>(null);
  const [liveMetricsError, setLiveMetricsError] = useState('');
  const [snapshot, setSnapshot] = useState(defaultSnapshot);
  const [targets, setTargets] = useState<{ id: string; name: string }[]>([]);
  const [target, setTarget] = useState<Target | null>(null);
  const [trace, setTrace] = useState<TraceRender | null>(null);
  const [tracePalette, setTracePalette] = useState<'oosst' | 'classic'>(() =>
    window.localStorage.getItem('oosst.v1.view.live.trace_palette') === 'classic' ? 'classic' : 'oosst',
  );
  const paletteRef = useRef(tracePalette);
  const traceRef = useRef<LiveTrace | null>(null);
  const snapshotHandler = useRef<((snapshot: Snapshot) => void) | null>(null);
  const [connected, setConnected] = useState(false);
  const [view, setView] = useState<'live' | 'settings' | 'history'>('live');
  const [historySelection, setHistorySelection] = useState<{ id: string | null; shot: number | null }>({
    id: null,
    shot: null,
  });
  const [creating, setCreating] = useState(false);
  const [title, setTitle] = useState('Practice session');
  const [inputMode, setInputMode] = useState<'simulator' | 'camera'>('simulator');
  const [selectedTarget, setSelectedTarget] = useState(defaultSnapshot.target_id);
  const [error, setError] = useState('');

  useEffect(() => {
    let active = true;
    const liveTrace = new LiveTrace();
    traceRef.current = liveTrace;
    const refreshTrace = () =>
      setTrace(JSON.parse(liveTrace.render_json(paletteRef.current === 'classic')) as TraceRender);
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
          if (traceRef.current)
            setTrace(
              JSON.parse(traceRef.current.render_json(paletteRef.current === 'classic')) as TraceRender,
            );
        }
      })
      .catch(() => {
        if (active) setTarget(null);
      });
    return () => {
      active = false;
    };
  }, [snapshot.target_id]);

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
  }, [snapshot.session_id, snapshot.status, liveShotCount, metricRevision, analysisPreferences.control_ms]);
  const metricColumns = metricDefinitions().filter((metric) =>
    analysisPreferences.visible_metrics.includes(metric.key),
  );
  const liveMetricsByNumber = new Map(liveMetrics?.rows.map((row) => [row.number, row.metrics]));
  const totalTenths = snapshot.shots.reduce((total, shot) => total + shot.score_tenths, 0);
  const average = snapshot.shots.length ? (totalTenths / snapshot.shots.length / 10).toFixed(1) : '—';
  const targetName = targets.find((item) => item.id === snapshot.target_id)?.name ?? '10 m Air Pistol';

  return (
    <main className="app-shell">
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
        </div>
      </header>

      {view === 'settings' ? (
        <CameraSettings />
      ) : view === 'history' ? (
        <HistoryView initialSessionId={historySelection.id} initialShotNumber={historySelection.shot} />
      ) : (
        <>
          <section className="session-bar">
            <div className="session-identity">
              <span className="eyebrow">LIVE TRAINING</span>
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
              <div className="panel-heading">
                <div>
                  <span className="eyebrow">AIM TRACE</span>
                  <strong>Target view</strong>
                </div>
                <label className="trace-palette-control">
                  Trace colors
                  <select
                    aria-label="Trace colors"
                    value={tracePalette}
                    disabled={displayPreferences.color_mode !== 'time'}
                    onChange={(event) => {
                      const palette = event.target.value === 'classic' ? 'classic' : 'oosst';
                      setTracePalette(palette);
                      paletteRef.current = palette;
                      window.localStorage.setItem('oosst.v1.view.live.trace_palette', palette);
                      if (traceRef.current)
                        setTrace(
                          JSON.parse(traceRef.current.render_json(palette === 'classic')) as TraceRender,
                        );
                    }}
                  >
                    <option value="oosst">OOSST default</option>
                    <option value="classic">SCATT classic</option>
                  </select>
                </label>
              </div>
              <TargetView
                target={target}
                trace={trace}
                shots={snapshot.shots}
                renderStyled={(settings, at, x, y) =>
                  traceRef.current && target
                    ? (JSON.parse(
                        traceRef.current.render_styled_json(
                          JSON.stringify(target),
                          JSON.stringify(settings),
                          paletteRef.current === 'classic',
                          x,
                          y,
                          at ?? -1,
                        ),
                      ) as TraceRender)
                    : null
                }
                renderReplay={(at) =>
                  traceRef.current
                    ? (JSON.parse(
                        traceRef.current.replay_json(paletteRef.current === 'classic', at),
                      ) as TraceRender)
                    : null
                }
              />
              <div className="target-caption">
                <span>NOMINAL COORDINATES · MM</span>
                <span>{target?.name ?? targetName}</span>
              </div>
            </div>

            <aside className="metrics-panel">
              <div className="metrics-heading">
                <span className="eyebrow">SESSION</span>
                <Activity size={17} />
              </div>
              <div className="timer-block">
                <span className="eyebrow">ACTIVE TIME</span>
                <strong>{clock(snapshot.elapsed_us)}</strong>
              </div>
              <div className="metric-row">
                <span>Shots</span>
                <strong>{snapshot.shots.length}</strong>
              </div>
              <div className="metric-row">
                <span>Integer total</span>
                <strong>{snapshot.shots.reduce((sum, shot) => sum + shot.score_int, 0)}</strong>
              </div>
              <div className="metric-row">
                <span>Decimal total</span>
                <strong>{formatScore(totalTenths)}</strong>
              </div>
              <div className="average-block">
                <span className="eyebrow">AVERAGE / SHOT</span>
                <strong>{average}</strong>
                <span className="average-unit">DECIMAL</span>
              </div>
              <div className="sim-note">
                <span className="sim-pulse" />{' '}
                {snapshot.input_mode === 'camera' ? 'CAMERA · LIVE AIM' : 'SIMULATED AIM TRACE'}{' '}
                <span>{snapshot.input_mode === 'camera' ? 'DEVICE' : '30 FPS'}</span>
              </div>
            </aside>
          </section>

          <section className="shots-section">
            <AnalysisOptions />
            {liveMetricsError && (
              <div className="calibration-warning" role="status">
                Metrics unavailable: {liveMetricsError}
              </div>
            )}
            <AnalysisGraphs shots={snapshot.shots} />
            <div className="shots-header">
              <div>
                <span className="eyebrow">SESSION LOG</span>
                <h2>
                  Shots <span>{snapshot.shots.length}</span>
                </h2>
              </div>
              {snapshot.status === 'running' && snapshot.input_mode === 'simulator' && (
                <button className="text-action" onClick={() => void command('sim.shot')}>
                  <Plus size={15} /> Add simulated shot
                </button>
              )}
            </div>
            {snapshot.shots.length ? (
              <div className="table-scroll">
                <table>
                  <thead>
                    <tr>
                      <th>NO.</th>
                      <th>SCORE</th>
                      <th>POSITION X</th>
                      <th>POSITION Y</th>
                      <th>INNER TEN</th>
                      {metricColumns.map((metric) => (
                        <th key={metric.key}>{metric.label}</th>
                      ))}
                      <th>REPLAY</th>
                    </tr>
                  </thead>
                  <tbody>
                    {[...snapshot.shots].reverse().map((shot) => (
                      <tr key={shot.number}>
                        <td className="shot-number">{String(shot.number).padStart(2, '0')}</td>
                        <td>
                          <span className="score-pill">{formatScore(shot.score_tenths)}</span>
                        </td>
                        <td>{shot.x_mm.toFixed(2)} mm</td>
                        <td>{shot.y_mm.toFixed(2)} mm</td>
                        <td>
                          {shot.inner_ten ? (
                            <span className="x-mark">X</span>
                          ) : (
                            <span className="muted">—</span>
                          )}
                        </td>
                        {metricColumns.map((metric) => (
                          <td key={metric.key}>
                            {formatMetric(liveMetricsByNumber.get(shot.number)?.[metric.key], metric.unit)}
                          </td>
                        ))}
                        <td>
                          <button
                            className="button button-secondary icon-button"
                            aria-label={`Replay shot ${shot.number}`}
                            title={`Replay shot ${shot.number}`}
                            onClick={() => {
                              setHistorySelection({ id: snapshot.session_id, shot: shot.number });
                              setView('history');
                            }}
                          >
                            <Play size={14} />
                          </button>
                        </td>
                      </tr>
                    ))}
                  </tbody>
                </table>
              </div>
            ) : (
              <div className="empty-row">
                <span className="empty-icon">
                  <Crosshair size={18} />
                </span>
                <span>
                  {snapshot.status === 'running'
                    ? 'Your first shot will appear here.'
                    : 'No shots recorded in this session.'}
                </span>
              </div>
            )}
          </section>

          <footer className="status-footer">
            <span>
              <i className={`footer-indicator ${connected ? 'active' : ''}`} />{' '}
              {connected ? 'STREAMING' : 'DISCONNECTED'}
            </span>
            <span>
              TRACE SAMPLES <strong>{trace?.points ?? 0}</strong>
            </span>
            <span className="footer-right">SIMULATED TRACE · CAMERA SHOTS USE THE SELECTED DEVICE</span>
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
