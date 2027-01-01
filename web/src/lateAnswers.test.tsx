import { act, type ReactElement } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import CalibrationProfiles from './CalibrationProfiles';
import CameraSettings from './CameraSettings';
import type { CoachPanelProps } from './coach/panels';
import WhatIfPanel from './coach/WhatIfPanel';
import EquipmentProfiles from './EquipmentProfiles';
import PresetLibrary from './PresetLibrary';
import ShooterProfiles from './ShooterProfiles';
import { typeText } from './testInput';

/**
 * Change `late-answers`: the answer of a former camera, profile or session
 * arrives after another one is shown, and must not replace its data.
 */

declare global {
  // React's act() environment flag for non-RTL tests.
  var IS_REACT_ACT_ENVIRONMENT: boolean;
}

type Handler = (url: string, method: string, body: unknown) => unknown;

const settle = (ms = 20) => act(() => new Promise<void>((done) => setTimeout(done, ms)));

/** A promise that the test resolves. */
function gate<T>() {
  let open: (value: T) => void = () => undefined;
  const promise = new Promise<T>((done) => (open = done));
  return { promise, open };
}

let container: HTMLDivElement;
let root: Root;

function serve(handler: Handler) {
  vi.stubGlobal(
    'fetch',
    vi.fn(async (url: string, init?: RequestInit) => {
      const body = init?.body ? (JSON.parse(String(init.body)) as unknown) : null;
      const answer = await handler(url, init?.method ?? 'GET', body);
      return answer === undefined
        ? Response.json({ error: { message: `no mock of ${url}` } }, { status: 404 })
        : Response.json(answer);
    }),
  );
}

function show(element: ReactElement) {
  act(() => root.render(element));
}

function select(label: string, value: string) {
  const field = container.querySelector<HTMLSelectElement>(`select[aria-label="${label}"]`);
  if (!field) throw new Error(`no field ${label}`);
  act(() => {
    field.value = value;
    field.dispatchEvent(new Event('change', { bubbles: true }));
  });
}

beforeEach(() => {
  globalThis.IS_REACT_ACT_ENVIRONMENT = true;
  container = document.createElement('div');
  document.body.append(container);
  root = createRoot(container);
});

afterEach(() => {
  act(() => root.unmount());
  container.remove();
  localStorage.clear();
  vi.unstubAllGlobals();
});

const camera = (id: string) => ({
  id,
  name: `Camera ${id}`,
  available: true,
  diagnostic: null,
  identity: null,
});
const mode = (width: number) => ({
  fourcc: 'MJPG',
  width,
  height: 480,
  interval_numerator: 1,
  interval_denominator: 60,
});
const modes = (width: number) => ({
  formats: [
    {
      fourcc: 'MJPG',
      description: 'MJPG',
      sizes: [
        {
          width,
          height: 480,
          frame_rates: [
            { interval_numerator: 1, interval_denominator: 60, fps: 60, range: null, bandwidth: null },
          ],
        },
      ],
    },
  ],
  fallback_mode: null,
  usb: null,
});

const settings = {
  selected_device_id: 'a',
  modes: { a: mode(640), b: mode(800) },
  calibrations: {},
};
/** The answers that do not belong to the test. */
function other(url: string): unknown {
  if (url.endsWith('/devices/cameras')) return [camera('a'), camera('b')];
  if (url.endsWith('/settings') || url.endsWith('/settings/camera')) return settings;
  if (url.endsWith('/targets')) return [{ id: 'issf_10m_air_pistol', name: 'Pistol' }];
  if (url.endsWith('/a/modes')) return modes(640);
  if (url.endsWith('/b/modes')) return modes(800);
  if (url.endsWith('/controls')) return [];
  return undefined;
}
const band = () => container.querySelector('.modes-band')?.textContent ?? '';

describe('FR-SET-005 the versions of a calibration profile', () => {
  const profile = (id: string) => ({
    id,
    equipment_id: 'e',
    target_id: `target-${id}`,
    current_version_id: `${id}1`,
    created_utc: '',
  });
  const answer = (id: string, roll_deg: number) => ({
    versions: [
      {
        id: `${id}1`,
        created_utc: '2026-12-24T10:00:00Z',
        reason: 'wizard',
        parent_id: null,
        params: { roll_deg },
      },
    ],
  });

  it('fr_set_005_the_versions_of_the_former_profile_go_at_once', async () => {
    const second = gate<unknown>();
    serve((url) => {
      if (url.endsWith('/calibration-profiles')) return { profiles: [profile('a'), profile('b')] };
      if (url.endsWith('/equipment')) return { equipment: [] };
      if (url.endsWith('/a/versions')) return answer('a', 1.5);
      if (url.endsWith('/b/versions')) return second.promise;
      return undefined;
    });
    show(<CalibrationProfiles selectedId="a" generation={0} targets={[]} onRestored={() => undefined} />);
    await settle();
    const roll = () => container.querySelector('[data-field="roll"]')?.textContent ?? null;
    expect(roll()).toContain('1.50');
    expect(container.querySelectorAll('.calibration-history > li')).toHaveLength(1);
    select('Calibration profile', 'b');
    expect(roll()).toBeNull();
    expect(container.querySelectorAll('.calibration-history > li')).toHaveLength(0);
    second.open(answer('b', -2));
    await settle();
    expect(roll()).toContain('-2.00');
  });
});

describe('FR-CAP-002 the mode of a former camera', () => {
  function selectCamera(id: string) {
    const field = [...container.querySelectorAll('select')].find((item) =>
      [...item.options].some((option) => option.value === 'b'),
    );
    if (!field) throw new Error('no camera field');
    act(() => {
      field.value = id;
      field.dispatchEvent(new Event('change', { bubbles: true }));
    });
  }

  it('fr_cap_002_the_modes_of_the_former_camera_go_at_once', async () => {
    const second = gate<unknown>();
    serve((url) => (url.endsWith('/b/modes') ? second.promise : other(url)));
    show(<CameraSettings target="issf_10m_air_pistol" onTarget={() => undefined} />);
    await settle(60);
    expect(band()).toContain('640');
    selectCamera('b');
    await settle();
    expect(band()).not.toContain('640');
    expect(band()).toContain('Loading camera modes...');
    second.open(modes(800));
    await settle();
    expect(band()).toContain('800');
  });

  it('fr_cap_002_a_late_mode_answer_of_the_former_camera_is_ignored', async () => {
    const change = gate<unknown>();
    const writes: string[] = [];
    serve((url, method) => {
      if (!url.endsWith('/mode') || method !== 'PUT') return url.endsWith('/a/modes') ? two : other(url);
      writes.push(url);
      return change.promise;
    });
    const two = modes(640);
    two.formats[0].sizes.push(modes(1280).formats[0].sizes[0]);
    show(<CameraSettings target="issf_10m_air_pistol" onTarget={() => undefined} />);
    await settle(60);
    const sizes = [...container.querySelectorAll<HTMLSelectElement>('.modes-band select')].find((item) =>
      [...item.options].some((option) => option.value.includes('1280')),
    );
    if (!sizes) throw new Error('no size field');
    act(() => {
      sizes.value = [...sizes.options].find((option) => option.value.includes('1280'))!.value;
      sizes.dispatchEvent(new Event('change', { bubbles: true }));
    });
    await settle();
    expect(writes).toEqual(['/api/v1/devices/cameras/a/mode']);
    selectCamera('b');
    await settle();
    expect(band()).toContain('800');
    const shown = band();
    change.open(mode(1280));
    await settle();
    expect(band()).toBe(shown);
  });

  it('fr_cap_002_a_late_target_check_of_the_former_camera_is_ignored', async () => {
    const check = gate<unknown>();
    serve((url) => (url.endsWith('/a/detection') ? check.promise : other(url)));
    show(<CameraSettings target="issf_10m_air_pistol" onTarget={() => undefined} />);
    await settle(60);
    const result = () => container.querySelector('.detection-result')?.textContent;
    const button = [...container.querySelectorAll('button')].find(
      (item) => item.textContent?.trim() === 'Find target',
    );
    if (!button) throw new Error('no button');
    act(() => button.click());
    await settle();
    const before = result();
    selectCamera('b');
    await settle();
    check.open({
      found: true,
      center_x_px: 1,
      center_y_px: 2,
      radius_px: 30,
      confidence: 0.9,
      quality: 'ok',
    });
    await settle();
    expect(result()).not.toContain('Checking');
    expect(result()).toBe(before);
  });
});

describe('FR-CAP-001 a slow camera does not delay the stored values', () => {
  const calibration = (px_per_nominal_mm: number) => ({
    target_id: 'issf_10m_air_pistol',
    px_per_nominal_mm,
    image_width: 640,
    image_height: 480,
    zero_x_mm: 0,
    zero_y_mm: 0,
    quality_warning: null,
  });
  const stored = (scale: number) => ({
    ...settings,
    calibrations: { 'a|issf_10m_air_pistol': calibration(scale) },
  });

  it('fr_cap_001_the_targets_and_the_scale_show_before_the_cameras', async () => {
    const cameras = gate<unknown>();
    serve((url) => {
      if (url.endsWith('/devices/cameras')) return cameras.promise;
      return url.endsWith('/settings') ? stored(1.7) : other(url);
    });
    show(<CameraSettings target="issf_10m_air_pistol" onTarget={() => undefined} />);
    await settle(60);
    expect(container.textContent).toContain('Pistol');
    expect(container.textContent).toContain('1.700 px/mm');
    cameras.open([camera('a'), camera('b')]);
    await settle();
    expect(container.textContent).toContain('1.700 px/mm');
  });

  it('fr_cap_001_the_camera_list_says_that_it_loads', async () => {
    const cameras = gate<unknown>();
    serve((url) => {
      if (url.endsWith('/devices/cameras')) return cameras.promise;
      return url.endsWith('/settings') ? { ...settings, selected_device_id: null } : other(url);
    });
    show(<CameraSettings target="issf_10m_air_pistol" onTarget={() => undefined} />);
    await settle(60);
    const field = () => container.querySelector('#camera-device')?.textContent;
    expect(field()).toBe('Loading cameras...');
    cameras.open([]);
    await settle();
    expect(field()).not.toContain('Loading');
  });

  it('fr_cal_004_a_scale_lock_during_a_slow_modes_read_stays', async () => {
    const modesRead = gate<unknown>();
    serve((url) => {
      if (url.endsWith('/a/modes')) return modesRead.promise;
      if (url.endsWith('/calibration/scale')) return calibration(2.5);
      return url.endsWith('/settings') ? stored(1.7) : other(url);
    });
    show(<CameraSettings target="issf_10m_air_pistol" onTarget={() => undefined} />);
    await settle(60);
    const button = [...container.querySelectorAll('button')].find(
      (item) => item.textContent?.trim() === 'Lock scale',
    );
    act(() => button?.click());
    await settle();
    expect(container.textContent).toContain('2.500 px/mm');
    modesRead.open(modes(640));
    await settle();
    expect(container.textContent).toContain('2.500 px/mm');
  });
});

describe('NFR-USA-005 a failed read does not say "Loading"', () => {
  it.each([
    ['shooters', <ShooterProfiles />],
    ['equipment profiles', <EquipmentProfiles />],
    ['presets', <PresetLibrary />],
  ])('nfr_usa_005_the_list_of_%s_shows_only_the_error', async (_name, element) => {
    const read = gate<unknown>();
    serve(() => read.promise);
    show(element);
    await settle();
    expect(container.textContent).toContain('Loading');
    read.open(undefined);
    await settle();
    expect(container.querySelector('[role="alert"]')).not.toBeNull();
    expect(container.textContent).not.toContain('Loading');
  });

  it('nfr_usa_005_the_camera_modes_and_controls_say_that_the_read_failed', async () => {
    serve((url) => (/modes|controls/.test(url) ? undefined : other(url)));
    show(<CameraSettings target="issf_10m_air_pistol" onTarget={() => undefined} />);
    await settle(60);
    expect(band()).toContain('Could not read the camera modes.');
    expect(container.textContent).toContain('Could not read the camera controls.');
    expect(container.textContent).not.toContain('Loading camera');
  });
});

describe('FR-SHOT-012 a what-if of a former session', () => {
  it('fr_shot_012_a_late_result_of_the_former_session_is_ignored', async () => {
    const replay = gate<unknown>();
    serve((url) => {
      if (url.endsWith('/audio/what-if')) return replay.promise;
      if (url.endsWith('/settings/app'))
        return { settings: { audio: { max_rise_ms: 5, rel_margin_db: 6, fingerprint_min: 0.5 } } };
      return undefined;
    });
    const session = (session_id: string) =>
      show(
        <WhatIfPanel
          {...({ context: { whatIfAccess: true, snapshot: { session_id } } } as unknown as CoachPanelProps)}
        />,
      );
    session('first');
    await settle();
    const field = container.querySelectorAll<HTMLInputElement>('input[type="number"]')[1];
    typeText(field, '7');
    const run = [...container.querySelectorAll('button')].find((item) => item.textContent === 'Run');
    act(() => run?.click());
    await settle();
    session('second');
    replay.open({
      events: [
        { id: 1, t_us: 1, old: { decision: 'accepted' }, new: { decision: 'rejected', reason: 'level' } },
      ],
    });
    await settle();
    expect(container.querySelector('[data-event-id]')).toBeNull();
    // The panel is ready for a run in the new session.
    expect(run?.disabled).toBe(false);
  });
});
