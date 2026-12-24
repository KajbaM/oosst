/// <reference types="node" />
import { readFileSync } from 'node:fs';
import { dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { act } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, beforeAll, beforeEach, describe, expect, it, vi } from 'vitest';
import { initSync } from '../pkg/oosst_wasm';
import type { FireKind, TaughtFingerprint, TeachRun } from './audioDetection';
import ShotTeaching from './ShotTeaching';

/**
 * FR-SHOT-005 and FR-SET-003 (change `simple-shot-trigger`): each control
 * of "Teach your shots" sends its request (A11).
 */

declare global {
  // React's act() environment flag for non-RTL tests.
  var IS_REACT_ACT_ENVIRONMENT: boolean;
}

const here = dirname(fileURLToPath(import.meta.url));

interface Call {
  url: string;
  method: string;
  body: unknown;
}

let calls: Call[] = [];

beforeAll(() => {
  initSync({ module: readFileSync(resolve(here, '../pkg/oosst_wasm_bg.wasm')) });
});

describe('FR-SHOT-005 teach your shots', () => {
  let container: HTMLDivElement;
  let root: Root;
  let changed = 0;
  let untaught: string[] = [];

  beforeEach(() => {
    globalThis.IS_REACT_ACT_ENVIRONMENT = true;
    calls = [];
    changed = 0;
    untaught = [];
    vi.stubGlobal(
      'fetch',
      vi.fn((input: string, init?: RequestInit) => {
        calls.push({
          url: input,
          method: init?.method ?? 'GET',
          body: init?.body ? JSON.parse(String(init.body)) : null,
        });
        return Promise.resolve(new Response('{}', { status: init?.method === 'DELETE' ? 204 : 200 }));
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
  });

  async function show(
    running: boolean,
    fingerprints: Partial<Record<FireKind, TaughtFingerprint | null>>,
    teach: TeachRun | null,
    canTeach?: boolean,
  ) {
    await act(async () => {
      root.render(
        <ShotTeaching
          running={running}
          fingerprints={fingerprints}
          teach={teach}
          canTeach={canTeach}
          untaught="live"
          onUntaught={(kind) => untaught.push(kind)}
          onChanged={() => {
            changed += 1;
          }}
        />,
      );
    });
  }

  function button(row: FireKind, name: string): HTMLButtonElement {
    const found = [
      ...container.querySelectorAll<HTMLButtonElement>(`[data-testid="teach-${row}"] button`),
    ].find((item) => item.textContent === name);
    if (!found) throw new Error(`no button ${name} in ${row}`);
    return found;
  }

  async function click(target: HTMLElement) {
    await act(async () => {
      target.click();
      await new Promise((done) => setTimeout(done, 0));
    });
  }

  it('fr_shot_005_teach_button_starts_a_run_of_its_fire_kind', async () => {
    await show(true, { live: null, dry: null }, null);
    expect(container.querySelector('[data-testid="teach-live"]')?.textContent).toContain('Not taught');
    await click(button('dry', 'Teach dry shot'));
    expect(calls).toEqual([
      { url: '/api/v1/audio/fingerprint/teach', method: 'POST', body: { fire_kind: 'dry' } },
    ]);
    expect(changed).toBe(1);
  });

  it('fr_shot_005_fr_net_003_a_coach_sees_the_state_and_no_teach_button', async () => {
    await show(true, { live: { shots: 7 } }, { fire_kind: 'dry', samples: 3, needed: 5 }, false);
    expect(container.querySelectorAll('.audio-teach-list button')).toHaveLength(0);
    expect(container.querySelector('[data-testid="teach-dry"]')?.textContent).toContain('3 of 5 shots');
    expect(container.textContent).toContain('Only an owner device can teach a shot.');
  });

  it('fr_shot_005_teach_needs_the_capture_and_no_other_run', async () => {
    await show(false, {}, null);
    expect(button('live', 'Teach live shot').disabled).toBe(true);
    expect(container.textContent).toContain('Start the capture to teach a shot.');
    await show(true, {}, { fire_kind: 'live', samples: 1, needed: 5 });
    expect(button('dry', 'Teach dry shot').disabled).toBe(true);
  });

  it('fr_shot_005_save_is_off_until_enough_samples_then_finishes_the_run', async () => {
    await show(true, {}, { fire_kind: 'live', samples: 2, needed: 5 });
    const live = container.querySelector('[data-testid="teach-live"]');
    expect(live?.querySelector('[role="status"]')?.textContent).toBe('Live shot: 2 of 5 shots');
    expect(button('live', 'Save').disabled).toBe(true);
    // FR-SHOT-005 "Too few samples": 4 samples are not enough.
    await show(true, {}, { fire_kind: 'live', samples: 4, needed: 5 });
    expect(live?.textContent).toContain('4 of 5 shots');
    expect(button('live', 'Save').disabled).toBe(true);
    await show(true, {}, { fire_kind: 'live', samples: 5, needed: 5 });
    await click(button('live', 'Save'));
    expect(calls).toEqual([{ url: '/api/v1/audio/fingerprint/teach/finish', method: 'POST', body: null }]);
  });

  it('fr_shot_005_cancel_and_forget_delete', async () => {
    await show(true, {}, { fire_kind: 'dry', samples: 3, needed: 5 });
    await click(button('dry', 'Cancel'));
    await show(true, { live: { shots: 7 } }, null);
    expect(container.querySelector('[data-testid="teach-live"]')?.textContent).toContain('Taught (7 shots)');
    await click(button('live', 'Forget'));
    expect(calls.map((call) => `${call.method} ${call.url}`)).toEqual([
      'DELETE /api/v1/audio/fingerprint/teach',
      'DELETE /api/v1/audio/fingerprint/live',
    ]);
  });

  it('fr_set_003_untaught_fire_kind_select_writes_the_setting', async () => {
    await show(true, {}, null);
    const select = container.querySelector<HTMLSelectElement>('[data-setting-key="shot.untaught_fire_kind"]');
    expect(select?.value).toBe('live');
    await act(async () => {
      if (!select) return;
      select.value = 'dry';
      select.dispatchEvent(new Event('change', { bubbles: true }));
    });
    expect(untaught).toEqual(['dry']);
  });
});
