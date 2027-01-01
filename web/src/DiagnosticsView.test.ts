import { act, createElement } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import DiagnosticsView from './DiagnosticsView';

vi.mock('../pkg/oosst_wasm', () => ({ core_version: () => '0.1.0' }));

const doc = {
  schema: 'oosst.diagnostics.v1',
  generated_unix_ms: 0,
  station: {
    version: '0.1.0',
    core_version: '0.1.0',
    build_profile: 'debug',
    os: 'linux',
    arch: 'x86_64',
    uptime_s: 65,
  },
  session: {
    available: true,
    session_id: null,
    status: 'idle',
    input_mode: 'simulator',
    elapsed_us: 0,
    shots: 3,
    trace_points_pending: 0,
    recording: true,
    aim_events: 42,
    shot_events: 3,
    state_events: 5,
    events_broadcast: 50,
    internal_lagged_events: 0,
  },
  stream: {
    clients_connected: 2,
    connections_total: 3,
    subscribers: 2,
    events_sent: 90,
    lag_occurrences: 1,
    lagged_events: 6,
    events_broadcast: 50,
    hub: {
      epoch: 'e1',
      dropped_events: 6,
      gaps: 1,
      hub_lagged_events: 0,
      retract_unmatched: 0,
      clients: [
        {
          client_id: 'c1',
          client_name: 'Coach iPad',
          connected_s: 3,
          queued: 0,
          sent: 90,
          dropped: 6,
          gaps: 1,
          perf: { e2e_p50_ms: 12, e2e_p95_ms: 31, rtt_ms: 0.8, render_fps: 60 },
          perf_age_s: 0.5,
        },
      ],
    },
  },
  security: { rejected_host: 2, rejected_origin: 1 },
  camera: { selected_device_id: null, performance: null },
  audio: { running: false },
  history: {
    available: true,
    path: '/tmp/oosst.db',
    size_bytes: 8192,
    wal_bytes: null,
    queued: 0,
    commits: 4,
    errors: 0,
    last_commit_unix_ms: null,
    last_error: null,
    problem: null,
  },
  settings: { app_load_error: null, camera_load_error: null },
};

declare global {
  // React's act() environment flag for non-RTL tests.
  var IS_REACT_ACT_ENVIRONMENT: boolean;
}

describe('FR-SET-010 diagnostics view', () => {
  let container: HTMLDivElement;
  let root: Root;
  const writeText = vi.fn<(text: string) => Promise<void>>(() => Promise.resolve());

  beforeEach(() => {
    globalThis.IS_REACT_ACT_ENVIRONMENT = true;
    // The tests read each card: the advanced mode shows all (FR-UI-008).
    localStorage.setItem('oosst.v1.view.ui_mode', 'advanced');
    vi.stubGlobal(
      'fetch',
      vi.fn(() => Promise.resolve(new Response(JSON.stringify(doc), { status: 200 }))),
    );
    Object.defineProperty(navigator, 'clipboard', { value: { writeText }, configurable: true });
    container = document.createElement('div');
    document.body.append(container);
    root = createRoot(container);
  });

  afterEach(() => {
    act(() => root.unmount());
    container.remove();
    vi.unstubAllGlobals();
    localStorage.removeItem('oosst.v1.view.ui_mode');
  });

  it('fr_ui_008_simple_mode_hides_the_technical_cards_while_they_are_ok', async () => {
    localStorage.setItem('oosst.v1.view.ui_mode', 'simple');
    const simulator = {
      active: true,
      scenario: { name: 's', path: 's.json', seed: 1, duration_s: 10, target_id: 't', shots: 1 },
      now_us: 0,
      phase: 'aim',
      events: 0,
      camera: { id: 'sim', connected: true, frames_delivered: 1, frames_dropped: 0, frames_late: 0 },
      microphone: { id: 'sim', connected: true, dropout: false, periods: 1, samples_lost: 0 },
    };
    const simulated = { ...doc, simulator };
    vi.stubGlobal(
      'fetch',
      vi.fn(() => Promise.resolve(new Response(JSON.stringify(simulated), { status: 200 }))),
    );
    await act(async () => {
      root.render(createElement(DiagnosticsView, { simulatorControls: true }));
    });
    const section = (title: string) => container.querySelector(`[aria-label="${title} diagnostics"]`);
    for (const title of ['Station', 'Camera', 'Audio', 'History', 'Settings'])
      expect(section(title), title).not.toBeNull();
    expect(section('Session')).toBeNull();
    expect(section('Browser')).toBeNull();
    // A technical card with a warning still shows.
    expect(section('Live stream')?.querySelector('.diag-badge')?.textContent).toBe('WARN');
    expect(container.querySelector('[aria-label="Simulator controls"]')).toBeNull();
    // The advanced mode shows them.
    localStorage.setItem('oosst.v1.view.ui_mode', 'advanced');
    await act(async () => {
      window.dispatchEvent(new StorageEvent('storage', { key: 'oosst.v1.view.ui_mode' }));
    });
    expect(container.querySelector('[aria-label="Simulator controls"]')).not.toBeNull();
    expect(section('Browser')).not.toBeNull();
  });

  it('fr_set_010_the_size_of_the_window_follows_a_turn_of_the_tablet', async () => {
    vi.useFakeTimers();
    vi.stubGlobal('innerWidth', 820);
    vi.stubGlobal('innerHeight', 1180);
    await act(async () => root.render(createElement(DiagnosticsView)));
    const browser = () => container.querySelector('[aria-label="Browser diagnostics"]')?.textContent;
    expect(browser()).toContain('820×1180');
    vi.stubGlobal('innerWidth', 1180);
    vi.stubGlobal('innerHeight', 820);
    await act(() => vi.advanceTimersByTimeAsync(1100));
    expect(browser()).toContain('1180×820');
    vi.useRealTimers();
  });

  it('renders station sections with badges and copies the JSON', async () => {
    await act(async () => {
      root.render(createElement(DiagnosticsView));
    });
    expect(fetch).toHaveBeenCalledWith('/api/v1/diagnostics', expect.anything());
    const section = (title: string) => container.querySelector(`[aria-label="${title} diagnostics"]`);
    expect(section('Station')?.textContent).toContain('1 min 5 s');
    expect(section('Session')?.querySelector('.diag-badge')?.textContent).toBe('OK');
    expect(section('Live stream')?.querySelector('.diag-badge')?.textContent).toBe('WARN');
    expect(section('Live stream')?.textContent).toContain('6 events skipped by slow clients');
    // FR-NET-005: per-client latency from client.perf; FR-NET-009 refusals.
    expect(section('Live stream')?.textContent).toContain('Coach iPadlatency 12 / 31 ms, rtt 0.8 ms, 60 fps');
    expect(section('Live stream')?.textContent).toContain('2 / 1');
    expect(section('Camera')?.querySelector('.diag-badge')?.textContent).toBe('IDLE');
    expect(section('History')?.textContent).toContain('8.0 KiB');
    expect(section('Browser')?.textContent).toContain('0.1.0');

    const button = [...container.querySelectorAll('button')].find((item) =>
      item.textContent?.includes('Copy diagnostics'),
    );
    await act(async () => {
      button?.click();
    });
    expect(writeText).toHaveBeenCalledOnce();
    const copied = JSON.parse(writeText.mock.calls[0][0]) as {
      station: typeof doc;
      browser: { wasm_core_version: string };
    };
    expect(copied.station.stream.lagged_events).toBe(6);
    expect(copied.browser.wasm_core_version).toBe('0.1.0');
    expect(button?.textContent).toContain('Copied');
  });

  it('fr_cap_003 shows frames without a mid-exposure driver time', async () => {
    const performance = {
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
      timestamp_fallbacks: 3,
      exposure_unknown: 2,
      preview_errors: 0,
      backpressure_drops: 0,
      preview_superseded: 0,
    };
    const withCamera = { ...doc, camera: { selected_device_id: 'cam', performance } };
    vi.stubGlobal(
      'fetch',
      vi.fn(() => Promise.resolve(new Response(JSON.stringify(withCamera), { status: 200 }))),
    );
    await act(async () => {
      root.render(createElement(DiagnosticsView));
    });
    const camera = container.querySelector('[aria-label="Camera diagnostics"]');
    expect(camera?.textContent).toContain('Arrival-time frames3');
    expect(camera?.textContent).toContain('Exposure unknown2');
  });

  it('fr_cap_010 shows the sound that did not reach the station', async () => {
    const audio = {
      running: true,
      dropped_samples: 0,
      event_overruns: 0,
      input_overruns: null,
      clock: { resyncs: 2, outliers: 0, pairs: 1875 },
    };
    const show = async (values: object) => {
      vi.stubGlobal(
        'fetch',
        vi.fn(() =>
          Promise.resolve(
            new Response(JSON.stringify({ ...doc, audio: { ...audio, ...values } }), { status: 200 }),
          ),
        ),
      );
      await act(async () => {
        root.render(createElement(DiagnosticsView, { key: JSON.stringify(values) }));
      });
      return container.querySelector('[aria-label="Audio diagnostics"]');
    };
    // The clock also restarts after the sleep of the computer: no warning.
    const server = await show({});
    expect(server?.textContent).toContain('Sound losses of the sound card--');
    expect(server?.textContent).toContain('Restarts of the sound clock2');
    expect(server?.querySelector('.diag-badge')?.textContent).toBe('OK');
    const alsa = await show({ input_overruns: 3 });
    expect(alsa?.textContent).toContain('Sound losses of the sound card3');
    expect(alsa?.querySelector('.diag-badge')?.textContent).toBe('WARN');
  });

  it('fr_set_010 the Station card has only label and value pairs in its list and no version', async () => {
    const hint = 'Give the user access to /dev/video0.';
    const withHint = {
      ...doc,
      station: { ...doc.station, permissions: { video: false, audio: true, hint } },
    };
    vi.stubGlobal(
      'fetch',
      vi.fn(() => Promise.resolve(new Response(JSON.stringify(withHint), { status: 200 }))),
    );
    await act(async () => {
      root.render(createElement(DiagnosticsView));
    });
    const station = container.querySelector('[aria-label="Station diagnostics"]');
    // Another element in the grid of the list takes the label column, and the
    // value column gets no width (one character for each line).
    const items = [...(station?.querySelector('dl')?.children ?? [])].map((item) => item.tagName);
    expect(items.length).toBeGreaterThan(0);
    expect(items.every((tag) => tag === 'DT' || tag === 'DD')).toBe(true);
    expect(station?.querySelector('dl [data-testid="permission-hint"]')).toBeNull();
    expect(station?.querySelector('[data-testid="permission-hint"]')?.textContent).toContain(hint);
    // The versions show in About only.
    const labels = [...(station?.querySelectorAll('dt') ?? [])].map((item) => item.textContent);
    expect(labels).not.toContain('Version');
    expect(labels).not.toContain('Core');
  });
});
