import { useEffect, useRef, useState } from 'react';
import { core_version, tracking_quality_json } from '../pkg/oosst_wasm';
import { inTime } from './answerLimit';
import { requestJson } from './api';
import { pollAppSettings } from './appSettings';
import { deviceBanners } from './deviceBanners';
import { cameraDrops, type StationDiagnostics } from './diagnostics';
import type { Banner } from './Notifications';
import { defaultAt } from './settingsSchema';
import type { CameraSettingsSnapshot, Snapshot } from './types';
import { clockBanner, clockDifference } from './stationClock';
import { t } from './i18n';

/**
 * Station health for the footer and banners (FR-UI-001, FR-UI-004,
 * FR-TRK-005). The station's counters are cumulative; rates and window
 * values come from the difference between polls kept here.
 */
export const POLL_MS = 2000;
/** Dropped frames are reported over the last 60 s (docs/13 §2). */
export const DROP_WINDOW_MS = 60_000;
/** Tracking quality covers the last 10 s (docs/08 §6.3). */
export const TRACKING_WINDOW_MS = 10_000;
/** Rates (fps) use the newest few seconds. */
const RATE_WINDOW_MS = 5_000;

export interface FooterThresholds {
  fps_warn_pct: number;
  latency_warn_ms: number;
  tracking_warn_pct: number;
  calibration_age_warn_days: number;
  cpu_warn_pct: number;
}

/** A `perf` message older than this is not used (two missed messages). */
export const PERF_STALE_MS = 3000;

/** Latency percentiles of the station `perf` channel, ms. */
export interface PerfLatency {
  p50: number;
  p95: number;
  samples: number;
}

/**
 * Data of the station `perf` channel (docs/17 §3.5, FR-NET-005), 1 Hz.
 * The station calculates the window values. `received_ms` is the client
 * time of arrival.
 */
export interface StationPerf {
  cap_fps: number | null;
  proc_fps: number | null;
  /** Dropped frames over the last 60 s. */
  drops: number | null;
  drops_total: number | null;
  /** Frame time to `aim` emission (NFR-LAT-001). */
  lat_capture_ms: PerfLatency | null;
  lat_arrival_ms: PerfLatency | null;
  /** Station process CPU, percent of one core. */
  cpu_pct: number | null;
  tracking: { valid: number; expected: number; pct: number } | null;
  received_ms: number;
}

/** Schema defaults of `ui.footer.*` (A3); the station's values replace them. */
export function defaultThresholds(): FooterThresholds {
  return {
    fps_warn_pct: defaultAt<number>('ui.footer.fps_warn_pct'),
    latency_warn_ms: defaultAt<number>('ui.footer.latency_warn_ms'),
    tracking_warn_pct: defaultAt<number>('ui.footer.tracking_warn_pct'),
    calibration_age_warn_days: defaultAt<number>('ui.footer.calibration_age_warn_days'),
    cpu_warn_pct: defaultAt<number>('ui.footer.cpu_warn_pct'),
  };
}

/** One poll of the station. */
export interface PollSample {
  at_ms: number;
  doc: StationDiagnostics;
}

export type Level = 'ok' | 'warn' | 'error' | 'idle';

export interface FooterItem {
  key: string;
  label: string;
  value: string;
  level: Level;
  title: string;
}

interface Counters {
  captured: number;
  processed: number;
  drops: number;
  valid: number;
  tracked: number;
}

function counters(doc: StationDiagnostics): Counters | null {
  const performance = doc.camera.performance;
  if (!performance) return null;
  const tracker = performance.tracker ?? {};
  return {
    captured: performance.captured,
    processed: performance.processed,
    drops: cameraDrops(performance) + (tracker.dropped_frames ?? 0),
    valid: tracker.valid ?? 0,
    tracked: (tracker.valid ?? 0) + (tracker.lost_in_aim ?? 0),
  };
}

/** The oldest sample inside `window_ms` before the newest one. */
function baseline(samples: PollSample[], windowMs: number): PollSample | undefined {
  const newest = samples.at(-1);
  if (!newest) return undefined;
  return samples.find((sample) => newest.at_ms - sample.at_ms <= windowMs && sample !== newest);
}

export interface CameraWindow {
  capture_fps: number | null;
  processing_fps: number | null;
  drops: number | null;
  tracking_pct: number | null;
}

/** Window rates of the camera pipeline from successive polls. */
export function cameraWindow(samples: PollSample[]): CameraWindow {
  const newest = samples.at(-1);
  const now = newest && counters(newest.doc);
  const empty = { capture_fps: null, processing_fps: null, drops: null, tracking_pct: null };
  if (!newest || !now) return empty;
  const rateBase = baseline(samples, RATE_WINDOW_MS);
  const rateCounters = rateBase && counters(rateBase.doc);
  const seconds = rateBase ? (newest.at_ms - rateBase.at_ms) / 1000 : 0;
  // A restarted pipeline resets its counters: then only the newest poll counts.
  const valid = (before: Counters | null | undefined): before is Counters =>
    Boolean(before && before.captured <= now.captured && before.processed <= now.processed);
  const rate = (pick: (value: Counters) => number) =>
    valid(rateCounters) && seconds > 0 ? (pick(now) - pick(rateCounters)) / seconds : null;
  const dropBase = baseline(samples, DROP_WINDOW_MS);
  const dropCounters = dropBase && counters(dropBase.doc);
  const trackBase = baseline(samples, TRACKING_WINDOW_MS);
  const trackCounters = trackBase && counters(trackBase.doc);
  let tracking: number | null = null;
  if (valid(trackCounters)) {
    const quality = JSON.parse(
      tracking_quality_json(now.valid - trackCounters.valid, now.tracked - trackCounters.tracked),
    ) as { pct: number } | null;
    tracking = quality?.pct ?? null;
  }
  return {
    capture_fps: rate((value) => value.captured),
    processing_fps: rate((value) => value.processed),
    drops: valid(dropCounters) ? Math.max(0, now.drops - dropCounters.drops) : now.drops,
    tracking_pct: tracking,
  };
}

/** Nominal camera fps of the selected mode, if known. */
export function nominalFps(settings: CameraSettingsSnapshot | null): number | null {
  const id = settings?.selected_device_id;
  const mode = id ? settings?.modes[id] : undefined;
  if (!mode || !mode.interval_numerator) return null;
  return mode.interval_denominator / mode.interval_numerator;
}

export interface FooterInput {
  samples: PollSample[];
  settings: CameraSettingsSnapshot | null;
  thresholds: FooterThresholds;
  snapshot: Snapshot;
  connected: boolean;
  /** Tracking quality of the live trace (simulator sessions). */
  traceTrackingPct: number | null;
  now_ms: number;
  /** The newest station `perf` message, if any. */
  perf?: StationPerf | null;
}

/** The window values of the `perf` message, or `null` when it is stale. */
export function perfWindow(perf: StationPerf | null | undefined, nowMs: number): CameraWindow | null {
  if (!perf || nowMs - perf.received_ms > PERF_STALE_MS) return null;
  return {
    capture_fps: perf.cap_fps,
    processing_fps: perf.proc_fps,
    drops: perf.drops,
    tracking_pct: perf.tracking?.pct ?? null,
  };
}

const fixed = (value: number | null, digits: number) => (value === null ? '--' : value.toFixed(digits));

export function calibrationAgeDays(settings: CameraSettingsSnapshot | null, targetId: string, nowMs: number) {
  const id = settings?.selected_device_id;
  const calibration = id ? settings?.calibrations[`${id}|${targetId}`] : undefined;
  if (!calibration) return { present: false, days: null as number | null };
  const saved = calibration.saved_unix_ms;
  return { present: true, days: typeof saved === 'number' ? (nowMs - saved) / 86_400_000 : null };
}

/** Footer items with their warning level (FR-UI-001). */
export function footerItems(input: FooterInput): FooterItem[] {
  const { samples, thresholds, snapshot } = input;
  const doc = samples.at(-1)?.doc;
  const camera = snapshot.input_mode === 'camera';
  const items: FooterItem[] = [];
  const active = snapshot.status === 'running' || snapshot.status === 'paused';
  // The station `perf` channel gives the window values. Without it, the
  // footer calculates them from the diagnostics polls.
  const live = perfWindow(input.perf, input.now_ms);
  const perf = live ? input.perf : null;
  const pipeline = live ?? cameraWindow(samples);
  if (camera) {
    const nominal = nominalFps(input.settings);
    const fpsLevel = (fps: number | null): Level =>
      fps === null || nominal === null
        ? 'idle'
        : fps < (nominal * thresholds.fps_warn_pct) / 100 - 0.05
          ? fps < nominal * 0.5
            ? 'error'
            : 'warn'
          : 'ok';
    items.push({
      key: 'cam',
      label: t('status.cam'),
      value: t('unit.fpsValue', { value: fixed(pipeline.capture_fps, 1) }),
      level: fpsLevel(pipeline.capture_fps),
      title: nominal ? t('status.captureRateMode', { fps: nominal.toFixed(0) }) : t('status.captureRate'),
    });
    items.push({
      key: 'proc',
      label: t('status.proc'),
      value: fixed(pipeline.processing_fps, 1),
      level: fpsLevel(pipeline.processing_fps),
      title: t('status.processedFramesPerSecond'),
    });
    const captured = pipeline.capture_fps ? pipeline.capture_fps * 60 : 0;
    items.push({
      key: 'drop',
      label: t('status.drop'),
      value: pipeline.drops === null ? '--' : String(pipeline.drops),
      level:
        pipeline.drops === null
          ? 'idle'
          : pipeline.drops === 0
            ? 'ok'
            : captured > 0 && pipeline.drops > captured * 0.01
              ? 'error'
              : 'warn',
      title: t('status.droppedMissingFramesOver'),
    });
  }
  const tracking = camera ? pipeline.tracking_pct : input.traceTrackingPct;
  items.push({
    key: 'track',
    label: t('status.track'),
    value: tracking === null ? '--' : `${tracking.toFixed(1)}%`,
    level:
      tracking === null || !active
        ? 'idle'
        : tracking >= thresholds.tracking_warn_pct
          ? 'ok'
          : tracking >= thresholds.tracking_warn_pct - 10
            ? 'warn'
            : 'error',
    title: camera ? t('status.trackingQualityValidSamples') : t('status.trackingQualityReceivedSamples'),
  });
  const performance = doc?.camera.performance;
  const latencyLevel = (ms: number | null): Level =>
    ms === null
      ? 'idle'
      : ms > thresholds.latency_warn_ms
        ? 'error'
        : ms > thresholds.latency_warn_ms / 2
          ? 'warn'
          : 'ok';
  if (camera) {
    const latency = perf?.lat_capture_ms;
    // FR-CAP-003: the frame arrival minus the frame time (driver and USB).
    const arrival = perf?.lat_arrival_ms;
    const arrivalText = arrival
      ? ` ${t('status.arrivalLatency', { p50: arrival.p50.toFixed(1), p95: arrival.p95.toFixed(1) })}`
      : '';
    if (latency) {
      items.push({
        key: 'lat',
        label: t('status.lat'),
        value: t('status.ms', { p50: latency.p50.toFixed(0), p95: latency.p95.toFixed(0) }),
        level: latencyLevel(latency.p95),
        title: `${t('status.pipelineLatencyFrameTime')}${arrivalText}`,
      });
    } else {
      const ms = performance ? performance.processing_mean_us / 1000 : null;
      items.push({
        key: 'lat',
        label: t('status.vision'),
        value: t('unit.msValue', { value: fixed(ms, 1) }),
        level: latencyLevel(ms),
        title: t('status.meanVisionProcessingTime'),
      });
    }
    const age = calibrationAgeDays(input.settings, snapshot.target_id, input.now_ms);
    items.push({
      key: 'cal',
      label: t('status.cal'),
      value: !age.present
        ? t('status.calNone')
        : age.days === null
          ? t('status.calSet')
          : t('unit.dValue', { value: Math.floor(age.days) }),
      level: !age.present
        ? 'error'
        : age.days !== null && age.days > thresholds.calibration_age_warn_days
          ? 'warn'
          : 'ok',
      title: t('status.cameraCalibrationTargetIts'),
    });
  }
  if (perf && perf.cpu_pct !== null) {
    items.push({
      key: 'cpu',
      label: t('status.cpu'),
      value: `${perf.cpu_pct.toFixed(0)}%`,
      level: perf.cpu_pct > thresholds.cpu_warn_pct ? 'warn' : 'ok',
      title: t('status.stationCpuLoadPercent'),
    });
  }
  const audio = doc?.audio;
  if (audio && (audio.running || camera)) {
    const level = audio.level_dbfs;
    items.push({
      key: 'mic',
      label: t('status.mic'),
      value:
        audio.running && typeof level === 'number' ? t('unit.dbValue', { value: level.toFixed(0) }) : 'off',
      level: audio.error
        ? 'error'
        : audio.running
          ? (audio.dropped_samples ?? 0) > 0
            ? 'warn'
            : 'ok'
          : 'warn',
      title: audio.error ?? t('status.microphonePeakLevelDbfs'),
    });
  }
  const history = doc?.history;
  if (history) {
    items.push({
      key: 'rec',
      label: t('status.rec'),
      value: !history.available
        ? 'off'
        : history.problem
          ? 'error'
          : history.queued > 2
            ? t('status.queued', { queued: history.queued })
            : 'ok',
      level: !history.available ? 'warn' : history.problem ? 'error' : history.queued > 2 ? 'warn' : 'ok',
      title: history.available
        ? (history.problem ?? t('status.sessionStorage'))
        : t('status.historyDatabaseUnavailable'),
    });
  }
  const simulator = doc?.simulator;
  if (simulator?.active) {
    items.push({
      key: 'devices',
      label: t('status.devices'),
      value: 'simulated',
      level: simulator.camera.connected ? 'ok' : 'warn',
      title: t('status.simulatedCameraMicrophoneFr', {
        value: simulator.scenario.name || simulator.scenario.path,
      }),
    });
  }
  if (doc) {
    items.push({
      key: 'clients',
      label: t('status.clients'),
      value: String(doc.stream.clients_connected),
      level: doc.stream.lagged_events > 0 ? 'warn' : 'ok',
      title: t('status.connectedBrowserClients'),
    });
  }
  return items;
}

export interface BannerInput {
  doc: StationDiagnostics | null;
  pollError: string | null;
  settings: CameraSettingsSnapshot | null;
  thresholds: FooterThresholds;
  snapshot: Snapshot;
  wasmCoreVersion: string;
  /** Processed frames did not advance across the last polls. */
  cameraStalled: boolean;
  /** Station time minus browser time in ms; null before the first answer. */
  clockDifferenceMs: number | null;
  now_ms: number;
}

/** Persistent condition banners (FR-UI-004, docs/13 §2). */
export function stationBanners(input: BannerInput): Omit<Banner, 'action'>[] {
  const banners: Omit<Banner, 'action'>[] = [];
  const { doc, snapshot } = input;
  if (input.pollError) {
    banners.push({
      id: 'station',
      tone: 'warn',
      text: t('status.stationStatusUnavailable', { pollError: input.pollError }),
    });
  }
  if (doc && doc.station.core_version !== input.wasmCoreVersion) {
    banners.push({
      id: 'version',
      tone: 'error',
      text: t('status.versionMismatchPageRuns', {
        wasmCoreVersion: input.wasmCoreVersion,
        core_version: doc.station.core_version,
      }),
    });
  }
  const clock = clockBanner(input.clockDifferenceMs);
  if (clock) banners.push(clock);
  const live = snapshot.status === 'running' || snapshot.status === 'paused';
  if (doc && live && snapshot.input_mode === 'camera') {
    banners.push(...deviceBanners(doc, input.cameraStalled, snapshot.status === 'paused'));
  }
  if (snapshot.input_mode === 'camera' && snapshot.session_id && input.settings) {
    const age = calibrationAgeDays(input.settings, snapshot.target_id, input.now_ms);
    if (!age.present) {
      banners.push({
        id: 'calibration',
        tone: 'error',
        text: t('status.calibrationMissingCameraTarget'),
      });
    } else if (age.days !== null && age.days > input.thresholds.calibration_age_warn_days) {
      banners.push({
        id: 'calibration',
        tone: 'warn',
        text: t('status.calibrationDaysOldCheck', { days: Math.floor(age.days) }),
      });
    }
  }
  if (doc) {
    const history = doc.history;
    if (!history.available) {
      banners.push({ id: 'storage', tone: 'warn', text: t('status.storageUnavailableSessionsNot') });
    } else if (history.problem) {
      banners.push({
        id: 'storage',
        tone: 'error',
        text: t('status.storageError', { value: history.problem }),
      });
    }
    const settingsError = doc.settings.app_load_error ?? doc.settings.camera_load_error;
    if (settingsError) {
      banners.push({
        id: 'settings',
        tone: 'warn',
        text: t('status.settingsCouldNotLoaded', { settingsError }),
      });
    }
  }
  return banners;
}

export interface StationStatus {
  samples: PollSample[];
  doc: StationDiagnostics | null;
  pollError: string | null;
  settings: CameraSettingsSnapshot | null;
  thresholds: FooterThresholds;
  cameraStalled: boolean;
  clockDifferenceMs: number | null;
  wasmCoreVersion: string;
}

/**
 * The camera gives no new frame in the last 3 answers of a running session.
 * The answers from before the session and from a pause do not count: no
 * session capture runs there (FR-CAP-008).
 */
export function cameraStalled(samples: readonly PollSample[]): boolean {
  const recent = samples.slice(-3).map(({ doc }) => ({
    running: doc.session.available && doc.session.status === 'running',
    session: doc.session.available ? doc.session.session_id : null,
    processed: doc.camera.performance?.processed,
  }));
  return (
    recent.length === 3 &&
    recent.every(
      ({ running, session, processed }) =>
        running && session === recent[0].session && processed === recent[0].processed,
    )
  );
}

/** Polls diagnostics every 2 s (and the camera settings every 10 s). */
export function useStationStatus(): StationStatus {
  const [state, setState] = useState<StationStatus>(() => ({
    samples: [],
    doc: null,
    pollError: null,
    settings: null,
    thresholds: defaultThresholds(),
    cameraStalled: false,
    clockDifferenceMs: null,
    wasmCoreVersion: core_version(),
  }));
  const samples = useRef<PollSample[]>([]);
  useEffect(() => {
    let active = true;
    let tick = 0;
    let timer = 0;
    const poll = async () => {
      const at = Date.now();
      try {
        const doc = await inTime((signal) =>
          requestJson<StationDiagnostics>('/api/v1/diagnostics', { signal }),
        );
        if (!active) return;
        const clockDifferenceMs = clockDifference(doc.generated_unix_ms, at, Date.now());
        samples.current = [...samples.current, { at_ms: at, doc }].filter(
          (sample) => at - sample.at_ms <= DROP_WINDOW_MS + POLL_MS,
        );
        const stalled = cameraStalled(samples.current);
        setState((current) => ({
          ...current,
          samples: samples.current,
          doc,
          pollError: null,
          cameraStalled: stalled,
          clockDifferenceMs,
        }));
      } catch (reason) {
        if (active)
          setState((current) => ({
            ...current,
            pollError: reason instanceof Error ? reason.message : t('status.requestFailed'),
          }));
      }
      if (tick % 5 === 0) {
        try {
          const [settings, app] = await inTime((signal) =>
            Promise.all([
              requestJson<CameraSettingsSnapshot>('/api/v1/settings', { signal }),
              pollAppSettings<{ ui?: { footer?: Partial<FooterThresholds> } }>(signal),
            ]),
          );
          if (active)
            setState((current) => ({
              ...current,
              settings,
              thresholds: { ...current.thresholds, ...(app.ui?.footer ?? {}) },
            }));
        } catch {
          // Keep the previous settings; the diagnostics poll reports outages.
        }
      }
      tick += 1;
      if (active) timer = window.setTimeout(() => void poll(), POLL_MS);
    };
    void poll();
    return () => {
      active = false;
      window.clearTimeout(timer);
    };
  }, []);
  return state;
}
