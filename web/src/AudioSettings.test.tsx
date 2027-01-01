/// <reference types="node" />
import { readFileSync } from 'node:fs';
import { dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { act } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, beforeAll, beforeEach, describe, expect, it, vi } from 'vitest';
import { initSync } from '../pkg/oosst_wasm';
import AudioSettings from './AudioSettings';
import schema from './generated/settings.schema.json';
import { defaultAt } from './settingsSchema';

/**
 * FR-SHOT-013 scenario "Changes while the capture is stopped" (change
 * `sound-settings`): the station stores each change of the page at once,
 * because a camera session opens the microphone with the stored values.
 */

declare global {
  // React's act() environment flag for non-RTL tests.
  var IS_REACT_ACT_ENVIRONMENT: boolean;
}

const here = dirname(fileURLToPath(import.meta.url));

interface Patch {
  audio?: { device_id?: string | null; abs_threshold_db?: number; refractory_ms?: number };
  av_offset_us?: number;
}

/** The settings document with the schema default of each group. */
const DEFAULTS = Object.fromEntries(
  Object.keys(schema.properties).map((group) => [group, defaultAt<unknown>(group)]),
);

let patches: Patch[] = [];
let refuse = false;
let running = false;
/** The commands to a running capture, in their order. */
let commands: string[] = [];
/** Holds the next answer to `GET /api/v1/audio` until the test calls it. */
let hold: { release?: () => void } | null = null;
/** The opened input of the status (FR-CAP-009). */
let input: Record<string, unknown> | null = null;
let config = { device_id: 'mic-a', threshold_dbfs: -30, refractory_ms: 500, av_offset_ms: 0 };

function answer(url: string, init?: RequestInit): Response {
  if (url === '/api/v1/devices/audio')
    return Response.json([
      { id: 'mic-a', name: 'Microphone A' },
      { id: 'mic-b', name: 'Microphone B' },
      { id: 'oosst-sim-microphone', name: 'Simulated microphone' },
    ]);
  if (url === '/api/v1/audio/threshold') {
    commands.push(`threshold ${String(init?.body)}`);
    config = { ...config, ...(JSON.parse(String(init?.body)) as { threshold_dbfs: number }) };
  }
  if (url === '/api/v1/audio/stop') {
    commands.push('stop');
    running = false;
  }
  if (url.startsWith('/api/v1/audio')) return Response.json({ running, config, input });
  if (url === '/api/v1/settings/app' && init?.method === 'PATCH') {
    const patch = JSON.parse(String(init.body)) as Patch;
    patches.push(patch);
    if (refuse) return Response.json({ message: 'refused' }, { status: 400 });
    config = {
      device_id: patch.audio?.device_id ?? config.device_id,
      threshold_dbfs: patch.audio?.abs_threshold_db ?? config.threshold_dbfs,
      refractory_ms: patch.audio?.refractory_ms ?? config.refractory_ms,
      av_offset_ms: patch.av_offset_us === undefined ? config.av_offset_ms : patch.av_offset_us / 1000,
    };
  }
  return Response.json({ settings: DEFAULTS, sources: {}, records: [] });
}

beforeAll(() => {
  initSync({ module: readFileSync(resolve(here, '../pkg/oosst_wasm_bg.wasm')) });
});

describe('FR-SHOT-013 sound settings without a running capture', () => {
  let container: HTMLDivElement;
  let root: Root;

  beforeEach(async () => {
    globalThis.IS_REACT_ACT_ENVIRONMENT = true;
    patches = [];
    refuse = false;
    running = false;
    commands = [];
    input = null;
    hold = null;
    // The simple mode hides the A/V offset (FR-UI-008).
    localStorage.setItem('oosst.v1.view.ui_mode', 'advanced');
    config = { device_id: 'mic-a', threshold_dbfs: -30, refractory_ms: 500, av_offset_ms: 0 };
    vi.stubGlobal(
      'fetch',
      vi.fn((input: string, init?: RequestInit) => {
        const response = answer(input, init);
        const held = hold;
        if (input !== '/api/v1/audio' || !held) return Promise.resolve(response);
        hold = null;
        return new Promise<Response>((done) => (held.release = () => done(response)));
      }),
    );
    vi.stubGlobal(
      'IntersectionObserver',
      class {
        observe = () => undefined;
        disconnect = () => undefined;
      },
    );
    container = document.createElement('div');
    document.body.append(container);
    root = createRoot(container);
    await act(async () => {
      root.render(<AudioSettings />);
      await pause(20);
    });
  });

  afterEach(() => {
    act(() => root.unmount());
    container.remove();
    localStorage.clear();
    vi.unstubAllGlobals();
  });

  function pause(ms: number): Promise<void> {
    return new Promise((done) => setTimeout(done, ms));
  }

  function field<T extends HTMLElement>(key: string): T {
    const found = container.querySelector<T>(`[data-setting-key="${key}"]`);
    if (!found) throw new Error(`no control for ${key}`);
    return found;
  }

  /** Changes a control and waits longer than the delay of the threshold and one poll. */
  async function set(control: HTMLInputElement | HTMLSelectElement, value: string) {
    const setter = Object.getOwnPropertyDescriptor(Object.getPrototypeOf(control), 'value')?.set;
    await act(async () => {
      control.focus();
      setter?.call(control, value);
      control.dispatchEvent(
        new Event(control instanceof HTMLSelectElement ? 'change' : 'input', { bubbles: true }),
      );
      await pause(0);
      control.blur();
      await pause(450);
    });
  }

  it('fr_cap_009_a_stored_microphone_that_is_not_connected_stays_selected', async () => {
    const select = field<HTMLSelectElement>('audio.device_id');
    expect(select.options).toHaveLength(3);
    config = { ...config, device_id: 'mic:Gone' };
    for (let wait = 0; wait < 30 && select.value !== 'mic:Gone'; wait += 1) await act(() => pause(100));
    expect(select.value).toBe('mic:Gone');
    expect(select.selectedOptions[0].text).toBe('Gone · not connected');
    await set(select, 'mic-b');
    expect(patches).toEqual([{ audio: { device_id: 'mic-b' } }]);
    expect(select.value).toBe('mic-b');
    expect(select.options).toHaveLength(3);
    // "auto" is a rule: a station without this entry (the simulator) shows no lost microphone.
    config = { ...config, device_id: 'auto' };
    await act(() => pause(700));
    expect(select.options).toHaveLength(3);
  });

  it('fr_cap_009_another_microphone_can_be_selected_during_the_capture', async () => {
    running = true;
    const select = field<HTMLSelectElement>('audio.device_id');
    for (let wait = 0; wait < 30 && !container.querySelector('.button-danger'); wait += 1)
      await act(() => pause(100));
    expect(select.disabled).toBe(false);
    // The simulated microphone is no stored selection: it needs a start.
    expect([...select.options].map((option) => option.disabled)).toEqual([false, false, true]);
    await set(select, 'mic-b');
    expect(patches).toEqual([{ audio: { device_id: 'mic-b' } }]);
    expect(commands).toEqual([]);
    expect(select.value).toBe('mic-b');
  });

  it('fr_cap_014_the_line_names_the_microphone_of_the_system_default', async () => {
    const line = () => container.querySelector('.audio-input-state')?.textContent;
    const poll = () => act(() => pause(1_200));
    input = { id: 'default', name: 'System default input', reason: 'system_default' };
    await poll();
    expect(line()).toBe('Input System default input · system default');
    input = { ...input, device: { id: 'mic:Headset', name: 'Headset' } };
    await poll();
    expect(line()).toBe('Input Headset · system default');
  });

  it('fr_shot_013_an_old_answer_does_not_undo_a_stored_change', async () => {
    // A poll reads the old threshold, and its answer comes after the answer
    // to the change.
    const late = (hold = {} as { release?: () => void });
    await act(() => vi.waitFor(() => expect(late.release).toBeDefined(), { timeout: 3_000 }));
    await set(field<HTMLInputElement>('audio.abs_threshold_db'), '-25');
    expect(patches).toEqual([{ audio: { abs_threshold_db: -25 } }]);
    await act(async () => {
      late.release?.();
      await pause(0);
    });
    expect(field<HTMLInputElement>('audio.abs_threshold_db').value).toBe('-25');
  });

  it('fr_shot_013_a_stop_directly_after_a_threshold_edit_keeps_the_edit', async () => {
    running = true;
    const stopButton = () => container.querySelector<HTMLButtonElement>('.button-danger');
    for (let wait = 0; wait < 30 && !stopButton(); wait += 1) await act(() => pause(100));
    const control = field<HTMLInputElement>('audio.abs_threshold_db');
    const setter = Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value')?.set;
    await act(async () => {
      setter?.call(control, '-25');
      control.dispatchEvent(new Event('input', { bubbles: true }));
      await pause(0);
      control.blur();
    });
    // The stop comes before the delay of the threshold ends.
    await act(async () => {
      stopButton()?.click();
      await pause(300);
    });
    expect(commands).toEqual(['threshold {"threshold_dbfs":-25}', 'stop']);
    expect(field<HTMLInputElement>('audio.abs_threshold_db').value).toBe('-25');
  });

  it('fr_shot_013_each_change_is_stored_at_once', async () => {
    await set(field<HTMLSelectElement>('audio.device_id'), 'mic-b');
    await set(field<HTMLInputElement>('audio.abs_threshold_db'), '-25');
    await set(field<HTMLInputElement>('audio.refractory_ms'), '750');
    await set(field<HTMLInputElement>('av_offset_us'), '-12.5');
    expect(patches).toEqual([
      { audio: { device_id: 'mic-b' } },
      { audio: { abs_threshold_db: -25 } },
      { audio: { refractory_ms: 750 } },
      { av_offset_us: -12500 },
    ]);
    expect(field<HTMLInputElement>('av_offset_us').value).toBe('-12.5');
  });

  it('fr_shot_013_a_refused_change_shows_the_value_of_the_station', async () => {
    refuse = true;
    await set(field<HTMLInputElement>('audio.refractory_ms'), '750');
    expect(container.querySelector('[role="alert"]')?.textContent).toContain('refused');
    expect(field<HTMLInputElement>('audio.refractory_ms').value).toBe('500');
  });

  it('fr_shot_013_the_simulated_microphone_is_not_stored', async () => {
    const device = field<HTMLSelectElement>('audio.device_id');
    await set(device, 'oosst-sim-microphone');
    expect(patches).toEqual([]);
    expect(device.value).toBe('oosst-sim-microphone');
  });

  it('fr_shot_013_a_change_of_another_client_shows_without_a_capture', async () => {
    config = { ...config, threshold_dbfs: -40 };
    await act(() => pause(300));
    expect(field<HTMLInputElement>('audio.abs_threshold_db').value).toBe('-40');
  });
});
