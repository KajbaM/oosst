import { describe, expect, it } from 'vitest';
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
  type CameraPerformance,
  type StationDiagnostics,
} from './diagnostics';

const performance: CameraPerformance = {
  running: true,
  elapsed_s: 10,
  captured: 600,
  processed: 600,
  capture_fps: 60,
  processing_fps: 60,
  preview_fps: 15,
  processing_mean_us: 900,
  detections: 600,
  tracker: null,
  driver_gaps: 0,
  pipeline_drops: 0,
  decode_errors: 0,
  preview_errors: 0,
  backpressure_drops: 0,
  preview_superseded: 0,
};

function healthy(): StationDiagnostics {
  return {
    schema: 'oosst.diagnostics.v1',
    generated_unix_ms: 0,
    station: {
      version: '0.1.0',
      core_version: '0.1.0',
      build_profile: 'debug',
      os: 'linux',
      arch: 'x86_64',
      uptime_s: 3725,
    },
    session: {
      available: true,
      session_id: null,
      status: 'idle',
      input_mode: 'simulator',
      elapsed_us: 0,
      shots: 0,
      trace_points_pending: 0,
      recording: true,
      aim_events: 0,
      shot_events: 0,
      state_events: 0,
      events_broadcast: 0,
      internal_lagged_events: 0,
    },
    stream: {
      clients_connected: 1,
      connections_total: 1,
      subscribers: 1,
      events_sent: 10,
      lag_occurrences: 0,
      lagged_events: 0,
      events_broadcast: 10,
    },
    camera: { selected_device_id: 'cam', performance },
    audio: { running: true, dropped_samples: 0, event_overruns: 0 },
    history: {
      available: true,
      path: '/tmp/oosst.db',
      size_bytes: 4096,
      wal_bytes: 0,
      queued: 0,
      commits: 3,
      errors: 0,
      last_commit_unix_ms: 1,
      last_error: null,
      problem: null,
    },
    settings: { app_load_error: null, camera_load_error: null },
  };
}

describe('FR-SET-010 diagnostics status badges', () => {
  it('reports a healthy station as ok', () => {
    const doc = healthy();
    for (const assess of [
      sessionHealth,
      streamHealth,
      cameraHealth,
      audioHealth,
      historyHealth,
      settingsHealth,
    ]) {
      expect(assess(doc).health).toBe('ok');
    }
    expect(stationHealth(doc, '0.1.0').health).toBe('ok');
  });

  it('warns on any drop, lag or version mismatch (A10)', () => {
    const doc = healthy();
    doc.stream.lagged_events = 4;
    doc.camera.performance = { ...performance, decode_errors: 1 };
    doc.audio.dropped_samples = 12;
    if (doc.history.available) doc.history.queued = 5;
    expect(streamHealth(doc)).toEqual({ health: 'warn', note: '4 events skipped by slow clients' });
    expect(cameraHealth(doc)).toEqual({ health: 'warn', note: '1 drops or errors' });
    expect(audioHealth(doc).health).toBe('warn');
    doc.audio.dropped_samples = 0;
    doc.audio.input_overruns = 2;
    expect(audioHealth(doc)).toEqual({ health: 'warn', note: 'Sound losses of the sound card: 2' });
    expect(historyHealth(doc).health).toBe('warn');
    expect(stationHealth(doc, '0.2.0').health).toBe('warn');
  });

  it('flags failures as errors and idle devices as idle', () => {
    const doc = healthy();
    doc.session = { available: false, error: 'session actor stopped' };
    doc.audio = { running: false, error: 'device lost' };
    if (doc.history.available) doc.history.problem = 'disk full';
    doc.settings.app_load_error = 'bad json';
    expect(sessionHealth(doc)).toEqual({ health: 'error', note: 'session actor stopped' });
    expect(audioHealth(doc)).toEqual({ health: 'error', note: 'device lost' });
    expect(historyHealth(doc).health).toBe('error');
    expect(settingsHealth(doc)).toEqual({ health: 'error', note: 'bad json' });
    doc.camera = { selected_device_id: null, performance: null };
    expect(cameraHealth(doc).health).toBe('idle');
    doc.audio = { running: false };
    expect(audioHealth(doc).health).toBe('idle');
  });

  it('fr_data_010_lost_log_lines_and_write_errors_show', () => {
    const log = { file: '/data/logs/oosst.log', bytes: 10, lost_lines: 0, error: null };
    expect(logHealth(log).health).toBe('ok');
    expect(logHealth({ ...log, lost_lines: 3 })).toEqual({ health: 'warn', note: '3 log lines were lost' });
    expect(logHealth({ ...log, lost_lines: 3, error: 'disk full' })).toEqual({
      health: 'error',
      note: 'disk full',
    });
  });

  it('nfr_rel_011_a_good_write_after_a_failed_one_is_a_warning', () => {
    const doc = healthy();
    if (doc.history.available) Object.assign(doc.history, { errors: 3, last_error: 'disk full' });
    expect(historyHealth(doc)).toEqual({ health: 'warn', note: '3 failed commits: disk full' });
  });

  it('formats uptime and sizes', () => {
    expect(formatDuration(3725)).toBe('1 h 2 min');
    expect(formatDuration(65)).toBe('1 min 5 s');
    expect(formatBytes(4096)).toBe('4.0 KiB');
    expect(formatBytes(5 * 1024 * 1024)).toBe('5.0 MiB');
    expect(formatBytes(372864.2 * 1024 * 1024)).toBe('364.1 GiB');
    expect(formatBytes(null)).toBe('--');
  });
});
