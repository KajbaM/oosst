import { readFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { act, createElement } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, beforeAll, beforeEach, describe, expect, it } from 'vitest';
import { initSync } from '../pkg/oosst_wasm';
import CompositeView from './CompositeView';
import LivePanel from './LivePanel';
import { liveView } from './liveView';
import ShotTable from './ShotTable';
import {
  recordLabel,
  seriesShots,
  seriesTitle,
  sessionStatistics,
  shotName,
  statisticsShots,
} from './shotNumbers';
import ShotSummary from './ShotSummary';
import type { LiveMetrics, Shot, TraceState } from './types';

// The views call the shared core through WASM (A2), as in the browser.
beforeAll(() => {
  initSync({ module: readFileSync(resolve(__dirname, '../pkg/oosst_wasm_bg.wasm')) });
});

/**
 * Records 1 to 11 of a free-training session with a series size of 10.
 * Record 3 is deleted, so the session actor gives records 4 to 11 the
 * display numbers 3 to 10, and all of them are in series 1.
 */
function session(): Shot[] {
  let display = 0;
  return Array.from({ length: 11 }, (_, index): Shot => {
    const number = index + 1;
    const deleted = number === 3;
    if (!deleted) display += 1;
    return {
      id: index,
      number,
      t_us: number * 5_000_000,
      x_mm: 0,
      y_mm: 0,
      score_int: 10,
      score_tenths: 100 + number,
      inner_ten: false,
      kind: 'practice',
      status: deleted ? 'deleted' : 'valid',
      display_number: deleted ? null : display,
      series_index: 1,
      run: 0,
    };
  });
}

const live = { at_shot: true } as LiveMetrics;

describe('FR-SES-006 FR-LIVE-003 display numbers in the live views', () => {
  let host: HTMLDivElement;
  let root: Root;

  beforeEach(() => {
    (globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true;
    host = document.createElement('div');
    document.body.append(host);
    root = createRoot(host);
  });

  afterEach(() => {
    act(() => root.unmount());
    liveView.set(null);
    host.remove();
  });

  it('fr_ses_006_views_show_the_display_number', () => {
    const active = session().filter((shot) => shot.status !== 'deleted');
    const last = active.at(-1);
    act(() => {
      liveView.set({ trace: { points: 0 } as TraceState, live, graph: new Float64Array(0) });
      root.render(
        createElement('div', null, [
          createElement(ShotSummary, { key: 'summary', shots: active, metrics: null, mode: 'decimal' }),
          createElement(LivePanel, {
            key: 'live',
            controlMs: 1000,
            onControlMs: () => {},
            lastShot: last,
          }),
        ]),
      );
    });
    // Record 11 is the tenth valid shot.
    expect(host.querySelector('.last-shot-number')?.textContent).toBe('#10');
    expect(host.querySelector('.live-state')?.textContent).toBe('AT SHOT 10');
    // Series 1 holds the ten valid shots, record 11 included.
    expect(host.querySelector('.series-title')?.textContent).toBe('Series 1');
    expect(host.querySelectorAll('.series-dot:not(.empty)')).toHaveLength(10);
    const seriesTotal = active.reduce((sum, shot) => sum + shot.score_tenths, 0);
    expect(host.querySelector('[data-total="series"]')?.textContent).toBe((seriesTotal / 10).toFixed(1));
    expect(host.textContent).not.toContain('#11');
  });

  it('fr_ses_005_the_series_strip_totals_only_counted_shots', () => {
    const [sighter, excluded, first, second] = session();
    const shots: Shot[] = [
      { ...sighter, kind: 'sighter', score_int: 5, score_tenths: 50 },
      { ...excluded, kind: 'match', status: 'excluded', score_int: 3, score_tenths: 30 },
      { ...first, kind: 'match', status: 'valid', score_int: 10, score_tenths: 104 },
      { ...second, kind: 'match', status: 'valid', score_int: 9, score_tenths: 98 },
    ];
    act(() => {
      root.render(createElement(ShotSummary, { shots, metrics: null, mode: 'decimal' }));
    });
    const total = (key: string) => host.querySelector(`[data-total="${key}"]`)?.textContent;
    expect(total('series')).toBe('20.2');
    expect(total('session')).toBe('20.2');
    expect(total('average')).toBe('10.10');
    // The excluded shot keeps its dot in the match series.
    expect(host.querySelectorAll('.series-dot')).toHaveLength(3);
  });

  it('fr_ses_007_composite_series_filter_uses_series_index', () => {
    // Record 12 is the eleventh valid shot: the session actor puts it in series 2.
    const shots: Shot[] = [
      ...session(),
      { ...session()[10], id: 11, number: 12, t_us: 60_000_000, display_number: 11, series_index: 2 },
    ].filter((shot) => shot.status !== 'deleted');
    act(() => {
      root.render(createElement(CompositeView, { shots, target: null }));
    });
    const choose = (label: string, value: string) => {
      const select = host.querySelector<HTMLSelectElement>(`select[aria-label="${label}"]`);
      expect(select).not.toBeNull();
      act(() => {
        if (!select) return;
        select.value = value;
        select.dispatchEvent(new Event('change', { bubbles: true }));
      });
    };
    choose('Composite scope', 'series');
    const options = [...host.querySelectorAll('select[aria-label="Composite series"] option')];
    expect(options.map((option) => option.textContent)).toEqual(['Current series', 'Series 1', 'Series 2']);
    const canvas = () => host.querySelector('canvas')?.getAttribute('data-shots');
    expect(canvas()).toBe('1');
    choose('Composite series', '1');
    expect(canvas()).toBe('10');
    // The custom selection shows display numbers.
    choose('Composite scope', 'custom');
    const picks = [...host.querySelectorAll('[aria-label="Selected shots"] button')];
    expect(picks.map((pick) => pick.textContent)).toEqual([
      '1',
      '2',
      ...Array.from({ length: 9 }, (_, i) => String(i + 3)),
    ]);
  });

  it('fr_ses_007_fr_cal_010_calibration_shots_do_not_move_the_series', () => {
    // Five zeroing shots, then two training shots in series 1.
    const shots: Shot[] = session()
      .slice(3, 10)
      .map((shot, index) => ({
        ...shot,
        kind: index < 5 ? 'calibration' : 'practice',
        series_index: 1,
        run: index < 5 ? 0 : 1,
      }));
    const members = seriesShots(shots, sessionStatistics(shots));
    expect(members.map((group) => group.map((shot) => shot.number))).toEqual([[9, 10]]);
  });

  it('fr_ses_007_series_of_two_phases_have_two_names', () => {
    const shots: Shot[] = session()
      .slice(3, 7)
      .map((shot, index) => ({ ...shot, kind: 'match', series_index: 1, run: index < 2 ? 2 : 3 }));
    const titles = (some: Shot[]) => {
      const { series } = sessionStatistics(some);
      return series.map((item) => seriesTitle(item, series));
    };
    expect(titles(shots)).toEqual(['Phase 3, Match series 1', 'Phase 4, Match series 1']);
    expect(titles(shots.slice(0, 2))).toEqual(['Series 1']);
    // The end summary and the report know the names of the phases.
    const phases = ['Preparation', 'Sighting', 'Precision stage'].map((label, run) => ({ run, label }));
    const { series } = sessionStatistics(shots);
    expect(series.map((item) => seriesTitle(item, series, phases))).toEqual([
      'Phase 3 (Precision stage), Match series 1',
      'Phase 4, Match series 1',
    ]);
  });

  it('fr_mod_008_a_target_change_is_not_a_phase', () => {
    // The engine runs: 0 precision stage, 1 target change, 2 rapid stage.
    const shots: Shot[] = session()
      .slice(3, 7)
      .map((shot, index) => ({ ...shot, kind: 'match', series_index: 1, run: index < 2 ? 0 : 2 }));
    const { series } = sessionStatistics(shots);
    const phases = [
      { run: 0, label: 'Precision stage' },
      { run: 2, label: 'Rapid stage' },
    ];
    expect(series.map((item) => seriesTitle(item, series, phases))).toEqual([
      'Phase 1 (Precision stage), Match series 1',
      'Phase 2 (Rapid stage), Match series 1',
    ]);
    expect(seriesTitle(series[1], series, phases, false)).toBe('Phase 2, Match series 1');
  });

  it('fr_ses_005_the_shot_list_marks_a_shot_outside_its_window', () => {
    const [inside, flagged, , zeroed] = session();
    const shots: Shot[] = [
      { ...inside, out_of_window: false },
      { ...flagged, out_of_window: true, counted_tenths: flagged.score_tenths },
      { ...zeroed, out_of_window: true, counted_tenths: 0 },
    ];
    act(() => {
      root.render(
        createElement(ShotTable, {
          shots,
          metrics: null,
          running: false,
          mode: 'decimal',
          onReplay: () => {},
        }),
      );
    });
    const mark = (number: number) =>
      host.querySelector<HTMLElement>(`tr[data-number="${number}"] .window-mark`)?.title;
    expect(mark(1)).toBeUndefined();
    expect(mark(2)).toBe('This shot is outside its window. It counts with its score.');
    expect(mark(4)).toBe('This shot is outside its window. It counts as 0.');
  });

  it('fr_shot_017_an_approximate_position_has_a_mark', () => {
    const [exact, approximate] = session();
    const shots: Shot[] = [exact, { ...approximate, pos_approx: true }];
    act(() => {
      root.render(
        createElement(
          'div',
          null,
          createElement(ShotTable, {
            shots,
            metrics: null,
            running: false,
            mode: 'decimal',
            onReplay: () => {},
          }),
          createElement(ShotSummary, { shots, phases: [], metrics: null, mode: 'decimal' }),
        ),
      );
    });
    const mark = (place: string) => host.querySelector<HTMLElement>(`${place} .approx-mark`);
    expect(mark('tr[data-number="1"]')).toBeNull();
    for (const place of ['tr[data-number="2"]', '.last-shot-card']) {
      expect(mark(place)?.textContent).toBe('Approx.');
      expect(mark(place)?.title).toContain('the position is from the nearest image');
    }
  });

  it('fr_met_009_a_column_in_tenths_of_a_ring_shows_a_score', () => {
    localStorage.setItem('oosst.v1.view.live.columns', JSON.stringify(['no', 'shift_best_tenths']));
    const [first] = session();
    const rows = [{ number: 1, metrics: { shift_best_tenths: 103 } }];
    const metrics = { control_ms: 1000, definitions: [], rows };
    act(() => {
      root.render(
        createElement(ShotTable, {
          shots: [first],
          metrics,
          running: false,
          mode: 'decimal',
          onReplay: () => {},
        }),
      );
    });
    expect(host.querySelector('th[data-column="shift_best_tenths"]')?.textContent).toBe('ShR');
    expect(host.querySelector('td[data-column="shift_best_tenths"]')?.textContent).toBe('10.3');
    localStorage.removeItem('oosst.v1.view.live.columns');
  });

  it('fr_ses_006_record_numbers_resolve_to_display_labels', () => {
    const shots = session();
    // Statistics return record numbers; the views show display labels.
    expect(recordLabel(shots, 4)).toBe('03');
    expect(recordLabel(shots, 4, false)).toBe('3');
    expect(recordLabel(shots, 3)).toBe('—');
    expect(recordLabel([{ ...shots[0], kind: 'sighter' }], 1, false)).toBe('S1');
    // Button names: the shown number, or the time of a deleted row.
    expect(shotName(shots[3])).toBe('shot 3');
    expect(shotName(shots[2])).toBe('deleted shot at 00:15.0');
  });

  it('fr_ses_005_excluded_shots_leave_the_statistics', () => {
    const shots = session();
    shots[4] = { ...shots[4], status: 'excluded' };
    shots[5] = { ...shots[5], status: 'unscored' };
    // The core rule: only valid shots count. Excluded rows keep their number.
    const counted = statisticsShots(shots).map((shot) => shot.number);
    expect(counted).toEqual([1, 2, 4, 7, 8, 9, 10, 11]);
    expect(recordLabel(shots, 5)).toBe('04');
  });
});
