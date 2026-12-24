import { useEffect, useState } from 'react';
import { display_settings_json, stored_display_settings_json } from '../pkg/oosst_wasm';
import { defaultAt } from './settingsSchema';
import { readRaw, writeRaw } from './viewSettings';

/** One interval of the colour-interval model, in ms relative to the shot (`display.trace_colors`). */
export interface ColorInterval {
  begin_ms: number;
  end_ms: number;
  color: string;
}

/** Custom time-mode colours (`display.trace_colors`, FR-PAR-002). */
export interface TraceColors {
  before: string;
  after: string;
  intervals: ColorInterval[];
}

export interface DisplayPreferences {
  line_width: number;
  show_scores: boolean;
  show_rings: boolean;
  /** `display.show_inner_ten` (FR-LIVE-001). */
  show_inner_ten: boolean;
  /** `display.show_ring_numbers` (FR-LIVE-001). */
  show_ring_numbers: boolean;
  paper_color: string;
  color_mode: 'time' | 'speed' | 'score' | 'group';
  fade_colors: boolean;
  speed_scale: 'auto' | 'fixed';
  speed_max_rings_s: number;
  /** `display.show_shots`. */
  shot_scope: 'none' | 'series' | 'session' | 'last' | 'selected';
  max_trace_s: number;
  show_aap: boolean;
  show_mpi: boolean;
  /** `display.palette`. */
  palette: 'default' | 'cvd_safe';
  /** `display.trace_colors`: the custom intervals; `null` until the user makes a custom preset. */
  trace_colors: TraceColors | null;
  /** `display.smoothing` (FR-DET-011). */
  smoothing: 'off' | 'one_euro';
  /** `display.on_target_glow` (FR-LIVE-002). */
  on_target_glow: boolean;
  /** `display.shot_marker` (FR-SET-006). */
  shot_marker: 'true_calibre' | 'fixed_px';
  /** `display.trace_heading_ms`: newest part of the live trace at double width; 0 = off. */
  trace_heading_ms: number;
}
// `oosst.v1.view.target.display` (viewSettings.ts, FR-UI-002). A stored
// field that is not valid gives its schema default (docs/13 §1.1).
function read(): DisplayPreferences {
  return JSON.parse(stored_display_settings_json(readRaw('target', 'display') ?? '')) as DisplayPreferences;
}
export function useDisplayPreferences() {
  const [settings, setSettings] = useState(read);
  useEffect(() => {
    const update = () => setSettings(read());
    window.addEventListener('oosst-display-preferences', update);
    window.addEventListener('storage', update);
    return () => {
      window.removeEventListener('oosst-display-preferences', update);
      window.removeEventListener('storage', update);
    };
  }, []);
  const update = (patch: Partial<DisplayPreferences>) => {
    const next = JSON.parse(
      display_settings_json(JSON.stringify({ ...settings, ...patch })),
    ) as DisplayPreferences;
    writeRaw('target', 'display', JSON.stringify(next));
    setSettings(next);
    window.dispatchEvent(new Event('oosst-display-preferences'));
  };
  return [settings, update] as const;
}

/**
 * Time-colour preset: OOSST default or the custom intervals of
 * `display.trace_colors`. The `classic` preset is removed (docs/21 Q-UX-2).
 */
export type TracePalette = 'oosst' | 'custom';
const PRESETS: Record<string, TracePalette> = {
  oosst_default: 'oosst',
  custom: 'custom',
};
// The default comes from `display.trace_color_preset` (A3). PRESETS maps
// each value of that schema enum.
const DEFAULT_PALETTE: TracePalette = PRESETS[defaultAt<string>('display.trace_color_preset')];
/**
 * Reads `oosst.v1.view.live.trace_palette`. An unknown value, for example
 * the removed `classic`, reads as the station default (FR-PAR-002).
 */
export const readTracePalette = (): TracePalette => {
  const stored = readRaw('live', 'trace_palette');
  return stored === 'oosst' || stored === 'custom' ? stored : DEFAULT_PALETTE;
};
/** Time-colour preset, shared by Live and History. */
export function useTracePalette() {
  const [palette, setPalette] = useState(readTracePalette);
  useEffect(() => {
    const update = () => setPalette(readTracePalette());
    window.addEventListener('oosst-trace-palette', update);
    window.addEventListener('storage', update);
    return () => {
      window.removeEventListener('oosst-trace-palette', update);
      window.removeEventListener('storage', update);
    };
  }, []);
  const update = (next: TracePalette) => {
    writeRaw('live', 'trace_palette', next);
    setPalette(next);
    window.dispatchEvent(new Event('oosst-trace-palette'));
  };
  return [palette, update] as const;
}

/** A choice of the "Trace colors" list: a time preset or a colour mode. */
export type ColorChoice = TracePalette | Exclude<DisplayPreferences['color_mode'], 'time'>;

/**
 * The next choice of the C shortcut (`color_cycle`, docs/13 §5.1). The
 * custom preset is in the cycle only when custom intervals exist.
 */
export function nextColorChoice(current: ColorChoice, hasCustom: boolean): ColorChoice {
  const cycle: ColorChoice[] = hasCustom
    ? ['oosst', 'custom', 'speed', 'score', 'group']
    : ['oosst', 'speed', 'score', 'group'];
  return cycle[(cycle.indexOf(current) + 1) % cycle.length];
}
