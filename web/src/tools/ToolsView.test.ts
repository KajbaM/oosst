/// <reference types="node" />
import { resetAppSettings } from '../appSettings';
import { readFileSync } from 'node:fs';
import { dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { act, createElement } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, beforeAll, beforeEach, describe, expect, it, vi } from 'vitest';
import { initSync } from '../../pkg/oosst_wasm';
import ToolsView from './ToolsView';

declare global {
  // React's act() environment flag for non-RTL tests.
  var IS_REACT_ACT_ENVIRONMENT: boolean;
}

const here = dirname(fileURLToPath(import.meta.url));
const data = (name: string) => readFileSync(resolve(here, '../../../data', name), 'utf8');

function respond(body: string) {
  return Promise.resolve(new Response(body, { status: 200 }));
}

/** Sets the value of a controlled input the way a user does. */
function type(input: HTMLInputElement, value: string) {
  const setter = Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value')?.set;
  setter?.call(input, value);
  input.dispatchEvent(new Event('input', { bubbles: true }));
}

/** Two counted shots with the centre (−4, 2) mm, and one deleted shot. */
const SESSION_WITH_SHOTS = {
  title: 'Morning',
  shots: [
    {
      number: 1,
      x_mm: -6,
      y_mm: 1,
      score_int: 9,
      score_tenths: 95,
      inner_ten: false,
      status: 'valid',
      kind: 'practice',
    },
    {
      number: 2,
      x_mm: -2,
      y_mm: 3,
      score_int: 9,
      score_tenths: 95,
      inner_ten: false,
      status: 'valid',
      kind: 'practice',
    },
    {
      number: 3,
      x_mm: 60,
      y_mm: 60,
      score_int: 9,
      score_tenths: 95,
      inner_ten: false,
      status: 'deleted',
      kind: 'practice',
    },
  ],
};

let equipment: Record<string, unknown> = {};
let session: Record<string, unknown> = {};
/** `GET /api/v1/settings`: the camera store of the equipment profile. */
let cameras: Record<string, unknown> = {};

beforeAll(() => {
  initSync({ module: readFileSync(resolve(here, '../../pkg/oosst_wasm_bg.wasm')) });
});

describe('FR-TOOL-002 FR-TOOL-003 FR-TOOL-004 Tools view', () => {
  let container: HTMLDivElement;
  let root: Root;

  beforeEach(() => {
    resetAppSettings();
    globalThis.IS_REACT_ACT_ENVIRONMENT = true;
    localStorage.clear();
    // These tests use advanced settings: start in the advanced mode (FR-UI-008).
    localStorage.setItem('oosst.v1.view.ui_mode', 'advanced');
    equipment = { lens: { focal_mm: null, pixel_pitch_mm: null }, camera: { width: 640 } };
    cameras = {};
    vi.stubGlobal(
      'fetch',
      vi.fn((url: string) => {
        if (url.endsWith('/api/v1/disciplines')) return respond(data('disciplines.json'));
        const targetId = /\/api\/v1\/targets\/([a-z0-9_]+)$/.exec(url)?.[1];
        if (targetId) return respond(data(`targets/${targetId}.json`));
        if (url.endsWith('/api/v1/session')) return respond(JSON.stringify(session));
        if (url.endsWith('/api/v1/settings')) return respond(JSON.stringify(cameras));
        if (url.endsWith('/api/v1/settings/app')) return respond(JSON.stringify({ settings: equipment }));
        return Promise.resolve(new Response('{}', { status: 404 }));
      }),
    );
    container = document.createElement('div');
    document.body.append(container);
    root = createRoot(container);
  });

  afterEach(() => {
    act(() => root.unmount());
    container.remove();
    vi.unstubAllGlobals();
    window.history.replaceState(null, '', '/');
  });

  async function render(hash: string) {
    window.history.replaceState(null, '', `/${hash}`);
    await act(async () => {
      root.render(createElement(ToolsView));
    });
    // Disciplines, target and equipment load in sequence.
    for (let i = 0; i < 4; i += 1) await act(async () => {});
  }

  const output = (name: string) => container.querySelector(`[data-output="${name}"]`)?.textContent ?? null;
  const input = (key: string) =>
    container.querySelector<HTMLInputElement>(`input[data-setting-key="${key}"]`)!;

  it('fr_tool_003 shows the scale and sizes with the default inputs', async () => {
    await render('#tools/reduced');
    expect(output('k')).toBe('0.5327');
    expect(output('card')).toContain('90.6');
    expect(output('black')).toContain('31.7');
    expect(output('ten')).toContain('6.1');
    expect(output('height')).toContain('1.493');
    expect(output('angle')).toContain('−1.07');
    expect(output('a4')).toContain('10.00');
  });

  it('fr_tool_002 hides the height for an eye height out of range', async () => {
    await render('#tools/reduced');
    await act(async () => type(input('tools.eye_height_m'), '2.5'));
    expect(container.querySelector('[data-field-error="tools.eye_height_m"]')).not.toBeNull();
    expect(output('height')).toBeNull();
  });

  it('fr_tool_003 shows the field message when D is longer than D_nom', async () => {
    await render('#tools/reduced');
    await act(async () => type(input('tools.practice_distance_m'), '12'));
    expect(container.querySelector('[data-field-error="tools.practice_distance_m"]')).not.toBeNull();
    expect(output('k')).toBeNull();
  });

  it('fr_tool_003 keeps the inputs per client', async () => {
    await render('#tools/reduced');
    await act(async () => type(input('tools.practice_distance_m'), '3'));
    expect(localStorage.getItem('oosst.v1.view.tools.practice_distance_m')).toBe('3');
    act(() => root.unmount());
    root = createRoot(container);
    await render('#tools/reduced');
    expect(input('tools.practice_distance_m').value).toBe('3');
  });

  it('fr_tool_004 starts from the equipment profile values', async () => {
    equipment = { lens: { focal_mm: 50, pixel_pitch_mm: 0.0045 }, camera: { width: 1280 } };
    await render('#tools/lens');
    expect(input('tools.lens.pixel_pitch_um').value).toBe('4.5');
    expect(container.querySelector<HTMLInputElement>('input[name="width_px"]')!.value).toBe('1280');
    expect(container.querySelector<HTMLInputElement>('input[name="focal_mm"]')!.value).toBe('50');
    expect(output('black_px')).not.toBeNull();
    // The change in the tool does not reach the station.
    const calls = (fetch as unknown as ReturnType<typeof vi.fn>).mock.calls;
    expect(calls.every(([, init]) => !init || (init as RequestInit).method === undefined)).toBe(true);
  });

  it('fr_tool_004 starts from the mode of the selected camera', async () => {
    cameras = {
      selected_device_id: 'cam-b',
      modes: { 'cam-a': { width: 640, height: 480 }, 'cam-b': { width: 1920, height: 1200 } },
    };
    await render('#tools/lens');
    expect(container.querySelector<HTMLInputElement>('input[name="width_px"]')!.value).toBe('1920');
    expect(container.querySelector<HTMLInputElement>('input[name="height_px"]')!.value).toBe('1200');
  });

  it('fr_tool_004 gives the focal length and warns outside 80-200 px', async () => {
    await render('#tools/lens');
    expect(output('focal')).toContain('47.3');
    expect(output('px_per_mm')).toContain('1.68');
    expect(output('fov')).toContain('381');
    expect(container.querySelector('[data-range-warning]')).toBeNull();
    await act(async () => type(input('tools.lens.black_px'), '70'));
    expect(container.querySelector('[data-range-warning="acceptable"]')).not.toBeNull();
  });

  it('fr_tool_003 opens the tool of the hash', async () => {
    await render('#tools/lens');
    expect(container.querySelector('[data-tool="lens"]')).not.toBeNull();
    await act(async () => {
      window.location.hash = '#tools/reduced';
      window.dispatchEvent(new HashChangeEvent('hashchange'));
    });
    expect(container.querySelector('[data-tool="reduced"]')).not.toBeNull();
  });

  const byId = (id: string) => container.querySelector<HTMLInputElement>(`#${id}`)!;
  const button = (name: string) =>
    [...container.querySelectorAll<HTMLButtonElement>('button')].find(
      (item) => (item.getAttribute('aria-label') ?? item.textContent) === name,
    )!;

  it('fr_tool_006 compares the usual lenses and marks the first choice', async () => {
    equipment = {
      lens: { focal_mm: null, pixel_pitch_mm: 0.003 },
      camera: { width: 1280, height: 800 },
    };
    localStorage.setItem('oosst.v1.view.tools.practice_distance_m', '10');
    await render('#tools/lens');
    const rows = [...container.querySelectorAll<HTMLElement>('tr[data-focal]')];
    expect(rows.map((row) => row.dataset.focal)).toEqual([
      '6',
      '8',
      '12',
      '16',
      '25',
      '35',
      '50',
      '75',
      '90',
      '100',
    ]);
    const best = rows.filter((row) => row.dataset.verdict === 'best');
    expect(best.map((row) => row.dataset.focal)).toEqual(['50']);
    expect(best[0].textContent).toContain('First choice');
    expect(best[0].textContent).toContain('768 × 480');
    expect(best[0].textContent).toContain('±210 mm');
    expect(rows[0].dataset.verdict).toBe('outside');
  });

  it('fr_tool_006 uses the focal length of a row in the calculator', async () => {
    await render('#tools/lens');
    await act(async () => button('Use 75 mm').click());
    expect(container.querySelector<HTMLInputElement>('input[name="focal_mm"]')!.value).toBe('75');
    expect(button('Use 75 mm').getAttribute('aria-pressed')).toBe('true');
    expect(output('black_px')).toContain('158.5');
  });

  it('fr_tool_007 gives the distance for an existing card', async () => {
    await render('#tools/reduced');
    expect(output('card_distance')).toBeNull();
    await act(async () => type(byId('tool-measured-black'), '20'));
    // 20 / 59.5 · 10.7 − 0.7 = 2.90 m.
    expect(output('card_distance')).toContain('2.90 m');
    await act(async () => button('Use this distance').click());
    expect(input('tools.practice_distance_m').value).toBe('2.90');
    expect(output('black')).toContain('20.0');
  });

  it('fr_tool_007 refuses a card that is larger than the target', async () => {
    await render('#tools/reduced');
    await act(async () => type(byId('tool-measured-black'), '80'));
    expect(output('card_distance')).toBeNull();
    expect(container.querySelector('[role="alert"]')?.textContent).toContain('59.5 mm');
  });

  it('fr_tool_008 gives the clicks for a group centre', async () => {
    await render('#tools/sight');
    expect(output('clicks_x')).toBeNull();
    await act(async () => type(input('tools.sight.click_mm'), '1.5'));
    await act(async () => type(byId('tool-mpi-x'), '-8'));
    await act(async () => type(byId('tool-mpi-y'), '1.5'));
    expect(output('clicks_x')).toBe('5 clicks to the right');
    expect(output('clicks_y')).toBe('1 click down');
    expect(localStorage.getItem('oosst.v1.view.tools.sight.click_mm')).toBe('1.5');
    await act(async () => type(byId('tool-mpi-x'), '5000'));
    expect(output('clicks_x')).toBeNull();
    expect(container.querySelector('[role="alert"]')).not.toBeNull();
  });

  it('fr_tool_008 takes the group of the last session', async () => {
    session = { title: 'Morning', shots: [] };
    await render('#tools/sight');
    await act(async () => button('Use the group of the last session').click());
    expect(container.querySelector('[role="status"]')?.textContent).toContain('no shots');
    session = SESSION_WITH_SHOTS;
    await act(async () => button('Use the group of the last session').click());
    expect(byId('tool-mpi-x').value).toBe('-4.0');
    expect(byId('tool-mpi-y').value).toBe('2.0');
    expect(output('clicks_x')).toBe('4 clicks to the right');
    expect(output('clicks_y')).toBe('2 clicks down');
  });

  it('fr_tool_008 uses the discipline of the session with its group', async () => {
    session = { ...SESSION_WITH_SHOTS, discipline_id: '25m_pistol' };
    await render('#tools/sight');
    const discipline = container.querySelector<HTMLSelectElement>(
      'select[data-setting-key="tools.discipline"]',
    )!;
    expect(discipline.value).toBe('10m_air_pistol');
    await act(async () => button('Use the group of the last session').click());
    expect(discipline.value).toBe('25m_pistol');
    // One click of 1 mm at 10 m moves the impact by 2.5 mm at 25 m.
    expect(output('click_nominal')).toContain('2.50');
    // A discipline that the station does not have keeps the selected one.
    session = { ...SESSION_WITH_SHOTS, discipline_id: 'other' };
    await act(async () => button('Use the group of the last session').click());
    expect(discipline.value).toBe('25m_pistol');
  });

  describe('FR-UI-008 simple mode', () => {
    const keys = () =>
      [...container.querySelectorAll('[data-setting-key]')].map((control) =>
        control.getAttribute('data-setting-key'),
      );
    const notice = () => container.querySelector('[data-testid="advanced-changed"]');

    beforeEach(() => {
      localStorage.removeItem('oosst.v1.view.ui_mode');
    });

    it('fr_ui_008 reduced distance shows only the basic settings', async () => {
      await render('#tools/reduced');
      expect(keys()).toEqual(['tools.discipline', 'tools.practice_distance_m', 'tools.eye_height_m']);
      expect(output('k')).toBe('0.5327');
      expect(notice()).toBeNull();
    });

    it('fr_ui_008 a hidden tool setting still applies and counts', async () => {
      localStorage.setItem('oosst.v1.view.tools.eye_offset_m', '1');
      await render('#tools/reduced');
      expect(container.querySelector('[data-setting-key="tools.eye_offset_m"]')).toBeNull();
      // k = (5 + 1) / (10 + 1).
      expect(output('k')).toBe('0.5455');
      expect(notice()?.textContent).toContain('Advanced settings changed: 1');
      await act(async () => container.querySelector<HTMLButtonElement>('.advanced-changed-show')!.click());
      expect(localStorage.getItem('oosst.v1.view.ui_mode')).toBe('advanced');
      expect(input('tools.eye_offset_m').value).toBe('1');
    });

    it('fr_ui_008 lens tool computes with the hidden camera values', async () => {
      await render('#tools/lens');
      expect(keys()).toEqual(['tools.discipline', 'tools.practice_distance_m']);
      expect(output('focal')).toContain('47.3');
      // The black diameter that the calculation uses shows as a result.
      expect(output('black_px')).toContain('100');
    });

    it('fr_ui_008 target print uses the basic options only', async () => {
      await render('#tools/print');
      expect(keys()).toEqual(['tools.discipline', 'tools.print.paper', 'tools.print.copies']);
      const paper = container.querySelector<HTMLSelectElement>('#tool-print-paper')!;
      expect([...paper.options].map((option) => option.value)).toEqual(['a4', 'a3', 'letter']);
      expect(output('k')).toBe('0.5327');
      expect(container.querySelector('.print-actions button')).not.toBeNull();
    });

    it('fr_ui_008 the switch of the tools page shows all settings', async () => {
      await render('#tools/print');
      const toggle = container.querySelector<HTMLInputElement>('[data-testid="ui-mode-switch"]')!;
      await act(async () => toggle.click());
      expect(localStorage.getItem('oosst.v1.view.ui_mode')).toBe('advanced');
      expect(keys()).toContain('tools.print.style');
      expect(keys()).toContain('tools.print.scale_source');
      expect(keys()).toContain('tools.print.ruler_measured_mm');
    });
  });
});
