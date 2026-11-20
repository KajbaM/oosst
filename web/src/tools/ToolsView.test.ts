/// <reference types="node" />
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
const data = (name: string) => readFileSync(resolve(here, '../../../oosst-spec/data', name), 'utf8');

function respond(body: string) {
  return Promise.resolve(new Response(body, { status: 200 }));
}

/** Sets the value of a controlled input the way a user does. */
function type(input: HTMLInputElement, value: string) {
  const setter = Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value')?.set;
  setter?.call(input, value);
  input.dispatchEvent(new Event('input', { bubbles: true }));
}

let equipment: Record<string, unknown> = {};

beforeAll(() => {
  initSync({ module: readFileSync(resolve(here, '../../pkg/oosst_wasm_bg.wasm')) });
});

describe('FR-TOOL-002 FR-TOOL-003 FR-TOOL-004 Tools view', () => {
  let container: HTMLDivElement;
  let root: Root;

  beforeEach(() => {
    globalThis.IS_REACT_ACT_ENVIRONMENT = true;
    localStorage.clear();
    equipment = { lens: { focal_mm: null, pixel_pitch_mm: null }, camera: { width: 640 } };
    vi.stubGlobal(
      'fetch',
      vi.fn((url: string) => {
        if (url.endsWith('/api/v1/disciplines')) return respond(data('disciplines.json'));
        const targetId = /\/api\/v1\/targets\/([a-z0-9_]+)$/.exec(url)?.[1];
        if (targetId) return respond(data(`targets/${targetId}.json`));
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
});
