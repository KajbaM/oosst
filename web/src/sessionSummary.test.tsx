import { readFileSync } from 'node:fs';
import { dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { act } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, beforeAll, beforeEach, describe, expect, it, vi } from 'vitest';
import { initSync } from '../pkg/oosst_wasm';
import { SessionSummaryDialog } from './SessionRuntime';
import type { Snapshot } from './types';

const here = dirname(fileURLToPath(import.meta.url));
beforeAll(() => {
  // The units of the values come from the metric registry of the core.
  initSync({ module: readFileSync(resolve(here, '../pkg/oosst_wasm_bg.wasm')) });
});

const values = { hold_mr_mm: 2.31, hold_ratio_pct: 84, hold_freq_hz: 1.9 };
const hold = (number: number) => ({
  id: `e${number}`,
  number,
  t_start_us: number * 10_000_000,
  t_end_us: number * 10_000_000 + 8_000_000,
  shot_id: null,
  target_id: 'issf_10m_air_pistol',
  kind: 'non_shot',
  stored: 1,
  metrics: { duration_s: 8, control_ms: 1000, last: values, steadiest: values, whole: values },
});

describe('FR-SES-004 end summary of a session', () => {
  let host: HTMLDivElement;
  let root: Root;
  beforeEach(() => {
    vi.stubGlobal(
      'fetch',
      vi.fn(() => Promise.resolve(Response.json([hold(1), hold(2)]))),
    );
    host = document.body.appendChild(document.createElement('div'));
    root = createRoot(host);
  });
  afterEach(() => {
    act(() => root.unmount());
    host.remove();
    vi.unstubAllGlobals();
  });

  it('fr_ses_004 lists the holds, has no empty totals and names the rejected sounds', async () => {
    const snapshot = {
      session_id: 'drill',
      status: 'ended',
      title: 'Hold drill',
      shots: [],
      rejections: { phase_closed: 3 },
      summary: {
        by_kind: {},
        phases: [],
        series: [],
        deleted_shots: 0,
        unscored_shots: 0,
        out_of_window_shots: 0,
        rejected: {},
        active_us: 180_000_000,
        paused_us: 0,
        issf_conform: true,
      },
    } as unknown as Snapshot;
    await act(async () =>
      root.render(<SessionSummaryDialog snapshot={snapshot} onClose={() => undefined} />),
    );
    expect(fetch).toHaveBeenCalledWith('/api/v1/sessions/drill/episodes', expect.anything());
    expect(host.querySelector('.summary-table')).toBeNull();
    const rows = [...host.querySelectorAll('.episode-list tbody tr')];
    expect(rows).toHaveLength(2);
    expect(rows[0].textContent).toContain('8.0 s');
    expect(rows[0].textContent).toContain('2.31');
    // The summary has no replay: the target is behind the dialog.
    expect(host.querySelector('.episode-list button')).toBeNull();
    expect(host.textContent).toContain('Rejected sounds: Phase closed 3');
  });

  it.each([
    ['only sighters', { sighter: 10 }, true],
    ['sighters and practice shots', { sighter: 5, practice: 10 }, false],
    ['sighters and match shots', { sighter: 5, match: 10 }, false],
    ['calibration shots', { calibration: 3 }, false],
  ])('fr_ses_004 tells that sighters are no result: %s', async (_name, kinds, told) => {
    const by_kind = Object.fromEntries(
      Object.entries(kinds).map(([kind, shots]) => [
        kind,
        { shots, total_int: shots * 9, total_tenths: shots * 95, inner_tens: 0 },
      ]),
    );
    const snapshot = {
      session_id: 'free',
      status: 'ended',
      title: 'Free training',
      summary: {
        by_kind,
        phases: [],
        series: [],
        deleted_shots: 0,
        out_of_window_shots: 0,
        active_us: 0,
        paused_us: 0,
      },
    } as unknown as Snapshot;
    await act(async () =>
      root.render(<SessionSummaryDialog snapshot={snapshot} onClose={() => undefined} />),
    );
    expect(host.textContent?.includes('All shots are sighters.')).toBe(told);
  });
});
