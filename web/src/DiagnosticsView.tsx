import { useMemo, useState, type ReactNode } from 'react';
import { Activity, Clipboard, ClipboardCheck, Download } from 'lucide-react';
import { core_version } from '../pkg/oosst_wasm';
import {
  audioHealth,
  cameraHealth,
  formatBytes,
  formatDuration,
  historyHealth,
  logHealth,
  sessionHealth,
  settingsHealth,
  stationHealth,
  streamHealth,
  type Assessment,
  type StationDiagnostics,
} from './diagnostics';
import AboutSection from './AboutSection';
import CameraImages from './CameraImages';
import SimulatorControls from './SimulatorControls';
import './DiagnosticsView.css';
import { storageAvailable } from './browserStorage';
import { copyText } from './clipboard';
import { t } from './i18n';
import { inputText, statusText } from './sessionWords';
import { UiModeSwitch, useUiMode } from './uiMode';
import { useLoad } from './useLoad';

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
    storage_available: storageAvailable(),
    user_agent: navigator.userAgent,
    language: navigator.language,
    wasm_core_version: wasmCoreVersion(),
  };
}

/** The values that change while the page is open, for example after a turn of a tablet. */
function windowInfo() {
  return {
    device_pixel_ratio: window.devicePixelRatio,
    viewport: `${window.innerWidth}×${window.innerHeight}`,
  };
}

function Badge({ assessment }: { assessment: Assessment }) {
  return (
    <span className={`diag-badge diag-${assessment.health}`} title={assessment.note}>
      {assessment.health.toUpperCase()}
    </span>
  );
}

/**
 * One card of the view. The list holds only `dt` and `dd` pairs, so that the
 * value column keeps its width; a warning goes below the list (FR-SET-010).
 * The simple mode hides a `technical` card while its health is OK (FR-UI-008).
 */
function Section({
  title,
  assessment,
  children,
  warning,
  technical = false,
}: {
  title: string;
  assessment: Assessment;
  children: ReactNode;
  warning?: ReactNode;
  technical?: boolean;
}) {
  const [mode] = useUiMode();
  if (technical && mode === 'simple' && assessment.health === 'ok') return null;
  return (
    <section className="diag-section" aria-label={t('diagnostics.sectionLabel', { title })}>
      <header>
        <h2>{title}</h2>
        <Badge assessment={assessment} />
      </header>
      {assessment.health !== 'ok' && <p className="diag-note">{assessment.note}</p>}
      <dl>{children}</dl>
      {warning}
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
export default function DiagnosticsView({
  simulatorControls = false,
  bundle = false,
}: {
  simulatorControls?: boolean;
  /** The owner downloads the diagnostics bundle (FR-DATA-008). */
  bundle?: boolean;
}) {
  const { data: doc, error } = useLoad<StationDiagnostics>('/api/v1/diagnostics', { pollMs: POLL_MS });
  const [copyState, setCopyState] = useState<'idle' | 'copied' | 'failed'>('idle');
  const fixedInfo = useMemo(() => browserInfo(), []);
  const browser = { ...fixedInfo, ...windowInfo() };
  const [mode] = useUiMode();

  async function copy() {
    const text = JSON.stringify({ station: doc, browser, copied_at: new Date().toISOString() }, null, 2);
    setCopyState((await copyText(text)) ? 'copied' : 'failed');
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
          <h1>{t('diagnostics.title')}</h1>
          <p>{t('diagnostics.liveCountersStationRefreshed')}</p>
        </div>
        <div className="settings-page-actions">
          <button className="button button-secondary" onClick={() => void copy()} disabled={!doc}>
            {copyState === 'copied' ? <ClipboardCheck size={15} /> : <Clipboard size={15} />}
            {copyState === 'copied'
              ? t('diagnostics.copied')
              : copyState === 'failed'
                ? t('diagnostics.copyFailed')
                : t('diagnostics.copyDiagnostics')}
          </button>
          {bundle && (
            <a className="button button-secondary" href="/api/v1/diagnostics/bundle" download>
              <Download size={15} /> {t('diagnostics.downloadBundle')}
            </a>
          )}
          <UiModeSwitch />
        </div>
      </header>
      {error && (
        <div className="settings-warning" role="alert">
          {doc ? t('diagnostics.showingLastSnapshot', { error }) : error}
        </div>
      )}
      {!doc && !error && (
        <p className="settings-empty">
          <Activity size={14} /> {t('diagnostics.loadingDiagnostics')}
        </p>
      )}
      {doc && (
        <div className="diag-grid">
          {simulatorControls && mode === 'advanced' && <SimulatorControls doc={doc} />}
          <Section
            title={t('diagnostics.station')}
            assessment={stationHealth(doc, browser.wasm_core_version)}
            warning={
              doc.station.permissions?.hint && (
                <p className="settings-warning" role="alert" data-testid="permission-hint">
                  {t('diagnostics.permissionHint', { hint: doc.station.permissions.hint })}
                </p>
              )
            }
          >
            {/* The versions are in About only. */}
            <Row label={t('diagnostics.build')} value={doc.station.build_profile} />
            <Row label={t('diagnostics.platform')} value={`${doc.station.os} / ${doc.station.arch}`} />
            <Row label={t('diagnostics.uptime')} value={formatDuration(doc.station.uptime_s)} />
          </Section>

          <Section title={t('diagnostics.session')} assessment={sessionHealth(doc)} technical>
            {session?.available ? (
              <>
                <Row label={t('diagnostics.status')} value={statusText(session.status)} />
                <Row label={t('diagnostics.input')} value={inputText(session.input_mode)} />
                <Row label={t('diagnostics.shots')} value={session.shots} />
                <Row label={t('diagnostics.aimEvents')} value={session.aim_events} />
                <Row label={t('diagnostics.tracePointsPending')} value={session.trace_points_pending} />
                <Row
                  label={t('diagnostics.recording')}
                  value={session.recording ? t('diagnostics.yes') : t('diagnostics.no')}
                />
                <Row label={t('diagnostics.actorQueueLost')} value={session.internal_lagged_events} />
              </>
            ) : (
              <Row label={t('diagnostics.actor')} value={t('diagnostics.unavailable')} />
            )}
          </Section>

          <Section title={t('diagnostics.liveStream')} assessment={streamHealth(doc)} technical>
            <Row label={t('diagnostics.clients')} value={doc.stream.clients_connected} />
            <Row label={t('diagnostics.connections')} value={doc.stream.connections_total} />
            <Row label={t('diagnostics.broadcast')} value={doc.stream.events_broadcast} />
            <Row label={t('diagnostics.sent')} value={doc.stream.events_sent} />
            <Row
              label={t('diagnostics.lagEvents')}
              value={`${doc.stream.lagged_events} (${doc.stream.lag_occurrences}×)`}
            />
            {doc.stream.hub && <Row label={t('diagnostics.gapsSent')} value={doc.stream.hub.gaps} />}
            {doc.security && (
              <Row
                label={t('diagnostics.refusedHostOrigin')}
                value={`${doc.security.rejected_host} / ${doc.security.rejected_origin}`}
              />
            )}
            {doc.stream.hub?.clients.map((client, index) => (
              <Row
                key={`${client.client_id}-${index}`}
                label={
                  client.client_name ||
                  client.client_id ||
                  t('diagnostics.clientNumber', { value: index + 1 })
                }
                value={
                  client.perf
                    ? t('diagnostics.clientPerf', {
                        p50: fixed(client.perf.e2e_p50_ms, 0),
                        p95: fixed(client.perf.e2e_p95_ms, 0),
                        rtt: fixed(client.perf.rtt_ms),
                        fps: fixed(client.perf.render_fps, 0),
                      })
                    : t('diagnostics.noClientPerfYet')
                }
              />
            ))}
          </Section>

          <Section title={t('diagnostics.camera')} assessment={cameraHealth(doc)}>
            <Row
              label={t('diagnostics.device')}
              value={doc.camera.selected_device_id ?? t('diagnostics.none')}
            />
            {performance && (
              <>
                <Row
                  label={t('diagnostics.fpsCapVisPrev')}
                  value={`${fixed(performance.capture_fps)} / ${fixed(performance.processing_fps)} / ${fixed(performance.preview_fps)}`}
                />
                <Row
                  label={t('diagnostics.processing')}
                  value={t('unit.usValue', { value: performance.processing_mean_us })}
                />
                <Row label={t('diagnostics.decodeHelpers')} value={performance.decode_helpers ?? 0} />
                <Row label={t('diagnostics.pipelineDrops')} value={performance.pipeline_drops} />
                <Row label={t('diagnostics.driverGaps')} value={performance.driver_gaps} />
                <Row label={t('diagnostics.decodeErrors')} value={performance.decode_errors} />
                {performance.damage?.reason && (
                  <Row label={t('diagnostics.damageReason')} value={performance.damage.reason} />
                )}
                <Row
                  label={t('diagnostics.arrivalTimeFrames')}
                  value={performance.timestamp_fallbacks ?? 0}
                />
                <Row label={t('diagnostics.exposureUnknown')} value={performance.exposure_unknown ?? 0} />
                <Row label={t('diagnostics.backpressure')} value={performance.backpressure_drops} />
                {performance.tracker &&
                  Object.entries(performance.tracker).map(([key, value]) => (
                    <Row
                      key={key}
                      label={t('diagnostics.tracker', { key: key.replace(/_/g, ' ') })}
                      value={value}
                    />
                  ))}
              </>
            )}
          </Section>

          <Section title={t('diagnostics.audio')} assessment={audioHealth(doc)}>
            <Row
              label={t('diagnostics.running')}
              value={audio?.running ? t('diagnostics.yes') : t('diagnostics.no')}
            />
            <Row
              label={t('diagnostics.sampleRate')}
              value={audio?.sample_rate ? t('unit.hzValue', { value: audio.sample_rate }) : '--'}
            />
            <Row label={t('diagnostics.droppedSamples')} value={audio?.dropped_samples ?? 0} />
            <Row label={t('diagnostics.inputOverruns')} value={audio?.input_overruns ?? '--'} />
            <Row label={t('diagnostics.clockRestarts')} value={audio?.clock?.resyncs ?? '--'} />
            <Row label={t('diagnostics.candidates')} value={audio?.candidates ?? 0} />
            <Row label={t('diagnostics.eventOverruns')} value={audio?.event_overruns ?? 0} />
            <Row
              label={t('diagnostics.lastDecision')}
              value={
                audio?.last_event
                  ? t('diagnostics.lastDecisionValue', {
                      decision: audio.last_event.accepted
                        ? t('diagnostics.accepted')
                        : t('diagnostics.rejected'),
                      reason: audio.last_event.reason,
                    })
                  : '--'
              }
            />
          </Section>

          <Section title={t('diagnostics.history')} assessment={historyHealth(doc)}>
            {history?.available ? (
              <>
                <Row label={t('diagnostics.path')} value={<code>{history.path}</code>} />
                <Row
                  label={t('diagnostics.size')}
                  value={t('diagnostics.wal', {
                    formatBytes: formatBytes(history.size_bytes),
                    formatBytes2: formatBytes(history.wal_bytes),
                  })}
                />
                <Row label={t('diagnostics.queuedWrites')} value={history.queued} />
                <Row label={t('diagnostics.commits')} value={history.commits} />
                <Row label={t('diagnostics.failedCommits2')} value={history.errors} />
                <Row
                  label={t('diagnostics.lastCommit')}
                  value={
                    history.last_commit_unix_ms
                      ? new Date(history.last_commit_unix_ms).toLocaleTimeString()
                      : '--'
                  }
                />
              </>
            ) : (
              <Row label={t('diagnostics.database')} value={t('diagnostics.unavailable')} />
            )}
          </Section>

          <Section title={t('diagnostics.settings')} assessment={settingsHealth(doc)}>
            <Row
              label={t('diagnostics.appSettings')}
              value={doc.settings.app_load_error ?? t('diagnostics.loaded')}
            />
            <Row
              label={t('diagnostics.cameraSettings')}
              value={doc.settings.camera_load_error ?? t('diagnostics.loaded')}
            />
          </Section>

          {doc.station.log && (
            <Section title={t('diagnostics.log')} assessment={logHealth(doc.station.log)} technical>
              <Row
                label={t('diagnostics.logFile')}
                value={doc.station.log.file && <code>{doc.station.log.file}</code>}
              />
              <Row label={t('diagnostics.size')} value={formatBytes(doc.station.log.bytes)} />
              <Row label={t('diagnostics.lostLines')} value={doc.station.log.lost_lines} />
            </Section>
          )}

          <Section
            title={t('diagnostics.browser')}
            assessment={
              browser.storage_available
                ? { health: 'ok', note: t('diagnostics.ok') }
                : { health: 'warn', note: t('diagnostics.storageBlocked') }
            }
            technical
          >
            <Row
              label={t('diagnostics.wasmCore')}
              value={browser.wasm_core_version ?? t('diagnostics.unavailable')}
            />
            <Row label={t('diagnostics.pixelRatio')} value={browser.device_pixel_ratio} />
            <Row label={t('diagnostics.viewport')} value={browser.viewport} />
            <Row label={t('diagnostics.language')} value={browser.language} />
            <Row
              label={t('diagnostics.browserStorage')}
              value={t(browser.storage_available ? 'diagnostics.storageOk' : 'diagnostics.storageBlocked')}
            />
            <Row label={t('diagnostics.userAgent')} value={<code>{browser.user_agent}</code>} />
          </Section>
          {bundle && <CameraImages />}
          <AboutSection />
        </div>
      )}
    </main>
  );
}
