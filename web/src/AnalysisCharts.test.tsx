import { readFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { act } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import type uPlot from 'uplot';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { initSync } from '../pkg/oosst_wasm';
import AnalysisCharts, { DatePlot, dateLabels, Plot } from './AnalysisCharts';
import type { Shot } from './types';

/**
 * FR-HIST-002 (change `history-progress-tab`): the progress chart has a
 * date axis and a legend that always shows a value. uPlot draws on a
 * canvas that jsdom does not have, so the test replaces it and reads the
 * options that the chart gives to uPlot.
 */

declare global {
  // React's act() environment flag for non-RTL tests.
  var IS_REACT_ACT_ENVIRONMENT: boolean;
}

const charts: uPlot.Options[] = [];
vi.mock('uplot', () => ({
  default: class {
    static paths = { bars: () => () => null };
    constructor(options: uPlot.Options) {
      charts.push(options);
    }
    setSize() {}
    destroy() {}
  },
}));

let host: HTMLDivElement;
let root: Root;

beforeEach(() => {
  globalThis.IS_REACT_ACT_ENVIRONMENT = true;
  globalThis.ResizeObserver = class {
    observe() {}
    unobserve() {}
    disconnect() {}
  };
  charts.length = 0;
  host = document.createElement('div');
  document.body.append(host);
  root = createRoot(host);
});

afterEach(() => {
  act(() => root.unmount());
  host.remove();
});

/** Local midnight of a day of November 2026. */
const november = (day: number) => new Date(2026, 10, day).getTime();

describe('FR-HIST-002 date axis', () => {
  it('fr_hist_002_date_axis: the x labels are dates, not day numbers', () => {
    const times = [2, 9, 16, 23, 30].map(november);
    act(() =>
      root.render(
        <DatePlot
          label="Progress"
          valueLabel="Average score"
          times={times}
          values={[9.8, 10, 10.1, 10.2, 10]}
          locale="en-CA"
        />,
      ),
    );
    const options = charts.at(-1)!;
    expect(options.scales?.x?.time).toBe(true);
    const axis = options.axes![0];
    const values = axis.values as (u: uPlot, splits: number[]) => string[];
    const labels = values(
      {} as uPlot,
      times.map((time) => time / 1000),
    );
    expect(labels).toEqual(['2026-11-02', '2026-11-09', '2026-11-16', '2026-11-23', '2026-11-30']);
    for (const label of labels) expect(label).not.toMatch(/^\d{1,3}(,\d{3})*$/);
    // The label follows the locale of the browser.
    expect(dateLabels([november(2)], 'de-DE')).toEqual(['02.11.2026']);
  });

  it('fr_hist_002_date_axis: ticks of less than one day apart show the time', () => {
    const labels = dateLabels([november(4) + 9 * 3_600_000, november(4) + 18 * 3_600_000], 'en-CA');
    expect(labels[0]).toContain('2026-11-04');
    // en-CA uses the 12-hour clock.
    expect(labels[0]).toMatch(/0?9:00/);
    expect(labels[1]).toMatch(/0?6:00 p\.m\.|18:00/);
  });
});

describe('FR-HIST-002 legend', () => {
  it('fr_hist_002_legend: the newest value, then the value under the pointer, never "--"', () => {
    act(() =>
      root.render(
        <DatePlot
          label="Progress"
          valueLabel="Average score"
          times={[november(3), november(4), november(9)]}
          values={[9.8, 10.2, 10]}
          locale="en-CA"
        />,
      ),
    );
    const legend = () => host.querySelector('.plot-legend')!.textContent;
    expect(legend()).toContain('Average score');
    expect(legend()).toContain('2026-11-09');
    expect(legend()).toContain('10');
    expect(legend()).not.toContain('--');
    const options = charts.at(-1)!;
    // uPlot's own legend shows "--" without a point; the chart has its own legend.
    expect(options.legend?.show).toBe(false);
    const setCursor = options.hooks!.setCursor![0] as (u: uPlot) => void;
    act(() => setCursor({ cursor: { idx: 1 } } as uPlot));
    expect(legend()).toContain('2026-11-04');
    expect(legend()).toContain('10.2');
    act(() => setCursor({ cursor: { idx: null } } as uPlot));
    expect(legend()).toContain('2026-11-09');
    expect(legend()).not.toContain('--');
  });

  it('fr_hist_002_legend: a new render with the same points keeps the chart and the pointer', () => {
    const draw = () =>
      root.render(
        <DatePlot
          label="Progress"
          valueLabel="Average score"
          times={[november(3), november(4), november(9)]}
          values={[9.8, 10.2, 10]}
          locale="en-CA"
        />,
      );
    act(draw);
    const setCursor = charts.at(-1)!.hooks!.setCursor![0] as (u: uPlot) => void;
    act(() => setCursor({ cursor: { idx: 1 } } as uPlot));
    // The view renders again with new arrays of the same points.
    act(draw);
    expect(charts).toHaveLength(1);
    expect(host.querySelector('.plot-legend')!.textContent).toContain('10.2');
  });

  it('fr_hist_002_legend: the line takes its colour from a design token', () => {
    document.documentElement.style.setProperty('--chart-progress', 'rgb(1, 2, 3)');
    act(() =>
      root.render(
        <DatePlot label="Progress" valueLabel="Total" times={[november(3)]} values={[570]} locale="en-CA" />,
      ),
    );
    expect(charts.at(-1)!.series[1].stroke).toBe('rgb(1, 2, 3)');
    document.documentElement.style.removeProperty('--chart-progress');
  });
});

describe('FR-REP-006 the axes of a chart', () => {
  it('fr_rep_006_each_axis_has_its_name_and_unit_and_equal_decimals', () => {
    const series = [{ label: 'Score / Aiming time', values: [9.8, 10.2], color: '#29a34a' }];
    act(() =>
      root.render(
        <Plot
          label="Correlation"
          x={[2.9, 3.1]}
          xTitle="Aiming time (s)"
          yTitle="Score"
          series={series}
          bars={false}
        />,
      ),
    );
    const { axes, series: shown } = charts.at(-1)!;
    expect(axes!.map((axis) => axis.label)).toEqual(['Aiming time (s)', 'Score']);
    // The legend names the value of the x axis too.
    expect(shown[0].label).toBe('Aiming time (s)');
    const values = axes![0].values as (...args: unknown[]) => string[];
    expect(values({}, [2.9, 3, 3.1], 0, 0, 0.1)).toEqual(['2.9', '3.0', '3.1']);
  });
});

describe('FR-HIST-002 date axis at the change to summer time', () => {
  afterEach(() => vi.unstubAllEnvs());

  it('fr_hist_002_date_axis: a day of 23 hours does not add the time to the labels', () => {
    vi.stubEnv('TZ', 'Europe/Ljubljana');
    // Local midnights; the clock changes on 2027-03-28.
    const days = [27, 28, 29, 30].map((day) => new Date(2027, 2, day).getTime());
    expect(days[2] - days[1]).toBe(23 * 3_600_000);
    expect(dateLabels(days, 'en-CA')).toEqual(['2027-03-27', '2027-03-28', '2027-03-29', '2027-03-30']);
  });
});

describe('FR-REP-006 caption of the histogram', () => {
  it('fr_rep_006_one_shot_is_one_value', () => {
    initSync({ module: readFileSync(resolve('pkg/oosst_wasm_bg.wasm')) });
    const shot = (number: number) => ({ number, t_us: number, score_int: 10, score_tenths: 104 }) as Shot;
    const caption = (shots: Shot[]) => {
      act(() => root.render(<AnalysisCharts shots={shots} rows={[]} />));
      return host.querySelector('.analysis-charts-caption')?.textContent;
    };
    caption([]);
    const kind = host.querySelector('select')!;
    act(() => {
      kind.value = 'histogram';
      kind.dispatchEvent(new Event('change', { bubbles: true }));
    });
    expect(caption([shot(1)])).toBe('1 value');
    expect(caption([shot(1), shot(2)])).toBe('2 values');
  });
});
