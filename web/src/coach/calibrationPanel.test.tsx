import { readFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { act, createElement } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, beforeAll, beforeEach, describe, expect, it, vi } from 'vitest';
import { initSync } from '../../pkg/oosst_wasm';
import { publishAppSettings, resetAppSettings } from '../appSettings';
import NudgePad from '../NudgePad';
import type { Snapshot } from '../types';
import CalibrationPanel from './CalibrationPanel';
import type { CoachPanelContext, ShotSelection } from './panels';

const settings = { calibration: { default_scope: 'session', mpi_shots: 12 } };
const snapshot = {
  session_id: 'a',
  status: 'running',
  input_mode: 'simulator',
  target_id: 'issf_10m_air_pistol',
  shots: [],
} as unknown as Snapshot;

vi.mock('../LiveTargetView', () => ({ default: () => null }));

beforeAll(() => {
  initSync({ module: readFileSync(resolve(__dirname, '../../pkg/oosst_wasm_bg.wasm')) });
});

describe('stored calibration settings', () => {
  let host: HTMLDivElement;
  let root: Root;
  beforeEach(() => {
    globalThis.IS_REACT_ACT_ENVIRONMENT = true;
    vi.stubGlobal(
      'fetch',
      vi.fn(() => Promise.resolve(new Response(JSON.stringify({ settings }), { status: 200 }))),
    );
    resetAppSettings();
    publishAppSettings(settings);
    host = document.createElement('div');
    document.body.append(host);
    root = createRoot(host);
  });
  afterEach(() => {
    act(() => root.unmount());
    host.remove();
    resetAppSettings();
    vi.unstubAllGlobals();
  });

  it('fr_cal_014_the_nudge_pad_starts_with_the_stored_scope', async () => {
    await act(async () => {
      root.render(createElement(NudgePad, { snapshot, onApplied: () => {} }));
    });
    expect([...host.querySelectorAll('select')].map((select) => select.value)).toContain('session');
  });

  it('fr_coach_008_the_panel_starts_with_the_stored_scope_and_shot_count', async () => {
    const context = {
      snapshot,
      target: null,
      countedShots: [],
      calibrationAccess: { nudge: true, mpiZero: true, lastShot: true },
    } as unknown as CoachPanelContext;
    await act(async () => {
      root.render(createElement(CalibrationPanel, { context, selection: {} as ShotSelection }));
    });
    expect(host.querySelector('select')?.value).toBe('session');
    const numbers = [...host.querySelectorAll<HTMLInputElement>('input[type="number"]')];
    expect(numbers.map((input) => input.value)).toContain('12');
  });

  it('fr_coach_008_a_new_session_shows_no_mpi_zero_of_the_former_session', async () => {
    const answers: ((value: unknown) => void)[] = [];
    const show = (session_id: string) =>
      act(async () => {
        const context = {
          snapshot: { ...snapshot, session_id },
          target: null,
          countedShots: [],
          calibrationAccess: { nudge: false, mpiZero: true, lastShot: false },
          onCalibrationCommand: () => new Promise((done) => answers.push(done)),
        } as unknown as CoachPanelContext;
        root.render(createElement(CalibrationPanel, { context, selection: {} as ShotSelection }));
      });
    const press = () =>
      act(async () => host.querySelector<HTMLButtonElement>('button[type="submit"]')!.click());
    const answer = () =>
      act(async () => answers.shift()!({ correction: { dx_mm: 1, dy_mm: 2, large: false } }));
    const result = () => host.querySelector('.coach-calibration-result');
    await show('a');
    await press();
    await answer();
    expect(result()?.textContent).toContain('1.00');
    await show('b');
    expect(result()).toBeNull();
    // An answer that arrives after the change of the session.
    await press();
    await show('c');
    await answer();
    expect(result()).toBeNull();
  });
});
