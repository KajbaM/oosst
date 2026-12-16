/// <reference types="node" />
import { readFileSync } from 'node:fs';
import { dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { act, createElement } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, beforeAll, beforeEach, describe, expect, it, vi } from 'vitest';
import { initSync } from '../../../pkg/oosst_wasm';
import ToolsView from '../ToolsView';

declare global {
  // React's act() environment flag for non-RTL tests.
  var IS_REACT_ACT_ENVIRONMENT: boolean;
}

const here = dirname(fileURLToPath(import.meta.url));
const data = (name: string) => readFileSync(resolve(here, '../../../../data', name), 'utf8');

/** Sets the value of a controlled input or select the way a user does. */
function type(input: HTMLInputElement | HTMLSelectElement, value: string) {
  const select = input.tagName === 'SELECT';
  const prototype = select ? HTMLSelectElement.prototype : HTMLInputElement.prototype;
  Object.getOwnPropertyDescriptor(prototype, 'value')?.set?.call(input, value);
  input.dispatchEvent(new Event(select ? 'change' : 'input', { bubbles: true }));
}

/** The bytes of a Blob (jsdom has no `Blob.arrayBuffer`). */
function bytes(blob: Blob): Promise<Uint8Array> {
  return new Promise((done, fail) => {
    const reader = new FileReader();
    reader.onload = () => done(new Uint8Array(reader.result as ArrayBuffer));
    reader.onerror = () => fail(reader.error);
    reader.readAsArrayBuffer(blob);
  });
}

beforeAll(() => {
  initSync({ module: readFileSync(resolve(here, '../../../pkg/oosst_wasm_bg.wasm')) });
});

describe('FR-TOOL-001 FR-PAR-010 Target print tool', () => {
  let container: HTMLDivElement;
  let root: Root;
  let blobs: Blob[];

  beforeEach(() => {
    globalThis.IS_REACT_ACT_ENVIRONMENT = true;
    localStorage.clear();
    // These tests use advanced settings: start in the advanced mode (FR-UI-008).
    localStorage.setItem('oosst.v1.view.ui_mode', 'advanced');
    blobs = [];
    vi.stubGlobal(
      'fetch',
      vi.fn((url: string) => {
        if (url.endsWith('/api/v1/disciplines'))
          return Promise.resolve(new Response(data('disciplines.json')));
        const targetId = /\/api\/v1\/targets\/([a-z0-9_]+)$/.exec(url)?.[1];
        if (targetId) return Promise.resolve(new Response(data(`targets/${targetId}.json`)));
        return Promise.resolve(new Response('{"settings":{}}'));
      }),
    );
    URL.createObjectURL = vi.fn((blob: Blob) => {
      blobs.push(blob);
      return `blob:${blobs.length}`;
    });
    URL.revokeObjectURL = vi.fn();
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

  async function render() {
    window.history.replaceState(null, '', '/#tools/print');
    await act(async () => {
      root.render(createElement(ToolsView));
    });
    for (let i = 0; i < 4; i += 1) await act(async () => {});
  }

  const output = (name: string) => container.querySelector(`[data-output="${name}"]`)?.textContent ?? null;
  const control = <T extends Element>(key: string) =>
    container.querySelector<T>(`[data-setting-key="${key}"]`)!;

  it('fr_par_010 starts with the plain black disc and the scale of the Reduced distance tool', async () => {
    await render();
    expect(control<HTMLSelectElement>('tools.print.style').value).toBe('plain_black');
    expect(output('k')).toBe('0.5327');
    expect(output('sheets')).toBe('1');
    expect(container.querySelector('[data-warning="actual-size"]')).not.toBeNull();
    expect(container.querySelector('[data-warning="ink"]')).not.toBeNull();
  });

  it('fr_tool_001 uses an entered k, and shows the sheet count of a tiled print', async () => {
    await render();
    const manual = container.querySelector<HTMLInputElement>('input[name="scale-source"][value="manual"]')!;
    await act(async () => manual.click());
    await act(async () => type(control<HTMLInputElement>('tools.print.manual_k'), '0.25'));
    expect(output('k')).toBe('0.2500');
    await act(async () => type(control<HTMLInputElement>('tools.print.manual_k'), '1'));
    await act(async () => type(control<HTMLSelectElement>('tools.discipline'), '25m_pistol'));
    for (let i = 0; i < 3; i += 1) await act(async () => {});
    expect(output('sheets')).toBe('8');
  });

  it('fr_tool_001 printer correction and its range', async () => {
    await render();
    const measured = control<HTMLInputElement>('tools.print.ruler_measured_mm');
    await act(async () => type(measured, '99.2'));
    expect(output('correction')).toBe('+0.81 %');
    expect(localStorage.getItem('oosst.v1.view.tools.print.ruler_measured_mm')).toBe('99.2');
    await act(async () => type(measured, '120'));
    expect(container.querySelector('[data-field-error="tools.print.ruler_measured_mm"]')).not.toBeNull();
    expect(output('correction')).toBe('+0.81 %');
  });

  it('fr_tool_001 downloads a PDF and an SVG with the target and k in the file name', async () => {
    await render();
    const names: string[] = [];
    const click = vi.spyOn(HTMLAnchorElement.prototype, 'click').mockImplementation(function (
      this: HTMLAnchorElement,
    ) {
      names.push(this.download);
    });
    const button = (name: string) =>
      [...container.querySelectorAll('button')].find((item) => item.textContent?.includes(name))!;
    await act(async () => button('PDF').click());
    await act(async () => button('SVG').click());
    click.mockRestore();
    expect(names).toEqual([
      'oosst-target-issf_10m_air_pistol-k0.5327.pdf',
      'oosst-target-issf_10m_air_pistol-k0.5327.svg',
    ]);
    expect(blobs.map((blob) => blob.type)).toEqual(['application/pdf', 'image/svg+xml']);
    const pdf = await bytes(blobs[0]);
    expect(String.fromCharCode(...pdf.slice(0, 8))).toBe('%PDF-1.4');
  });

  it('fr_tool_001 keeps the print options per client', async () => {
    await render();
    await act(async () => type(control<HTMLSelectElement>('tools.print.style'), 'full'));
    await act(async () => type(control<HTMLSelectElement>('tools.print.paper'), 'a3'));
    await act(async () => type(control<HTMLSelectElement>('tools.print.copies'), 'fill'));
    act(() => root.unmount());
    root = createRoot(container);
    await render();
    expect(control<HTMLSelectElement>('tools.print.style').value).toBe('full');
    expect(control<HTMLSelectElement>('tools.print.paper').value).toBe('a3');
    expect(control<HTMLSelectElement>('tools.print.copies').value).toBe('fill');
  });
});
