import { act, type ReactElement } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import CameraSettings from './CameraSettings';
import DeviceManager from './DeviceManager';
import NetworkSettings from './NetworkSettings';

/** The loads of the views (NFR-USA-009): errors that end, and one read at a time. */

declare global {
  // React's act() environment flag for non-RTL tests.
  var IS_REACT_ACT_ENVIRONMENT: boolean;
}

/** The answer of the station: a value, a promise, or `undefined` for a refusal. */
type Station = (url: string, method: string) => unknown;

let container: HTMLDivElement;
let root: Root;
let requests: string[];

const wait = (ms = 0) => act(() => vi.advanceTimersByTimeAsync(ms));
const alerts = () => [...container.querySelectorAll('[role="alert"]')].map((item) => item.textContent);
const count = (path: string) => requests.filter((url) => url === path).length;

async function show(element: ReactElement, station?: Station) {
  if (station)
    vi.stubGlobal('fetch', async (url: string, init?: RequestInit) => {
      requests.push(url);
      const answer = await station(url, init?.method ?? 'GET');
      return answer === undefined
        ? Response.json({ error: { message: 'refused' } }, { status: 500 })
        : Response.json(answer);
    });
  act(() => root.render(element));
  await wait();
}

beforeEach(() => {
  globalThis.IS_REACT_ACT_ENVIRONMENT = true;
  vi.useFakeTimers();
  requests = [];
  container = document.createElement('div');
  document.body.append(container);
  root = createRoot(container);
});

afterEach(() => {
  act(() => root.unmount());
  container.remove();
  localStorage.clear();
  vi.useRealTimers();
  vi.unstubAllGlobals();
});

describe('NFR-USA-009 the loads of the Settings view', () => {
  it('nfr_usa_009_the_error_of_a_poll_ends_with_the_next_good_answer', async () => {
    let works = false;
    await show(<NetworkSettings />, (url) => {
      if (url.endsWith('/network'))
        return { lan_enabled: false, mdns: false, urls: [], addresses: [], mdns_state: null };
      if (url.endsWith('/settings/app'))
        return { settings: { network: { lan_enabled: false, mdns: false } } };
      if (url.endsWith('/pairing/clients')) return works ? { clients: [] } : undefined;
      return undefined;
    });
    expect(alerts()).toEqual(['Network settings: refused']);
    works = true;
    await wait(6000);
    expect(alerts()).toEqual([]);
  });

  it('nfr_usa_009_a_slow_station_gets_one_read_at_a_time', async () => {
    let end: (value: unknown) => void = () => undefined;
    await show(<DeviceManager />, () => new Promise((done) => (end = done)));
    await wait(20_000);
    expect(count('/api/v1/devices/sources')).toBe(1);
    end([]);
    await wait(5000);
    expect(count('/api/v1/devices/sources')).toBe(2);
  });
});

describe('NFR-USA-009 the loads of the Camera page', () => {
  const mode = { fourcc: 'MJPG', width: 640, height: 480, interval_numerator: 1, interval_denominator: 60 };
  const rate = { interval_numerator: 1, interval_denominator: 60, fps: 60, range: null, bandwidth: null };
  const stored = { selected_device_id: 'a', modes: { a: mode }, calibrations: {} };
  const camera: Station = (url) => {
    if (url.endsWith('/devices/cameras')) return [{ id: 'a', name: 'Camera a', available: true }];
    if (url.endsWith('/a/modes'))
      return {
        formats: [
          { fourcc: 'MJPG', description: 'MJPG', sizes: [{ width: 640, height: 480, frame_rates: [rate] }] },
        ],
      };
    if (url.endsWith('/settings') || url.endsWith('/settings/camera')) return stored;
    if (url.endsWith('/settings/app')) return { settings: { d1: { threshold: 90, threshold_mode: 'otsu' } } };
    if (/controls|targets|sources$/.test(url)) return [];
    return {};
  };
  const click = (text: string) => {
    const button = [...container.querySelectorAll('button')].find((item) => item.textContent?.includes(text));
    if (!button) throw new Error(`no button ${text}`);
    act(() => button.click());
  };

  it('nfr_usa_009_the_page_reads_the_stored_values_one_time', async () => {
    await show(<CameraSettings />, camera);
    await wait(50);
    expect(container.querySelector('.modes-band')?.textContent).toContain('Active: MJPG 640');
    expect(count('/api/v1/settings')).toBe(1);
    expect(count('/api/v1/settings/app')).toBe(1);
    expect(count('/api/v1/devices/cameras/a/modes')).toBe(1);
  });

  it('nfr_usa_009_the_error_of_the_frame_rates_ends_with_the_next_good_answer', async () => {
    let works = false;
    await show(<CameraSettings />, (url, method) => {
      if (url.endsWith('/performance')) return works ? null : undefined;
      return camera(url, method);
    });
    click('Start preview');
    await wait(50);
    expect(alerts()).toContain('refused');
    works = true;
    await wait(1100);
    expect(alerts()).toEqual([]);
  });
});
