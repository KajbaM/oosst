/// <reference types="node" />
import { readFileSync } from 'node:fs';
import { dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { beforeAll, describe, expect, it } from 'vitest';
import { initSync, stored_display_settings_json } from '../pkg/oosst_wasm';
import type { DisplayPreferences } from './displayPreferences';
import { defaultAt, settingAt } from './settingsSchema';
import { TARGET_VIEW_SETTING_KEYS, targetViewSettings, type TargetViewValues } from './targetViewSettings';
import { changedHidden, showsSetting } from './uiMode';

/**
 * FR-UI-008 (change `ui-simple-advanced`): the simple mode shows only the
 * basic settings of the target toolbars and of the Display options panel,
 * and counts the hidden settings that are not the default.
 */

const here = dirname(fileURLToPath(import.meta.url));

beforeAll(() => {
  initSync({ module: readFileSync(resolve(here, '../pkg/oosst_wasm_bg.wasm')) });
});

function defaults(): TargetViewValues {
  return {
    display: JSON.parse(stored_display_settings_json('')) as DisplayPreferences,
    palette: 'oosst',
    ghost: defaultAt<boolean>('display.ghost_previous'),
    interpolated: defaultAt<string>('display.show_interpolated'),
    overlays: defaultAt<string[]>('display.group_overlay'),
    smoothZoom: defaultAt<boolean>('display.smooth_zoom'),
    autoPauseMs: defaultAt<number>('live.auto_replay.pause_ms'),
    autoSpeedPct: defaultAt<number>('live.auto_replay.speed_pct'),
    loopWindow: {
      before_ms: defaultAt<number>('live.replay_loop.before_ms'),
      after_ms: defaultAt<number>('live.replay_loop.after_ms'),
    },
  };
}

const hidden = (values: TargetViewValues) =>
  changedHidden('simple', TARGET_VIEW_SETTING_KEYS, targetViewSettings(values));

describe('FR-UI-008 target view settings', () => {
  it('fr_ui_008_each_target_view_key_is_in_the_schema', () => {
    for (const key of TARGET_VIEW_SETTING_KEYS) expect(settingAt(key), key).toBeDefined();
  });

  it('fr_ui_008_simple_mode_shows_the_basic_target_view_settings', () => {
    expect(TARGET_VIEW_SETTING_KEYS.filter((key) => showsSetting('simple', key))).toEqual([
      'display.trace_color_preset',
      'display.show_shots',
      'live.auto_replay.enabled',
      'display.max_trace_s',
      'display.shot_marker',
      'display.show_scores',
      'display.show_rings',
      'display.show_inner_ten',
      'display.show_ring_numbers',
      'display.zoom',
    ]);
    expect(TARGET_VIEW_SETTING_KEYS.every((key) => showsSetting('advanced', key))).toBe(true);
  });

  it('fr_ui_008_default_values_count_nothing', () => {
    expect(hidden(defaults())).toEqual([]);
  });

  it('fr_ui_008_counts_hidden_target_view_values_that_are_not_the_default', () => {
    const values = defaults();
    values.ghost = !values.ghost;
    values.loopWindow = { ...values.loopWindow, after_ms: values.loopWindow.after_ms + 100 };
    values.display = { ...values.display, paper_color: '#ffffff', show_scores: !values.display.show_scores };
    // A basic setting shows, so it does not count.
    expect(hidden(values)).toEqual([
      'display.ghost_previous',
      'display.paper_color',
      'live.replay_loop.after_ms',
    ]);
  });

  it('fr_ui_008_a_colour_mode_value_counts_only_in_its_mode', () => {
    const values = defaults();
    values.display = { ...values.display, speed_scale: 'fixed' };
    expect(hidden(values)).toEqual([]);
    values.display = { ...values.display, color_mode: 'speed' };
    expect(hidden(values)).toEqual(['display.speed_scale']);
  });
});
