import { describe, expect, it, vi } from 'vitest';
import {
  cameraStalled,
  footerItems,
  PERF_STALE_MS,
  type FooterThresholds,
  type PollSample,
  type StationPerf,
} from './stationStatus';
import type { CameraSettingsSnapshot, Snapshot } from './types';

vi.mock('../pkg/oosst_wasm', () => ({
  core_version: () => '0.1.0',
  tracking_quality_json: () => 'null',
}));

const thresholds: FooterThresholds = {
  fps_warn_pct: 95,
  latency_warn_ms: 60,
  tracking_warn_pct: 98,
  calibration_age_warn_days: 30,
  cpu_warn_pct: 80,
};

const snapshot = { status: 'running', input_mode: 'camera', target_id: 'issf_10m_air_pistol' } as Snapshot;

/** The selected camera runs at 100 fps. */
const mode100 = {
  selected_device_id: 'cam',
  modes: { cam: { interval_numerator: 1, interval_denominator: 100 } },
  calibrations: {},
} as unknown as CameraSettingsSnapshot;

const perf: StationPerf = {
  cap_fps: 99.5,
  proc_fps: 98.0,
  drops: 3,
  drops_total: 10,
  lat_capture_ms: { p50: 21, p95: 34, samples: 500 },
  lat_arrival_ms: null,
  cpu_pct: 85.4,
  tracking: { valid: 900, expected: 1000, pct: 90 },
  received_ms: 10_000,
};

function items(
  current: StationPerf | null,
  nowMs = 10_500,
  settings: Parameters<typeof footerItems>[0]['settings'] = null,
) {
  return Object.fromEntries(
    footerItems({
      samples: [],
      settings,
      thresholds,
      snapshot,
      connected: true,
      traceTrackingPct: null,
      now_ms: nowMs,
      perf: current,
    }).map((item) => [item.key, item]),
  );
}

describe('FR-NET-005 FR-UI-001 footer reads the station perf channel', () => {
  it('shows the perf rates, drops, tracking, latency and CPU', () => {
    const footer = items(perf);
    expect(footer.cam.value).toBe('99.5 fps');
    expect(footer.proc.value).toBe('98.0');
    expect(footer.drop.value).toBe('3');
    expect(footer.drop.level).toBe('warn');
    expect(footer.track.value).toBe('90.0%');
    expect(footer.track.level).toBe('warn');
    expect(footer.lat.label).toBe('lat');
    expect(footer.lat.value).toBe('21/34 ms');
    expect(footer.lat.level).toBe('warn');
    // FR-CAP-003: the frame arrival latency is in the title when the station sends it.
    expect(footer.lat.title).not.toContain('Frame arrival');
    const withArrival = items({ ...perf, lat_arrival_ms: { p50: 3.5, p95: 6, samples: 400 } });
    expect(withArrival.lat.title).toContain('Frame arrival after the frame time: 3.5 / 6.0 ms.');
    expect(footer.cpu.value).toBe('85%');
    expect(footer.cpu.level).toBe('warn');
  });

  it('FR-CAP-012 colours the camera and processing rates (docs/13 §2)', () => {
    // The mode has 100 fps and the limit is 95 %. Below 50 % is an error.
    const levels = (fps: number) => {
      const footer = items({ ...perf, cap_fps: fps, proc_fps: fps }, 10_500, mode100);
      return [footer.cam.level, footer.proc.level];
    };
    expect(levels(100)).toEqual(['ok', 'ok']);
    expect(levels(95)).toEqual(['ok', 'ok']);
    expect(levels(94.8)).toEqual(['warn', 'warn']);
    expect(levels(50)).toEqual(['warn', 'warn']);
    expect(levels(49.9)).toEqual(['error', 'error']);
  });

  it('ignores a stale perf message and calculates the values from the polls', () => {
    const footer = items(perf, perf.received_ms + PERF_STALE_MS + 1);
    expect(footer.cam.value).toBe('-- fps');
    expect(footer.drop.value).toBe('--');
    expect(footer.lat.label).toBe('vision');
    expect(footer.cpu).toBeUndefined();
  });

  it('shows no CPU item when the station does not measure the CPU', () => {
    expect(items({ ...perf, cpu_pct: null }).cpu).toBeUndefined();
    expect(items({ ...perf, cpu_pct: 12 }).cpu.level).toBe('ok');
  });
});

describe('FR-CAP-008 a camera without new frames', () => {
  const answer = (status: string, processed: number | null, session_id = 'a'): PollSample =>
    ({
      at_ms: 0,
      doc: {
        session: { available: true, session_id, status },
        camera: { performance: processed === null ? null : { processed } },
      },
    }) as PollSample;

  it('fr_cap_008_only_answers_of_the_running_session_count', () => {
    const running = answer('running', 0);
    expect(cameraStalled([running, running])).toBe(false);
    expect(cameraStalled([running, running, running])).toBe(true);
    expect(cameraStalled([running, running, answer('running', 1)])).toBe(false);
    // Before the session, and in a pause, no capture runs.
    expect(cameraStalled([answer('created', null), answer('created', null), answer('running', null)])).toBe(
      false,
    );
    expect(cameraStalled([answer('paused', 7), answer('running', 7), answer('running', 7)])).toBe(false);
    expect(cameraStalled([answer('running', 0, 'b'), running, running])).toBe(false);
  });
});
