import { readFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { act, type ReactElement } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, beforeAll, beforeEach, describe, expect, it, vi } from 'vitest';
import { initSync } from '../../pkg/oosst_wasm';
import { resetAppSettings } from '../appSettings';
import DeviceManager, { type SourceListing } from '../DeviceManager';
import { readinessItems, readinessLine, readinessLines, worstStatus, type Readiness } from '../readiness';
import { liveSensors } from './liveSensors';
import SensorValues from './SensorValues';

declare global {
  // React's act() environment flag for non-RTL tests.
  var IS_REACT_ACT_ENVIRONMENT: boolean;
}

function sensor(id: string, change: Partial<SourceListing['sensor'] & object> = {}): SourceListing {
  return {
    kind: 'sensor',
    devices: [{ id, name: `Shoe ${id}`, transport: 'simulator', available: true, capabilities: [] }],
    devices_error: null,
    status: { connected: true, battery_pct: 81.6, signal_pct: null, errors: [] },
    controls: [],
    controls_error: null,
    streams: [{ device_id: id, kind: { id: 'trigger.force.v1' }, rate_hz: 1000 }],
    sensor: {
      selected: true,
      number: 0,
      firmware: '1.2',
      losses: 2,
      clock: { quality: 'fine', offset_known: true, residual_us: 340 },
      streams: [
        { kind: 'trigger.force.v1', lost: 3, refused: 1, dropped_samples: 4, measured_rate_hz: 998.7 },
      ],
      ...change,
    },
  };
}

let container: HTMLDivElement;
let root: Root;
let sources: SourceListing[];
let transports: string[];
let changes: string[];
let refusal: string | null;

const wait = (ms = 0) => act(() => vi.advanceTimersByTimeAsync(ms));
const cards = () => [...container.querySelectorAll<HTMLElement>('[data-source-kind="sensor"]')];
const button = (card: HTMLElement | undefined) => card?.querySelector('button');

async function show(element: ReactElement) {
  act(() => root.render(element));
  await wait();
}

beforeAll(() => {
  initSync({ module: readFileSync(resolve(import.meta.dirname, '../../pkg/oosst_wasm_bg.wasm')) });
});

beforeEach(() => {
  globalThis.IS_REACT_ACT_ENVIRONMENT = true;
  vi.useFakeTimers();
  localStorage.clear();
  resetAppSettings();
  sources = [];
  transports = ['simulator'];
  changes = [];
  refusal = null;
  vi.stubGlobal('fetch', async (url: string, init?: RequestInit) => {
    const method = init?.method ?? 'GET';
    if (method !== 'GET') {
      changes.push(`${method} ${url}`);
      return refusal
        ? Response.json({ error: { message: refusal } }, { status: 409 })
        : new Response(null, { status: 204 });
    }
    if (url.endsWith('/sources')) return Response.json(sources);
    if (url.endsWith('/devices/sensors')) return Response.json({ enabled: true, transports });
    return Response.json({ settings: { sensors: { enabled: true } }, sources: {} });
  });
  container = document.body.appendChild(document.createElement('div'));
  root = createRoot(container);
});

afterEach(() => {
  act(() => root.unmount());
  container.remove();
  vi.useRealTimers();
  vi.unstubAllGlobals();
});

describe('FR-SEN-006 the card of a sensor', () => {
  it('fr_sen_006_shows_the_connection_the_battery_the_rate_the_losses_and_the_clock', async () => {
    sources = [sensor('a')];
    await show(<DeviceManager canSelect />);
    const text = cards()[0]?.textContent;
    for (const part of [
      'Shoe a',
      'Connected',
      'Battery 82 %',
      'Trigger force · 999 Hz · 7 samples lost · 1 samples refused',
      'Clock: fine (± 0.3 ms). The connection was lost 2 times.',
      'firmware 1.2',
    ])
      expect(text).toContain(part);
  });

  it('fr_sen_002_the_owner_selects_and_forgets_each_sensor', async () => {
    sources = [sensor('a'), sensor('b/1', { selected: false, number: null, clock: null })];
    await show(<DeviceManager canSelect />);
    expect(cards()).toHaveLength(2);
    expect(cards()[1]?.textContent).toContain('Not selected');
    act(() => button(cards()[0])?.click());
    await wait();
    act(() => button(cards()[1])?.click());
    await wait();
    expect(changes).toEqual(['DELETE /api/v1/devices/sensors/a', 'PUT /api/v1/devices/sensors/b%2F1']);
    // A refusal shows its reason on the card.
    refusal = '16 sensors are selected.';
    act(() => button(cards()[1])?.click());
    await wait();
    expect(cards()[1]?.querySelector('[role="alert"]')?.textContent).toContain('16 sensors are selected.');
  });

  it('fr_sen_002_another_role_has_no_button', async () => {
    sources = [sensor('a')];
    await show(<DeviceManager />);
    expect(cards()).toHaveLength(1);
    expect(button(cards()[0])).toBeNull();
  });

  it('fr_sen_002_a_station_without_a_sensor_transport_has_no_sensor_control', async () => {
    transports = [];
    await show(<DeviceManager canSelect />);
    expect(container.querySelector('.sensor-switch')).toBeNull();
    expect(container.querySelector('[data-setting-key="sensors.enabled"]')).toBeNull();
  });

  it('fr_sen_009_the_switch_of_the_live_values_is_a_setting_of_the_browser', async () => {
    await show(<DeviceManager canSelect />);
    act(() => container.querySelector<HTMLInputElement>('.sensor-switch input')?.click());
    expect(localStorage.getItem('oosst.v1.view.live.sensor_values')).toContain('true');
  });
});

describe('FR-SEN-009 the live values', () => {
  const force = new Uint8Array(32);
  const view = new DataView(force.buffer);
  view.setUint8(0, 0x10);
  view.setUint8(1, 1);
  view.setUint16(2, 1, true);
  view.setFloat32(28, 12.34, true);

  it('fr_sen_009_an_old_value_shows_no_data', async () => {
    sources = [sensor('a')];
    liveSensors.welcome({ 'sensor.trigger.force.v1': 0x10 });
    await show(<SensorValues />);
    const tile = () => container.querySelector('.live-tile')?.textContent;
    expect(tile()).toBe('Trigger forceno data');
    liveSensors.receive(force.buffer, performance.now());
    await wait(300);
    expect(tile()).toBe('Trigger force12.3N');
    await wait(5300);
    expect(tile()).toBe('Trigger forceno data');
  });

  it('fr_sen_009_the_page_wants_no_values_after_the_view_ends', async () => {
    await show(<SensorValues />);
    expect(liveSensors.wanted).toBe(true);
    expect(container.textContent).toContain('No sensor is selected.');
    await show(<p />);
    expect(liveSensors.wanted).toBe(false);
  });
});

describe('FR-SEN-006 the sensors in the readiness', () => {
  const ready: Readiness = {
    camera: {
      status: 'ok',
      device_id: 'cam',
      link: 'idle',
      requested_fps: null,
      delivered_fps: null,
      rate_high: false,
    },
    microphone: { status: 'ok', device_id: 'mic', link: 'connected' },
    calibration: { status: 'ok', warnings: [], age_days: 3, max_age_days: 14 },
    disk: { status: 'ok', free_bytes: 2048, min_free_bytes: 1024 },
  };
  const text = (readiness: Readiness) => readinessLines(readiness, String).sensors;

  it('fr_sen_006_a_sensor_that_is_away_is_a_warning_with_its_name', () => {
    expect(readinessItems(ready).map(({ key }) => key)).not.toContain('sensors');
    const devices = [
      { name: 'Strap', connected: true, error: null },
      { name: 'Shoe', connected: false, error: 'The port is busy.' },
    ];
    const away: Readiness = { ...ready, sensors: { status: 'warn', devices } };
    expect(text(away)).toBe('Shoe is not connected. The port is busy.');
    expect(worstStatus(away)).toBe('warn');
    // A warning gives no banner line: the user can start a session.
    expect(readinessLine(away, String)).toBeNull();
    expect(text({ ...ready, sensors: { status: 'ok', devices: devices.slice(0, 1) } })).toBe('1 connected');
  });
});
