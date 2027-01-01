/// <reference types="node" />
import { readFileSync } from 'node:fs';
import { dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { act, type ReactNode } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, beforeAll, beforeEach, describe, expect, it, vi } from 'vitest';
import { initSync } from '../pkg/oosst_wasm';
import AudioDetectionPanel from './AudioDetectionPanel';
import { pollAppSettings, resetAppSettings } from './appSettings';
import { EquipmentNote, useCurrentEquipment } from './EquipmentProfiles';
import DataSettings from './DataSettings';
import { setCurrentEquipment, useEquipment } from './equipment';
import schema from './generated/settings.schema.json';
import SettingsForm from './SettingsForm';
import DetectionSettings from './DetectionSettings';
import DetectorParameters from './DetectorParametersForm';
import { followDraft } from './settingFields';
import { defaultAt } from './settingsSchema';
import TraceSettings from './TraceSettings';
import TrackingSettings from './TrackingSettings';
import { ANSWER_LIMIT_MS } from './answerLimit';
import { RETRY_MS } from './useLoad';

// jsdom has no canvas.
vi.mock('./RadiusPlot', () => ({ default: () => null }));
vi.mock('./EnvelopePlot', () => ({ default: () => null }));

/** The settings sections show the values that another browser changed (FR-SET-012). */

declare global {
  // React's act() environment flag for non-RTL tests.
  var IS_REACT_ACT_ENVIRONMENT: boolean;
}

const here = dirname(fileURLToPath(import.meta.url));
interface Doc {
  audio: Record<string, unknown>;
  shot: { delay_us: Record<string, number> };
  metrics: Record<string, unknown>;
  trace: { outside_hold_ms: number };
}
/** The settings document with the schema default of each group. */
const DEFAULTS = Object.fromEntries(
  Object.keys(schema.properties).map((group) => [group, defaultAt<unknown>(group)]),
) as unknown as Doc;
/** The answer of the data page: a library with one backup. */
const LIBRARY = {
  library_path: '/home/user/oosst.db',
  size_bytes: 1,
  sessions: 1,
  backups: [{ name: 'backup', kind: 'manual', utc: '2026-12-01T10:00:00Z', size_bytes: 1 }],
  keep_automatic: 7,
};
let station: Doc;
let equipment: { equipment: { id: string; name: string }[]; current_id: string };
let patches: unknown[];
/** The station refuses each request. */
let down: boolean;
/** The station gives no answer. */
let silent: boolean;
let root: Root;
let container: HTMLElement;

beforeAll(() => {
  globalThis.IS_REACT_ACT_ENVIRONMENT = true;
  initSync({ module: readFileSync(resolve(here, '../pkg/oosst_wasm_bg.wasm')) });
});

beforeEach(() => {
  localStorage.clear();
  localStorage.setItem('oosst.v1.view.ui_mode', 'advanced');
  resetAppSettings();
  station = structuredClone(DEFAULTS);
  equipment = { equipment: [{ id: 'a', name: 'Pistol A' }], current_id: 'a' };
  patches = [];
  down = false;
  silent = false;
  vi.stubGlobal(
    'fetch',
    vi.fn((path: string, init?: RequestInit) => {
      if (silent)
        return new Promise<Response>((_answer, refuse) => {
          init?.signal?.addEventListener('abort', () => refuse(new DOMException('aborted', 'AbortError')));
        });
      if (down) return Promise.resolve(Response.json({ error: { message: 'refused' } }, { status: 503 }));
      if (path === '/api/v1/settings/trace')
        return Promise.resolve(Response.json({ outside_hold_ms: station.trace.outside_hold_ms }));
      if (path === '/api/v1/data') return Promise.resolve(Response.json(LIBRARY));
      if (path === '/api/v1/equipment') return Promise.resolve(Response.json(equipment));
      if (init?.method === 'PATCH') patches.push(JSON.parse(String(init.body)));
      return Promise.resolve(Response.json({ settings: station, sources: {} }));
    }),
  );
  container = document.createElement('div');
  document.body.append(container);
  root = createRoot(container);
});

afterEach(() => {
  act(() => root.unmount());
  container.remove();
  setCurrentEquipment(null);
  resetAppSettings();
  vi.unstubAllGlobals();
});

const show = (element: ReactNode) => act(async () => root.render(element));
/** The status poll finds the settings that another browser stored. */
const poll = () => act(async () => void (await pollAppSettings()));

function input(id: string): HTMLInputElement {
  const found = container.querySelector<HTMLInputElement>(`#setting-${id.replace(/\./g, '-')}`);
  if (!found) throw new Error(`no field ${id}`);
  return found;
}

function typeText(field: HTMLInputElement, text: string) {
  act(() => {
    const set = Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value')?.set;
    set?.call(field, text);
    field.dispatchEvent(new Event('input', { bubbles: true }));
  });
}
const leave = (field: HTMLInputElement) =>
  act(async () => void field.dispatchEvent(new FocusEvent('focusout', { bubbles: true })));

describe('FR-SET-012 the settings sections follow the station', () => {
  it('fr_set_012_the_shot_detection_shows_a_change_of_another_browser', async () => {
    await show(<AudioDetectionPanel running={false} fingerprints={{}} teach={null} />);
    const delay = input('shot.delay_us.live');
    expect(delay.value).toBe('0');
    station.shot.delay_us.live = 5000;
    station.audio.preset = 'custom';
    await poll();
    expect(delay.value).toBe('5000');
    expect(container.querySelector<HTMLSelectElement>('#setting-audio-preset')?.value).toBe('custom');
  });

  it('fr_set_012_the_trace_settings_show_a_change_of_another_browser', async () => {
    await show(<TraceSettings />);
    const hold = container.querySelector<HTMLInputElement>('.settings-fields input[type="number"]')!;
    // The first poll gives this browser the settings before the change.
    await poll();
    station.trace.outside_hold_ms = 8000;
    await poll();
    expect(hold.value).toBe('8');
    typeText(hold, '9');
    station.trace.outside_hold_ms = 6000;
    await poll();
    expect(hold.value).toBe('9');
  });

  it('fr_shot_007_a_field_without_an_edit_sends_no_delay', async () => {
    await show(<AudioDetectionPanel running={false} fingerprints={{}} teach={null} />);
    // The other browser stored 5000, and this page does not know it yet.
    station.shot.delay_us.live = 5000;
    const delay = input('shot.delay_us.live');
    await leave(delay);
    expect(patches).toEqual([]);
    typeText(delay, '300.5');
    await leave(delay);
    expect(patches).toEqual([]);
    typeText(delay, '300');
    await leave(delay);
    expect(patches).toEqual([{ shot: { delay_us: { live: 300 } } }]);
  });

  it('fr_set_012_a_form_follows_and_keeps_an_unsent_edit', async () => {
    await show(<SettingsForm group="metrics" />);
    const [follow, control] = ['metrics.followthrough_ms', 'metrics.control_time_ms'].map(input);
    typeText(control, '1234');
    station.metrics.followthrough_ms = 700;
    await poll();
    expect(follow.value).toBe('700');
    expect(control.value).toBe('1234');
    expect(patches).toEqual([]);
  });

  it('fr_pro_002_the_note_names_the_current_profile', async () => {
    const Section = ({ revision }: { revision: string }) => {
      useCurrentEquipment(revision);
      return <EquipmentNote />;
    };
    await show(<Section revision="0" />);
    expect(container.textContent).toContain('Pistol A');
    equipment = { equipment: [{ id: 'b', name: 'Pistol B' }], current_id: 'b' };
    await show(<Section revision="1" />);
    expect(container.textContent).toContain('Pistol B');
  });

  it('fr_set_012_the_sections_read_again_after_a_restore', async () => {
    const Section = () => {
      useCurrentEquipment(String(useEquipment().generation));
      return <EquipmentNote />;
    };
    await show([<Section key="note" />, <DataSettings key="data" />]);
    expect(container.textContent).toContain('Pistol A');
    // The backup has another current equipment profile.
    equipment = { equipment: [{ id: 'b', name: 'Pistol B' }], current_id: 'b' };
    const press = (scope: string) =>
      act(async () => {
        const buttons = container.querySelectorAll<HTMLButtonElement>(`${scope} button`);
        [...buttons].find((button) => button.textContent?.includes('Restore'))?.click();
      });
    await press('.library-row');
    await press('[role="dialog"]');
    expect(container.textContent).toContain('Pistol B');
  });

  it('fr_set_012_follow_draft_keeps_only_the_edits', () => {
    const before = { a: '1', b: '2' };
    const after = { a: '5', b: '6', c: '7' };
    expect(followDraft({ a: '1', b: '9' }, before, after)).toEqual({ a: '5', b: '9', c: '7' });
    expect(followDraft({}, {}, after)).toEqual(after);
  });
});

describe('NFR-USA-010 the settings sections read again after a failed read', () => {
  const sections: [string, ReactNode, string][] = [
    ['settings_form', <SettingsForm key="a" group="metrics" />, '#setting-metrics-control_time_ms'],
    ['detector_parameters', <DetectorParameters key="b" />, '.detection-parameters input'],
    ['tracking_settings', <TrackingSettings key="c" />, '#setting-gate-min_confidence'],
    [
      'detection_methods',
      <DetectionSettings
        key="d"
        deviceId=""
        debugView="raw"
        onDebugViewChange={() => undefined}
        previewing={false}
      />,
      '.detection-methods input',
    ],
    ['trace_settings', <TraceSettings key="e" />, '.settings-fields input[type="number"]:enabled'],
    [
      'shot_detection',
      <AudioDetectionPanel key="f" running={false} fingerprints={{}} teach={null} />,
      '#setting-audio-preset:enabled',
    ],
  ];
  const alerts = () =>
    [...container.querySelectorAll('[role="alert"]')].map((item) => item.textContent).join();
  afterEach(() => vi.useRealTimers());

  it.each(sections)('nfr_usa_010_%s_read_again_after_a_failed_read', async (_name, section, field) => {
    vi.useFakeTimers();
    down = true;
    await show(section);
    expect(container.querySelector(field)).toBeNull();
    expect(alerts()).toContain('refused');
    down = false;
    await act(() => vi.advanceTimersByTimeAsync(RETRY_MS));
    expect(container.querySelector(field)).not.toBeNull();
    expect(alerts()).toBe('');
  });

  // The reads and the changes of the app settings go one after the other: a
  // read that never ends would stop each later change.
  it.each(sections)('nfr_usa_009_%s_read_again_after_no_answer', async (_name, section, field) => {
    vi.useFakeTimers();
    silent = true;
    await show(section);
    await act(() => vi.advanceTimersByTimeAsync(ANSWER_LIMIT_MS));
    expect(alerts()).not.toBe('');
    silent = false;
    await act(() => vi.advanceTimersByTimeAsync(RETRY_MS));
    expect(container.querySelector(field)).not.toBeNull();
    expect(alerts()).toBe('');
  });
});
