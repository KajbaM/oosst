import { readFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { act, type ReactElement } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, beforeAll, beforeEach, describe, expect, it, vi } from 'vitest';
import { core_version, initSync } from '../pkg/oosst_wasm';
import { pollAppSettings, resetAppSettings } from './appSettings';
import AudioSettings from './AudioSettings';
import CalibrationSettings from './CalibrationSettings';
import CalibrationWizard from './CalibrationWizard';
import CameraSettings from './CameraSettings';
import DetectionSettings from './DetectionSettings';
import DeviceManager from './DeviceManager';
import schema from './generated/settings.schema.json';
import HubView from './hub/HubView';
import NetworkSettings from './NetworkSettings';
import { useSessionNotes } from './notes';
import { defaultAt } from './settingsSchema';
import TargetSwapDialog from './TargetSwapDialog';
import ToolsView from './tools/ToolsView';
import type { Snapshot } from './types';

// The hub imports the History, and uPlot needs `matchMedia`.
vi.mock('uplot', () => ({ default: class {} }));
// jsdom has no IntersectionObserver. The detection panel has its own tests.
vi.mock('./EnvelopePlot', () => ({ default: () => null }));
vi.mock('./AudioDetectionPanel', () => ({ default: () => null }));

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

const click = (text: string) => {
  const button = [...container.querySelectorAll('button')].find((item) => item.textContent?.includes(text));
  if (!button) throw new Error(`no button ${text}`);
  act(() => button.click());
};

async function show(element: ReactElement, station?: Station) {
  if (station)
    vi.stubGlobal('fetch', async (url: string, init?: RequestInit) => {
      // The preview has no picture yet.
      if (url.includes('/preview?')) return new Promise<Response>(() => undefined);
      requests.push(url);
      const answer = await station(url, init?.method ?? 'GET');
      return answer === undefined
        ? Response.json({ error: { message: 'refused' } }, { status: 500 })
        : Response.json(answer);
    });
  act(() => root.render(element));
  await wait();
}

beforeAll(() => {
  initSync({ module: readFileSync(resolve(import.meta.dirname, '../pkg/oosst_wasm_bg.wasm')) });
});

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
  window.location.hash = '';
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
    if (url.endsWith('/devices/sensors')) return { enabled: false, transports: [] };
    return {};
  };
  it('nfr_usa_009_the_page_reads_the_stored_values_one_time', async () => {
    await show(<CameraSettings target="issf_10m_air_pistol" onTarget={() => undefined} />, camera);
    await wait(50);
    expect(container.querySelector('.modes-band')?.textContent).toContain('Active: MJPG 640');
    expect(count('/api/v1/settings')).toBe(1);
    expect(count('/api/v1/settings/app')).toBe(1);
    expect(count('/api/v1/devices/cameras/a/modes')).toBe(1);
  });

  it('fr_set_012_the_threshold_shows_a_change_of_another_browser', async () => {
    localStorage.setItem('oosst.v1.view.ui_mode', 'advanced');
    window.location.hash = '#settings/detection';
    resetAppSettings();
    const settings = Object.fromEntries(
      Object.keys(schema.properties).map((group) => [group, defaultAt<object>(group)]),
    );
    let threshold = 90;
    await show(<CameraSettings target="issf_10m_air_pistol" onTarget={() => undefined} />, (url, method) =>
      url.endsWith('/settings/app')
        ? { settings: { ...settings, d1: { ...settings.d1, threshold, threshold_mode: 'fixed' } } }
        : url.endsWith('/performance')
          ? null
          : camera(url, method),
    );
    const poll = () => act(async () => void (await pollAppSettings()));
    await poll();
    const field = () => container.querySelector<HTMLInputElement>('.detection-threshold input')?.value;
    expect(field()).toBe('90');
    threshold = 140;
    await poll();
    await wait(50);
    expect(field()).toBe('140');
  });

  it('fr_cap_001_the_list_shows_the_id_only_for_two_equal_names', async () => {
    const list = ['a', 'b', 'c'].map((id) => ({
      id,
      name: id === 'c' ? 'Camera c' : 'Camera',
      available: true,
    }));
    await show(<CameraSettings target="issf_10m_air_pistol" onTarget={() => undefined} />, (url, method) =>
      url.endsWith('/devices/cameras') ? list : camera(url, method),
    );
    await wait(50);
    const options = [...container.querySelectorAll('option')].map((option) => option.textContent);
    expect(options.slice(0, 3)).toEqual(['Camera · a', 'Camera · b', 'Camera c']);
  });

  it('nfr_usa_009_the_error_of_the_frame_rates_ends_with_the_next_good_answer', async () => {
    let works = false;
    await show(<CameraSettings target="issf_10m_air_pistol" onTarget={() => undefined} />, (url, method) => {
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

describe('NFR-USA-009 the loads of the calibration and of the sound', () => {
  const version = {
    id: 'v1',
    created_utc: '2026-12-24T10:00:00Z',
    reason: 'manual',
    parent_id: null,
    params: { orientation: { rotate: 180, mirror_h: true, mirror_v: false }, roll_deg: 2, zero_mm: [0, 0] },
  };
  const profile = { id: 'p', equipment_id: 'e', target_id: 't', current_version_id: 'v1', created_utc: '' };
  const calibration = (
    <CalibrationSettings
      targetId="t"
      targets={[]}
      revision={0}
      onOrientation={() => undefined}
      onStored={() => undefined}
    />
  );
  const station: Station = (url) => {
    if (url.includes('/current?')) return { profile, version };
    if (url.endsWith('/versions')) return { versions: [version] };
    if (url.endsWith('/calibration-profiles')) return { profiles: [profile] };
    if (url.endsWith('/equipment')) return { equipment: [] };
    return { settings: {} };
  };
  const field = (name: string) => {
    const label = [...container.querySelectorAll('label')].find((item) => item.textContent?.includes(name));
    const control = label && document.getElementById(label.htmlFor);
    if (!control) throw new Error(`no field ${name}`);
    return control as HTMLInputElement;
  };

  it('nfr_usa_009_a_field_without_its_stored_value_takes_no_input', async () => {
    // A change sends all values of the form, so a default value would replace a stored one.
    let end: (value: unknown) => void = () => undefined;
    await show(calibration, (url, method) =>
      url.includes('/current?') ? new Promise((done) => (end = done)) : station(url, method),
    );
    expect(field('Rotat').disabled).toBe(true);
    end({ profile, version });
    await wait();
    expect(field('Rotat').disabled).toBe(false);
    expect(field('Rotat').value).toBe('180');
  });

  it('nfr_usa_009_the_calibration_page_reads_each_list_one_time', async () => {
    await show(calibration, station);
    await wait(50);
    expect(count('/api/v1/calibration-profiles')).toBe(1);
    expect(count('/api/v1/equipment')).toBe(1);
  });

  it('nfr_usa_009_a_late_poll_does_not_replace_the_answer_of_a_command', async () => {
    const wizard = { finished: false, current: null, steps: [], base: null, params: null };
    const state = { active: true, target_id: 't', wizard, storage: null };
    const polls: ((value: unknown) => void)[] = [];
    await show(<CalibrationWizard targetId="t" deviceId="" onVersion={() => undefined} />, (_, method) => {
      if (method !== 'GET') return { ...state, active: false };
      return polls.length === 0 && polls.push(() => undefined)
        ? state
        : new Promise((done) => polls.push(done));
    });
    await wait(1000);
    expect(polls.length).toBeGreaterThan(1);
    click('Stop wizard');
    await wait();
    expect(container.textContent).toContain('Start wizard');
    for (const answer of polls) answer(state);
    await wait();
    expect(container.textContent).toContain('Start wizard');
  });

  it('fr_cal_007_a_refused_start_shows_the_wizard_that_runs_already', async () => {
    const wizard = { finished: false, current: null, steps: [], base: null, params: null };
    let runs = false;
    await show(<CalibrationWizard targetId="t" deviceId="" onVersion={() => undefined} />, (_, method) =>
      method === 'GET' ? { active: runs, target_id: 't', wizard, storage: null } : undefined,
    );
    // Another device starts the wizard; this page does not know it.
    runs = true;
    click('Start wizard');
    await wait();
    expect(alerts().join()).toContain('refused');
    expect(container.textContent).toContain('Stop wizard');
  });

  it('nfr_usa_009_the_error_of_a_poll_stays_until_the_next_good_answer', async () => {
    let answers: unknown = { active: true, target_id: 'b', wizard: {}, storage: null };
    const dialog = (
      <TargetSwapDialog
        swap={{ from: 'a', to: 'b', scale: null } as never}
        snapshot={{ input_mode: 'camera', actions: {} } as unknown as Snapshot}
        targetName="B"
        canRelock
      />
    );
    await show(dialog, () => answers);
    answers = undefined;
    await wait(450);
    const shown = alerts().filter((text) => text?.includes('refused'));
    expect(shown).toHaveLength(1);
    // The next poll does not end, so the error still applies.
    answers = new Promise(() => undefined);
    await wait(450);
    expect(alerts().filter((text) => text?.includes('refused'))).toEqual(shown);
  });

  it('nfr_usa_009_the_counters_of_two_cameras_do_not_mix', async () => {
    const method = { available: true, runs: 1, found: 1, used: 1, mean_us: 1, unavailable: 0 };
    const detection = {
      detector: { fusion: 'single', primary: 'D1', consensus_set: ['D1'] },
      calls: 1,
      fused: 1,
      mean_us: 1,
      methods: { D1: method, D2: method, D3: method },
    };
    const camera = (id: string) => (
      <DetectionSettings deviceId={id} debugView="raw" onDebugViewChange={() => undefined} previewing />
    );
    const answer: Station = (url) => {
      const counts = { rej_faint: 0, rej_no_candidate: 0 };
      if (url.includes('/a/'))
        return { running: true, detection, tracker: { ...counts, processed: 100, rej_confidence: 0 } };
      if (url.includes('/b/'))
        return { running: true, detection, tracker: { ...counts, processed: 1000, rej_confidence: 800 } };
      return undefined;
    };
    await show(camera('a'), answer);
    await show(camera('b'));
    expect(container.querySelector('[aria-label="Detection confidence warning"]')).toBeNull();
  });

  it('nfr_usa_009_the_error_of_the_level_poll_ends_with_the_next_good_answer', async () => {
    let works = false;
    const config = { device_id: 'auto', threshold_dbfs: -20, refractory_ms: 200, av_offset_ms: 0 };
    await show(<AudioSettings />, (url) => {
      if (url.endsWith('/api/v1/audio')) return works ? { running: false, config } : undefined;
      return url.endsWith('/audio') ? [] : { settings: {} };
    });
    expect(alerts()).toContain('refused');
    works = true;
    await wait(300);
    expect(alerts()).not.toContain('refused');
  });
});

describe('NFR-USA-009 the loads of the Tools and of the hub', () => {
  it('fr_tool_002_a_failed_read_of_the_disciplines_starts_again', async () => {
    let works = false;
    await show(<ToolsView />, (url) => {
      if (url.endsWith('/disciplines')) return works ? { disciplines: [] } : undefined;
      return { settings: {} };
    });
    expect(alerts()).toEqual(['Could not load the disciplines or the target: refused']);
    works = true;
    await wait(5000);
    expect(alerts()).toEqual([]);
    await wait(20_000);
    expect(count('/api/v1/disciplines')).toBe(2);
  });

  it('fr_tool_002_a_typed_value_stays_when_the_equipment_arrives_later', async () => {
    resetAppSettings();
    window.history.replaceState(null, '', '/#tools/lens');
    let end: (value: unknown) => void = () => undefined;
    await show(<ToolsView />, (url) => {
      if (url.endsWith('/disciplines')) return { disciplines: [] };
      if (url.endsWith('/api/v1/settings')) return {};
      return new Promise((done) => (end = done));
    });
    const width = () => container.querySelector<HTMLInputElement>('#tool-width-px')!;
    act(() => {
      Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value')?.set?.call(width(), '1000');
      width().dispatchEvent(new Event('input', { bubbles: true }));
    });
    end({ settings: { camera: { width: 1920, height: 1080 } } });
    await wait();
    window.history.replaceState(null, '', '/');
    expect(width().value).toBe('1000');
    expect(container.querySelector<HTMLInputElement>('#tool-height-px')?.value).toBe('1080');
  });

  it('nfr_usa_009_a_failed_station_list_is_not_an_empty_list', async () => {
    await show(<HubView />, () => undefined);
    expect(alerts()).toContain('Could not read the station list: refused');
    expect(container.querySelector('.hub-empty')).toBeNull();
  });

  it('fr_hub_004_a_page_from_before_an_update_of_the_hub_tells_it', async () => {
    let version = core_version();
    const list = () => ({ stations: [], time_unix_ms: Date.now(), core_version: version });
    await show(<HubView />, (url) => (url === '/api/v1/hub/stations' ? list() : undefined));
    expect(alerts().join()).not.toContain('another version');
    version = '99.0.0';
    await wait(2_000);
    expect(alerts().join()).toContain(`this page has ${core_version()}, and the hub runs 99.0.0.`);
    // It shows in each view, also in the results.
    click('Results');
    expect(alerts().join()).toContain('the hub runs 99.0.0.');
  });

  it('nfr_usa_009_a_slow_hub_gets_one_read_of_the_list_at_a_time', async () => {
    await show(<HubView />, () => new Promise(() => undefined));
    await wait(10_000);
    expect(count('/api/v1/hub/stations')).toBe(1);
  });
});

describe('FR-COACH-005 the notes of a session', () => {
  it('fr_coach_005_no_render_shows_the_notes_of_the_former_session', async () => {
    const renders: string[] = [];
    function Probe({ session }: { session: string }) {
      const { notes } = useSessionNotes(session, 0);
      renders.push(`${session}: ${notes.map((note) => note.text).join()}`);
      return null;
    }
    const note = { id: 'n', session_id: 'a', shot_id: null, shot_number: null, t_us: 1 };
    const stored = { ...note, text: 'flinch', author_role: 'coach', client_name: 'tablet', created_utc: '' };
    await show(<Probe session="a" />, (url) => (url.includes('/a/') ? [stored] : []));
    expect(renders.at(-1)).toBe('a: flinch');
    await show(<Probe session="b" />);
    expect(renders).not.toContain('b: flinch');
    expect(renders.at(-1)).toBe('b: ');
  });

  it('fr_coach_005_a_lost_connection_keeps_the_notes', async () => {
    const renders: string[] = [];
    function Probe({ connection }: { connection: number }) {
      const { notes } = useSessionNotes('a', connection);
      renders.push(notes.map((note) => note.text).join());
      return null;
    }
    const path = '/api/v1/sessions/a/annotations';
    const note = { id: 'n', session_id: 'a', shot_id: null, shot_number: null, t_us: 1, created_utc: '' };
    let text = 'flinch';
    await show(<Probe connection={-1} />, () => [
      { ...note, text, author_role: 'coach', client_name: 'tablet' },
    ]);
    expect(requests).toEqual([]);
    await show(<Probe connection={0} />);
    expect(renders.at(-1)).toBe('flinch');
    renders.length = 0;
    await show(<Probe connection={-1} />);
    await wait(60_000);
    expect(count(path)).toBe(1);
    // Another client changed the note while this client had no connection.
    text = 'late';
    await show(<Probe connection={1} />);
    expect(count(path)).toBe(2);
    expect(renders.at(-1)).toBe('late');
    expect(new Set(renders)).toEqual(new Set(['flinch', 'late']));
  });
});
