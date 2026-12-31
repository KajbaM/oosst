import type { CameraDamage, CameraOverload, CameraRate, DeviceLinkState } from './types';
import { t } from './i18n';
import { statusText } from './sessionWords';

/** `GET /api/v1/diagnostics` document (`oosst.diagnostics.v1`). */
export interface StationDiagnostics {
  schema: string;
  generated_unix_ms: number;
  station: {
    version: string;
    core_version: string;
    build_profile: string;
    os: string;
    arch: string;
    uptime_s: number;
    /** The log files (FR-DATA-010); absent in older station builds. */
    log?: LogFileState | null;
    /** Device groups on Linux (NFR-INST-005); null elsewhere. */
    permissions?: {
      video: boolean | null;
      audio: boolean | null;
      missing: string[];
      hint: string | null;
    } | null;
  };
  session:
    | {
        available: true;
        session_id: string | null;
        status: string;
        input_mode: string;
        elapsed_us: number;
        shots: number;
        trace_points_pending: number;
        recording: boolean;
        aim_events: number;
        shot_events: number;
        state_events: number;
        events_broadcast: number;
        internal_lagged_events: number;
      }
    | { available: false; error: string };
  stream: {
    clients_connected: number;
    connections_total: number;
    subscribers: number;
    events_sent: number;
    lag_occurrences: number;
    lagged_events: number;
    events_broadcast: number | null;
    /** Stream hub (FR-NET-002); absent in older station builds. */
    hub?: StreamHubDiagnostics;
  };
  /** Origin/Host rejections (FR-NET-009). */
  security?: { rejected_host: number; rejected_origin: number };
  camera: {
    selected_device_id: string | null;
    performance: CameraPerformance | null;
    /** Connection state (FR-CAP-008); absent in older station builds. */
    link?: DeviceLinkState;
  };
  audio: AudioDiagnostics;
  history:
    | {
        available: true;
        path: string;
        size_bytes: number | null;
        wal_bytes: number | null;
        queued: number;
        commits: number;
        errors: number;
        last_commit_unix_ms: number | null;
        last_error: string | null;
        /** The current storage problem; `null` after the next good write (NFR-REL-011). */
        problem: string | null;
      }
    | { available: false };
  settings: { app_load_error: string | null; camera_load_error: string | null };
  /** Simulated devices of `--simulate` (FR-CAP-011); null or absent with real devices. */
  simulator?: SimulatorStatus | null;
}

/** The log files of the station (FR-DATA-010). */
export interface LogFileState {
  file: string | null;
  bytes: number;
  lost_lines: number;
  /** The error of the last write, or null. */
  error: string | null;
}

/** `GET /api/v1/simulator` and the diagnostics `simulator` block (docs/19 §4). */
export interface SimulatorStatus {
  active: boolean;
  scenario: {
    name: string;
    path: string;
    seed: number;
    duration_s: number;
    target_id: string;
    shots: number;
  };
  now_us: number;
  phase: string;
  /** The number of scenario and injected events. */
  events?: number;
  camera: {
    id: string;
    connected: boolean;
    frames_delivered: number;
    frames_dropped: number;
    frames_late: number;
    disconnects?: number;
  };
  microphone: {
    id: string;
    connected?: boolean;
    disconnects?: number;
    dropout: boolean;
    periods: number;
    samples_lost: number;
  };
}

/** One connected WebSocket client with its last `client.perf` (FR-NET-005). */
export interface StreamClientDiagnostics {
  /** Null for a coach or a viewer: only the owner sees who is connected (docs/17 §2). */
  client_id: string | null;
  client_name: string | null;
  connected_s: number;
  queued: number;
  sent: number;
  dropped: number;
  gaps: number;
  perf: Partial<Record<'e2e_p50_ms' | 'e2e_p95_ms' | 'render_fps' | 'rtt_ms' | 'offset_ms', number>> | null;
  perf_age_s: number | null;
}

export interface StreamHubDiagnostics {
  epoch: string;
  dropped_events: number;
  gaps: number;
  hub_lagged_events: number;
  retract_unmatched: number;
  clients: StreamClientDiagnostics[];
}

export interface CameraPerformance {
  running: boolean;
  elapsed_s: number;
  captured: number;
  processed: number;
  capture_fps: number;
  processing_fps: number;
  preview_fps: number;
  processing_mean_us: number;
  /** Threads that help the vision thread with the decode (NFR-PERF-018). */
  decode_helpers?: number;
  detections: number;
  tracker: Record<string, number> | null;
  driver_gaps: number;
  pipeline_drops: number;
  decode_errors: number;
  /** The damaged frames of the last 5 s (FR-CAP-013). */
  damage?: CameraDamage | null;
  /** The frames that this computer did not process in the last 5 s (FR-CAP-016). */
  overload?: CameraOverload | null;
  /** Frames timed by the arrival time: no usable driver timestamp (FR-CAP-003). */
  timestamp_fallbacks?: number;
  /** Frames timed without the mid-exposure correction: exposure not known (FR-CAP-003). */
  exposure_unknown?: number;
  preview_errors: number;
  backpressure_drops: number;
  preview_superseded: number;
  /** Requested and delivered rate (FR-CAP-012). */
  rate?: CameraRate;
  error?: string | null;
}

/** The opened audio input and why the station chose it (FR-CAP-009). */
export interface OpenedInput {
  id: string;
  name: string;
  reason: string;
  /** The microphone that the system uses for its default input (FR-CAP-014). */
  device?: { id: string; name: string } | null;
  /** The microphone at the start of the capture, when the system uses another one now. */
  moved_from?: { id: string; name: string } | null;
}

export interface AudioDiagnostics {
  running: boolean;
  /** The user stopped the capture, so a session does not open it (FR-CAP-009). */
  stopped_by_user?: boolean;
  sample_rate?: number;
  captured_samples?: number;
  dropped_samples?: number;
  /** How often the sound card dropped sound; null when the system does not tell it. */
  input_overruns?: number | null;
  candidates?: number;
  event_overruns?: number;
  level_dbfs?: number;
  peak_hold_dbfs?: number;
  max_dbfs?: number;
  error?: string | null;
  last_event?: { accepted: boolean; reason: string } | null;
  /** Connection state (FR-CAP-008); absent in older station builds. */
  link?: DeviceLinkState;
  /** The opened input and why it was chosen (FR-CAP-009). */
  input?: OpenedInput | null;
  /** The audio clock model (FR-CAP-010). */
  clock?: { resyncs: number; outliers: number; pairs: number } | null;
}

export type Health = 'ok' | 'warn' | 'error' | 'idle';

export interface Assessment {
  health: Health;
  note: string;
}

const ok = (note = t('diagnostics.ok')): Assessment => ({ health: 'ok', note });

export function sessionHealth(doc: StationDiagnostics): Assessment {
  const session = doc.session;
  if (!session.available) return { health: 'error', note: session.error };
  if (session.internal_lagged_events > 0) {
    return {
      health: 'warn',
      note: t('diagnostics.eventsLostActor', { internal_lagged_events: session.internal_lagged_events }),
    };
  }
  return ok(statusText(session.status).toUpperCase());
}

export function streamHealth(doc: StationDiagnostics): Assessment {
  if (doc.stream.lagged_events > 0) {
    return {
      health: 'warn',
      note: t('diagnostics.eventsSkippedSlowClients', { lagged_events: doc.stream.lagged_events }),
    };
  }
  return ok(
    doc.stream.clients_connected === 1
      ? t('diagnostics.clientOne', { count: doc.stream.clients_connected })
      : t('diagnostics.clientMany', { count: doc.stream.clients_connected }),
  );
}

/** Drop and error counters of the camera pipeline (A10). */
export function cameraDrops(performance: CameraPerformance): number {
  return (
    performance.pipeline_drops +
    performance.decode_errors +
    performance.driver_gaps +
    performance.backpressure_drops +
    performance.preview_errors
  );
}

export function cameraHealth(doc: StationDiagnostics): Assessment {
  if (!doc.camera.selected_device_id) return { health: 'idle', note: t('diagnostics.noCameraSelected') };
  const link = doc.camera.link;
  if (link?.status === 'lost') {
    return {
      health: 'error',
      note: t('diagnostics.reconnecting', { value: link.last_error ?? t('diagnostics.cameraLost') }),
    };
  }
  if (link?.present === false) return { health: 'warn', note: t('diagnostics.cameraDisconnected') };
  const performance = doc.camera.performance;
  if (!performance) return { health: 'idle', note: t('diagnostics.pipelineNotStarted') };
  const drops = cameraDrops(performance);
  if (drops > 0) return { health: 'warn', note: t('diagnostics.dropsErrors', { drops }) };
  return performance.running
    ? ok(t('diagnostics.runningCaps'))
    : { health: 'idle', note: t('diagnostics.stopped') };
}

export function audioHealth(doc: StationDiagnostics): Assessment {
  const audio = doc.audio;
  if (audio.link?.status === 'lost') {
    return {
      health: 'error',
      note: t('diagnostics.reconnecting', {
        value: audio.link.last_error ?? t('diagnostics.microphoneLost'),
      }),
    };
  }
  if (audio.error) return { health: 'error', note: audio.error };
  const dropped = (audio.dropped_samples ?? 0) + (audio.event_overruns ?? 0);
  if (dropped > 0) return { health: 'warn', note: t('diagnostics.samplesEventsDropped', { dropped }) };
  const overruns = audio.input_overruns ?? 0;
  if (overruns > 0) return { health: 'warn', note: t('diagnostics.soundCardLostSound', { overruns }) };
  return audio.running
    ? ok(t('diagnostics.capturingCaps'))
    : { health: 'idle', note: t('diagnostics.notCapturing') };
}

export function historyHealth(doc: StationDiagnostics): Assessment {
  const history = doc.history;
  if (!history.available) return { health: 'warn', note: t('diagnostics.historyDatabaseUnavailable') };
  if (history.problem) return { health: 'error', note: history.problem };
  if (history.errors > 0) {
    // The writes work again; the count stays visible (A10).
    const failed = t('diagnostics.failedCommits', { errors: history.errors });
    return { health: 'warn', note: history.last_error ? `${failed}: ${history.last_error}` : failed };
  }
  if (history.queued > 2)
    return { health: 'warn', note: t('diagnostics.writesQueued', { queued: history.queued }) };
  return ok();
}

export function settingsHealth(doc: StationDiagnostics): Assessment {
  const error = doc.settings.app_load_error ?? doc.settings.camera_load_error;
  return error ? { health: 'error', note: error } : ok();
}

export function logHealth(log: LogFileState): Assessment {
  if (log.error) return { health: 'error', note: log.error };
  if (log.lost_lines > 0)
    return { health: 'warn', note: t('diagnostics.logLinesLost', { lines: log.lost_lines }) };
  return ok();
}

export function stationHealth(doc: StationDiagnostics, wasmCoreVersion: string | null): Assessment {
  if (wasmCoreVersion && wasmCoreVersion !== doc.station.core_version) {
    return {
      health: 'warn',
      note: t('diagnostics.browserCoreDiffersStation', {
        wasmCoreVersion,
        core_version: doc.station.core_version,
      }),
    };
  }
  return ok(doc.station.build_profile.toUpperCase());
}

export function formatDuration(seconds: number): string {
  const total = Math.max(0, Math.floor(seconds));
  const hours = Math.floor(total / 3600);
  const minutes = Math.floor((total % 3600) / 60);
  const rest = total % 60;
  if (hours > 0) return t('diagnostics.hMin', { hours, minutes });
  if (minutes > 0) return t('diagnostics.minS', { minutes, rest });
  return t('unit.sValue', { value: rest });
}

export function formatBytes(bytes: number | null | undefined): string {
  if (bytes === null || bytes === undefined) return '--';
  if (bytes < 1024) return t('unit.bValue', { value: bytes });
  if (bytes < 1024 * 1024) return t('unit.kibValue', { value: (bytes / 1024).toFixed(1) });
  if (bytes < 1024 ** 3) return t('unit.mibValue', { value: (bytes / (1024 * 1024)).toFixed(1) });
  return t('unit.gibValue', { value: (bytes / 1024 ** 3).toFixed(1) });
}
