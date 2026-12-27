/// <reference types="node" />
import { act } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { publishAppSettings, resetAppSettings } from '../appSettings';
import { typeText } from '../testInput';
import type { CoachPanelProps } from './panels';
import WhatIfPanel from './WhatIfPanel';

declare global {
  // React's act() environment flag for non-RTL tests.
  var IS_REACT_ACT_ENVIRONMENT: boolean;
}

const settle = () => act(() => new Promise<void>((done) => setTimeout(done, 10)));
const settings = (max_rise_ms: number, rel_margin_db: number) => ({
  audio: { max_rise_ms, rel_margin_db, fingerprint_min: 0.5 },
});

describe('FR-SHOT-012 what-if panel', () => {
  let container: HTMLDivElement;
  let root: Root;
  let sent: { method: string; body: unknown }[];
  let refuse: string[] | null;

  beforeEach(() => {
    globalThis.IS_REACT_ACT_ENVIRONMENT = true;
    resetAppSettings();
    sent = [];
    refuse = null;
    vi.stubGlobal(
      'fetch',
      vi.fn(async (url: string, init?: RequestInit) => {
        if (url.endsWith('/audio/what-if')) return Response.json({ events: [] });
        if (init?.method === 'PATCH') {
          sent.push({ method: 'PATCH', body: JSON.parse(String(init.body)) });
          if (refuse) return Response.json({ errors: refuse }, { status: 422 });
          return Response.json({ settings: settings(5, 9) });
        }
        return Response.json({ settings: settings(5, 6) });
      }),
    );
    container = document.createElement('div');
    document.body.append(container);
    root = createRoot(container);
  });

  afterEach(() => {
    act(() => root.unmount());
    container.remove();
    resetAppSettings();
    vi.unstubAllGlobals();
  });

  const fields = () => [...container.querySelectorAll<HTMLInputElement>('input[type="number"]')];
  const press = async (name: string) => {
    const button = [...container.querySelectorAll('button')].find((item) => item.textContent === name);
    act(() => button?.click());
    await settle();
  };
  const show = async () => {
    const context = { whatIfAccess: true, snapshot: { session_id: 's' } };
    act(() => root.render(<WhatIfPanel {...({ context } as unknown as CoachPanelProps)} />));
    await settle();
  };

  it('fr_shot_012_the_fields_follow_a_change_of_another_place', async () => {
    await show();
    const values = () => fields().map((field) => field.value);
    expect(values()).toEqual(['5', '6', '0.5']);
    typeText(fields()[1], '9');
    // Another browser changes the rise time: the typed margin stays.
    act(() => publishAppSettings(settings(7, 6)));
    expect(values()).toEqual(['7', '9', '0.5']);
    // The patch has only the typed value, not the former rise time.
    await press('Run');
    await press('Apply');
    expect(sent).toHaveLength(1);
    expect(sent[0].body).toMatchObject({ audio: { rel_margin_db: 9 } });
    expect((sent[0].body as { audio: object }).audio).not.toHaveProperty('max_rise_ms');
    expect(values()).toEqual(['5', '9', '0.5']);
  });

  it('fr_shot_012_a_refused_apply_shows_the_problem_as_a_sentence', async () => {
    refuse = ['audio.rel_margin_db is too large'];
    await show();
    typeText(fields()[1], '9');
    await press('Run');
    await press('Apply');
    const alert = container.querySelector('[role="alert"]')?.textContent ?? '';
    expect(alert).toContain('audio.rel_margin_db is too large');
    expect(alert).not.toContain('{');
    // The typed value stays for a correction.
    expect(fields()[1].value).toBe('9');
  });
});
