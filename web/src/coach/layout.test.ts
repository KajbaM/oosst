import { beforeEach, describe, expect, it } from 'vitest';
import {
  COACH_PANELS,
  COACH_PRESETS,
  DEFAULT_PRESET,
  PRESET_IDS,
  movePanel,
  presetLayout,
  readCoachLayout,
  setPanelVisible,
  writeCoachLayout,
  type CoachLayout,
} from './layout';

const KEY = 'oosst.v1.view.coach.layout';
const visibleIds = (layout: CoachLayout) =>
  layout.panels.filter((panel) => panel.visible).map((panel) => panel.id);

describe('FR-COACH-001 coach layout', () => {
  beforeEach(() => localStorage.clear());

  it('fr_coach_001_layout_presets', () => {
    const ids = COACH_PANELS.map((panel) => panel.id);
    expect(ids).toEqual([
      'session',
      'target',
      'composite',
      'shots',
      'stats',
      'camera',
      'graphs',
      'notes',
      'sound',
      'whatif',
      'calibration',
      'sensors',
    ]);
    for (const preset of PRESET_IDS) {
      const layout = presetLayout(preset);
      const { columns } = COACH_PRESETS[preset];
      expect(layout.preset).toBe(preset);
      // Each registry panel occurs once, with a span that the preset grid can hold.
      expect([...layout.panels.map((panel) => panel.id)].sort()).toEqual([...ids].sort());
      for (const panel of layout.panels) {
        const minSpan = COACH_PANELS.find((entry) => entry.id === panel.id)?.minSpan ?? 0;
        expect(panel.span).toBeGreaterThanOrEqual(minSpan);
        expect(panel.span).toBeLessThanOrEqual(columns);
      }
    }
    expect(COACH_PRESETS.tablet.columns).toBe(2);
    expect(COACH_PRESETS.wide.columns).toBe(3);
    expect(visibleIds(presetLayout('tablet'))).toEqual(['session', 'target', 'shots', 'stats']);
    expect(visibleIds(presetLayout('wide'))).toEqual(['session', 'target', 'composite', 'stats', 'shots']);
    // A preset is a new copy: a change does not change the preset.
    const changed = setPanelVisible(presetLayout('tablet'), 'target', false);
    expect(visibleIds(changed)).toEqual(['session', 'shots', 'stats']);
    expect(visibleIds(presetLayout('tablet'))).toEqual(['session', 'target', 'shots', 'stats']);
    // Move a panel up and down. A move past the ends does nothing.
    const moved = movePanel(presetLayout('wide'), 'shots', -1);
    expect(moved.panels.map((panel) => panel.id)).toEqual([
      'session',
      'camera',
      'graphs',
      'notes',
      'sound',
      'whatif',
      'calibration',
      'sensors',
      'target',
      'composite',
      'shots',
      'stats',
    ]);
    expect(movePanel(moved, 'session', -1)).toEqual(moved);
    expect(movePanel(moved, 'stats', 1)).toEqual(moved);
    expect(movePanel(moved, 'shots', 1)).toEqual(presetLayout('wide'));
    // A panel that the editor does not show is passed with one step.
    const past = movePanel(presetLayout('wide'), 'target', -1, ['sensors']);
    expect(past.panels.map((panel) => panel.id).slice(5, 9)).toEqual([
      'whatif',
      'target',
      'calibration',
      'sensors',
    ]);
    const last = movePanel(presetLayout('tablet'), 'calibration', 1, ['sensors']);
    expect(last).toEqual(presetLayout('tablet'));
    // A stored layout comes back.
    writeCoachLayout(moved);
    expect(JSON.parse(localStorage.getItem(KEY) ?? 'null')).toEqual(moved);
    expect(readCoachLayout()).toEqual(moved);
  });

  it('fr_coach_001_invalid_stored_layout_gives_the_preset', () => {
    expect(readCoachLayout()).toEqual(presetLayout(DEFAULT_PRESET));
    const wide = presetLayout('wide');
    const withPanels = (panels: unknown) => JSON.stringify({ preset: 'wide', panels });
    for (const raw of [
      'not json',
      'null',
      '[]',
      JSON.stringify({ preset: 'phone', panels: wide.panels }),
      JSON.stringify({ panels: wide.panels }),
    ]) {
      localStorage.setItem(KEY, raw);
      expect(readCoachLayout(), raw).toEqual(presetLayout(DEFAULT_PRESET));
    }
    // A known preset with panels that are not valid gives that preset.
    for (const raw of [
      withPanels('all'),
      withPanels([...wide.panels, wide.panels[0]]),
      withPanels([...wide.panels, { id: 'radar', visible: true, span: 1 }]),
      withPanels(wide.panels.map((panel) => ({ ...panel, span: 0 }))),
      withPanels(wide.panels.map((panel) => ({ ...panel, span: 4 }))),
      withPanels(wide.panels.map((panel) => ({ ...panel, span: 1.5 }))),
      withPanels(wide.panels.map((panel) => ({ ...panel, visible: 'yes' }))),
    ]) {
      localStorage.setItem(KEY, raw);
      expect(readCoachLayout(), raw).toEqual(wide);
    }
    // A panel that a later version adds is not in an older stored layout.
    // It comes at the end, hidden, and the stored panels keep their order.
    const older = wide.panels.filter((panel) => panel.id !== 'composite').reverse();
    localStorage.setItem(KEY, withPanels(older));
    const read = readCoachLayout();
    expect(read.panels.map((panel) => panel.id)).toEqual([
      'shots',
      'stats',
      'target',
      'sensors',
      'calibration',
      'whatif',
      'sound',
      'notes',
      'graphs',
      'camera',
      'session',
      'composite',
    ]);
    expect(read.panels.at(-1)).toEqual({ id: 'composite', visible: false, span: 1 });
  });
});
