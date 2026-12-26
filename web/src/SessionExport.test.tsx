import { act, createElement } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import apTarget from '../../data/targets/issf_10m_air_pistol.json';
import { t } from './i18n';
import SessionExport from './SessionExport';
import type { ExportSessionInput } from './exports';
import type { Target } from './types';

vi.mock('./report/ReportDialog', () => ({
  default: () => createElement('div', { 'data-testid': 'report' }),
}));

const session = {
  snapshot: { session_id: 'fixture', title: 'Fixture', shots: [] },
  started_utc: '2026-11-11T10:00:00Z',
} as unknown as ExportSessionInput;

let root: Root;
let host: HTMLDivElement;

function render(rows: { number: number; metrics: Record<string, number> }[] | null, onError = vi.fn()) {
  act(() =>
    root.render(
      createElement(SessionExport, {
        session,
        target: apTarget as unknown as Target,
        rows,
        shotNumber: null,
        controlMs: 1000,
        canvas: () => null,
        onError,
        metricKeys: [],
      }),
    ),
  );
  return onError;
}

const option = (format: string) => host.querySelector<HTMLOptionElement>(`option[value="${format}"]`)!;

describe('FR-DATA-004 export with metric values', () => {
  beforeEach(() => {
    vi.stubGlobal('IS_REACT_ACT_ENVIRONMENT', true);
    host = document.body.appendChild(document.createElement('div'));
    root = createRoot(host);
  });
  afterEach(() => {
    act(() => root.unmount());
    host.remove();
    vi.unstubAllGlobals();
  });

  it('fr_data_004_files_with_metrics_wait_for_the_metric_rows', () => {
    render(null);
    for (const format of ['shots_csv', 'shots_csv_comma', 'summary_json', 'report_pdf'])
      expect(option(format).disabled, format).toBe(true);
    for (const format of ['trace_csv', 'trace_csv_comma', 'target_svg', 'target_png', 'session_oosst'])
      expect(option(format).disabled, format).toBe(false);
    render([]);
    for (const format of ['shots_csv', 'shots_csv_comma', 'summary_json', 'report_pdf'])
      expect(option(format).disabled, format).toBe(false);
  });

  it('fr_par_015_the_report_shortcut_tells_that_the_metrics_are_not_loaded', () => {
    const press = () =>
      act(() => {
        window.dispatchEvent(new CustomEvent('oosst-shortcut', { detail: 'print_report' }));
      });
    const onError = render(null);
    press();
    expect(onError).toHaveBeenCalledWith(t('export.noMetrics'));
    expect(host.querySelector('[data-testid=report]')).toBeNull();
    render([]);
    press();
    expect(host.querySelector('[data-testid=report]')).not.toBeNull();
  });
});
