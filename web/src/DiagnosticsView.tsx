import { useEffect, useMemo, useState, type ReactNode } from 'react';
import { Activity, Clipboard, ClipboardCheck } from 'lucide-react';
import { core_version } from '../pkg/oosst_wasm';
import { requestJson } from './api';
import {
  audioHealth,
  cameraHealth,
  formatBytes,
  formatDuration,
  historyHealth,
  sessionHealth,
  settingsHealth,
  stationHealth,
  streamHealth,
  type Assessment,
  type StationDiagnostics,
} from './diagnostics';
import SimulatorControls from './SimulatorControls';
import './DiagnosticsView.css';

const POLL_MS = 1000;

function wasmCoreVersion(): string | null {
  try {
    return core_version();
  } catch {
    return null;
  }
}

function browserInfo() {
  return {
    user_agent: navigator.userAgent,
    language: navigator.language,
    device_pixel_ratio: window.devicePixelRatio,
    viewport: `${window.innerWidth}×${window.innerHeight}`,
    wasm_core_version: wasmCoreVersion(),
  };
}

function Badge({ assessment }: { assessment: Assessment }) {
  return (
    <span className={`diag-badge diag-${assessment.health}`} title={assessment.note}>
      {assessment.health.toUpperCase()}
    </span>
  );
}

function Section({
  title,
  assessment,
  children,
}: {
  title: string;
  assessment: Assessment;
  children: ReactNode;
}) {
  return (
    <section className="diag-section" aria-label={`${title} diagnostics`}>
      <header>
        <h2>{title}</h2>
        <Badge assessment={assessment} />
      </header>
      {assessment.health !== 'ok' && <p className="diag-note">{assessment.note}</p>}
      <dl>{children}</dl>
    </section>
  );
}

function Row({ label, value }: { label: string; value: ReactNode }) {
  return (
    <>
      <dt>{label}</dt>
      <dd>{value ?? '--'}</dd>
    </>
  );
}

const fixed = (value: number | undefined, digits = 1) =>
  value === undefined || !Number.isFinite(value) ? '--' : value.toFixed(digits);

/**
 * Station health overview (docs/14 §11, FR-SET-010 partial). With
 * `simulatorControls`, a station with simulated devices also shows the
 * dev-mode simulator controls (FR-SIM-003).
 */
export default function DiagnosticsView({ simulatorControls = false }: { simulatorControls?: boolean }) {
  const [doc, setDoc] = useState<StationDiagnostics | null>(null);
  const [error, setError] = useState('');
  const [copyState, setCopyState] = useState<'idle' | 'copied' | 'failed'>('idle');
  const browser = useMemo(browserInfo, []);

  useEffect(() => {
    let active = true;
    let timer: number | undefined;
    async function poll() {
      try {
        const next = await requestJson<StationDiagnostics>('/api/v1/diagnostics');
        if (!active) return;
        setDoc(next);
        setError('');
      } catch (reason) {
        if (active)
          setError(reason instanceof Error ? reason.message : 'Station diagnostics are unavailable.');
      } finally {
        if (active) timer = window.setTimeout(() => void poll(), POLL_MS);
      }
    }
    void poll();
    return () => {
      active = false;
      window.clearTimeout(timer);
    };
  }, []);

  async function copy() {
    const text = JSON.stringify({ station: doc, browser, copied_at: new Date().toISOString() }, null, 2);
    try {
      await navigator.clipboard.writeText(text);
      setCopyState('copied');
    } catch {
      setCopyState('failed');
    }
    window.setTimeout(() => setCopyState('idle'), 2000);
  }

  const session = doc?.session;
  const performance = doc?.camera.performance;
  const history = doc?.history;
  const audio = doc?.audio;

  return (
    <main className="settings-page diagnostics-page">
      <header className="settings-page-heading">
        <div>
          <span className="eyebrow">STATION HEALTH</span>
          <h1>Diagnostics</h1>
          <p>Live counters from the station, refreshed every second. Drops and errors are never hidden.</p>
        </div>
        <button className="button button-secondary" onClick={() => void copy()} disabled={!doc}>
          {copyState === 'copied' ? <ClipboardCheck size={15} /> : <Clipboard size={15} />}
          {copyState === 'copied' ? 'Copied' : copyState === 'failed' ? 'Copy failed' : 'Copy diagnostics'}
        </button>
      </header>
      {error && (
        <div className="settings-warning" role="alert">
          {doc ? `Showing the last snapshot; ${error}` : error}
        </div>
      )}
      {!doc && !error && (
        <p className="settings-empty">
          <Activity size={14} /> Loading diagnostics…
        </p>
      )}
      {doc && (
        <div className="diag-grid">
          {simulatorControls && <SimulatorControls doc={doc} />}
          <Section title="Station" assessment={stationHealth(doc, browser.wasm_core_version)}>
            <Row label="Version" value={doc.station.version} />
            <Row label="Core" value={doc.station.core_version} />
            <Row label="Build" value={doc.station.build_profile} />
            <Row label="Platform" value={`${doc.station.os} / ${doc.station.arch}`} />
            <Row label="Uptime" value={formatDuration(doc.station.uptime_s)} />
          </Section>

          <Section title="Session" assessment={sessionHealth(doc)}>
            {session?.available ? (
              <>
                <Row label="Status" value={session.status} />
                <Row label="Input" value={session.input_mode} />
                <Row label="Shots" value={session.shots} />
                <Row label="Aim events" value={session.aim_events} />
                <Row label="Trace points pending" value={session.trace_points_pending} />
                <Row label="Recording" value={session.recording ? 'yes' : 'no'} />
                <Row label="Actor queue lost" value={session.internal_lagged_events} />
              </>
            ) : (
              <Row label="Actor" value="unavailable" />
            )}
          </Section>

          <Section title="Live stream" assessment={streamHealth(doc)}>
            <Row label="Clients" value={doc.stream.clients_connected} />
            <Row label="Connections" value={doc.stream.connections_total} />
            <Row label="Broadcast" value={doc.stream.events_broadcast} />
            <Row label="Sent" value={doc.stream.events_sent} />
            <Row label="Lag events" value={`${doc.stream.lagged_events} (${doc.stream.lag_occurrences}×)`} />
            {doc.stream.hub && <Row label="Gaps sent" value={doc.stream.hub.gaps} />}
            {doc.security && (
              <Row
                label="Refused host / origin"
                value={`${doc.security.rejected_host} / ${doc.security.rejected_origin}`}
              />
            )}
            {doc.stream.hub?.clients.map((client, index) => (
              <Row
                key={`${client.client_id}-${index}`}
                label={client.client_name || client.client_id || `Client ${index + 1}`}
                value={
                  client.perf
                    ? `latency ${fixed(client.perf.e2e_p50_ms, 0)} / ${fixed(client.perf.e2e_p95_ms, 0)} ms, rtt ${fixed(client.perf.rtt_ms)} ms, ${fixed(client.perf.render_fps, 0)} fps`
                    : 'no client.perf yet'
                }
              />
            ))}
          </Section>

          <Section title="Camera" assessment={cameraHealth(doc)}>
            <Row label="Device" value={doc.camera.selected_device_id ?? 'none'} />
            {performance && (
              <>
                <Row
                  label="FPS cap / vis / prev"
                  value={`${fixed(performance.capture_fps)} / ${fixed(performance.processing_fps)} / ${fixed(performance.preview_fps)}`}
                />
                <Row label="Processing" value={`${performance.processing_mean_us} µs`} />
                <Row label="Pipeline drops" value={performance.pipeline_drops} />
                <Row label="Driver gaps" value={performance.driver_gaps} />
                <Row label="Decode errors" value={performance.decode_errors} />
                <Row label="Arrival-time frames" value={performance.timestamp_fallbacks ?? 0} />
                <Row label="Exposure unknown" value={performance.exposure_unknown ?? 0} />
                <Row label="Backpressure" value={performance.backpressure_drops} />
                {performance.tracker &&
                  Object.entries(performance.tracker).map(([key, value]) => (
                    <Row key={key} label={`Tracker ${key.replace(/_/g, ' ')}`} value={value} />
                  ))}
              </>
            )}
          </Section>

          <Section title="Audio" assessment={audioHealth(doc)}>
            <Row label="Running" value={audio?.running ? 'yes' : 'no'} />
            <Row label="Sample rate" value={audio?.sample_rate ? `${audio.sample_rate} Hz` : '--'} />
            <Row label="Dropped samples" value={audio?.dropped_samples ?? 0} />
            <Row label="Candidates" value={audio?.candidates ?? 0} />
            <Row label="Event overruns" value={audio?.event_overruns ?? 0} />
            <Row
              label="Last decision"
              value={
                audio?.last_event
                  ? `${audio.last_event.accepted ? 'accepted' : 'rejected'} · ${audio.last_event.reason}`
                  : '--'
              }
            />
          </Section>

          <Section title="History" assessment={historyHealth(doc)}>
            {history?.available ? (
              <>
                <Row label="Path" value={<code>{history.path}</code>} />
                <Row
                  label="Size"
                  value={`${formatBytes(history.size_bytes)} + WAL ${formatBytes(history.wal_bytes)}`}
                />
                <Row label="Queued writes" value={history.queued} />
                <Row label="Commits" value={history.commits} />
                <Row label="Failed commits" value={history.errors} />
                <Row
                  label="Last commit"
                  value={
                    history.last_commit_unix_ms
                      ? new Date(history.last_commit_unix_ms).toLocaleTimeString()
                      : '--'
                  }
                />
              </>
            ) : (
              <Row label="Database" value="unavailable" />
            )}
          </Section>

          <Section title="Settings" assessment={settingsHealth(doc)}>
            <Row label="App settings" value={doc.settings.app_load_error ?? 'loaded'} />
            <Row label="Camera settings" value={doc.settings.camera_load_error ?? 'loaded'} />
          </Section>

          <Section title="Browser" assessment={{ health: 'ok', note: 'OK' }}>
            <Row label="WASM core" value={browser.wasm_core_version ?? 'unavailable'} />
            <Row label="Pixel ratio" value={browser.device_pixel_ratio} />
            <Row label="Viewport" value={browser.viewport} />
            <Row label="Language" value={browser.language} />
            <Row label="User agent" value={<code>{browser.user_agent}</code>} />
          </Section>
        </div>
      )}
    </main>
  );
}
