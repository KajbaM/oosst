import { readFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { act, createElement } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, beforeAll, beforeEach, describe, expect, it } from 'vitest';
import { initSync, preset_trace_colors_json } from '../pkg/oosst_wasm';
import { useDisplayPreferences, type TraceColors } from './displayPreferences';
import { t } from './i18n';
import TraceColorEditor from './TraceColorEditor';

declare global {
  // React's act() environment flag for non-RTL tests.
  var IS_REACT_ACT_ENVIRONMENT: boolean;
}

beforeAll(() => {
  initSync({ module: readFileSync(resolve(__dirname, '../pkg/oosst_wasm_bg.wasm')) });
});

const STORAGE_KEY = 'oosst.v1.view.target.display';
const seed = () => JSON.parse(preset_trace_colors_json(false, 1000)) as TraceColors;

/** The editor wired to the saved display settings, as in the target view. */
function Harness({ cvd = false }: { cvd?: boolean }) {
  const [display, setDisplay] = useDisplayPreferences();
  return createElement(TraceColorEditor, {
    value: display.trace_colors ?? seed(),
    cvd,
    onChange: (next: TraceColors) => setDisplay({ trace_colors: next }),
  });
}

/** Sets the value of a controlled input the way a user does. */
function type(element: HTMLInputElement, value: string) {
  Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value')?.set?.call(element, value);
  element.dispatchEvent(new Event('input', { bubbles: true }));
}

const saved = () =>
  (JSON.parse(localStorage.getItem(STORAGE_KEY) ?? '{}') as { trace_colors?: TraceColors }).trace_colors;

describe('FR-PAR-002 custom colour-interval editor', () => {
  let container: HTMLDivElement;
  let root: Root;

  beforeEach(() => {
    globalThis.IS_REACT_ACT_ENVIRONMENT = true;
    localStorage.clear();
    container = document.createElement('div');
    document.body.append(container);
    root = createRoot(container);
  });

  afterEach(() => {
    act(() => root.unmount());
    container.remove();
  });

  async function render(cvd = false) {
    await act(async () => root.render(createElement(Harness, { cvd })));
  }
  const input = (label: string) => container.querySelector<HTMLInputElement>(`input[aria-label="${label}"]`)!;
  const button = (label: string) =>
    Array.from(container.querySelectorAll('button')).find(
      (item) => item.getAttribute('aria-label') === label || item.textContent?.trim() === label,
    )!;

  it('fr_par_002_the_editor_starts_from_the_oosst_default_preset', async () => {
    await render();
    expect(seed().intervals.map((interval) => [interval.begin_ms, interval.end_ms])).toEqual([
      [-1000, -250],
      [-250, 0],
      [0, 1000],
    ]);
    expect(input(t('traceColors.beginLabel', { index: 1 })).value).toBe('-1000');
    expect(container.querySelectorAll('[data-interval]').length).toBe(3);
  });

  it('fr_par_002_every_editor_control_changes_the_saved_preset', async () => {
    await render();
    const steps: [string, () => void, (colors: TraceColors) => unknown, unknown][] = [
      [
        'add',
        () => button(t('traceColors.add')).click(),
        (colors) => colors.intervals.at(-1)?.begin_ms,
        -300,
      ],
      [
        'begin',
        () => type(input(t('traceColors.beginLabel', { index: 4 })), '-400'),
        (colors) => colors.intervals[3].begin_ms,
        -400,
      ],
      [
        'end',
        () => type(input(t('traceColors.endLabel', { index: 4 })), '-100'),
        (colors) => colors.intervals[3].end_ms,
        -100,
      ],
      [
        'colour',
        () => type(input(t('traceColors.colorLabel', { index: 4 })), '#00ffff'),
        (colors) => colors.intervals[3].color,
        '#00ffff',
      ],
      ['before', () => type(input(t('traceColors.before')), '#123456'), (colors) => colors.before, '#123456'],
      ['after', () => type(input(t('traceColors.after')), '#654321'), (colors) => colors.after, '#654321'],
      [
        'remove',
        () => button(t('traceColors.removeLabel', { index: 1 })).click(),
        (colors) => colors.intervals.length,
        3,
      ],
    ];
    for (const [name, action, read, expected] of steps) {
      await act(async () => action());
      const colors = saved();
      expect(colors, name).toBeDefined();
      expect(read(colors!), name).toEqual(expected);
    }
  });

  it('fr_par_002_an_interval_that_ends_before_it_begins_is_not_saved', async () => {
    await render();
    await act(async () => type(input(t('traceColors.endLabel', { index: 1 })), '-2000'));
    expect(container.querySelector('[role="alert"]')?.textContent).toContain('begin before it ends');
    expect(saved()).toBeUndefined();
  });

  it('fr_par_002_nfr_usa_004_the_cvd_palette_offers_only_safe_colours', async () => {
    await render(true);
    const options = Array.from(container.querySelectorAll('datalist option')).map((item) =>
      item.getAttribute('value'),
    );
    expect(options).toContain('#56b4e9');
    expect(options.length).toBe(7);
    expect(container.textContent).toContain(t('traceColors.cvdHelp'));
  });
});
