import { useEffect, useState } from 'react';
import { display_settings_json, stored_display_settings_json } from '../pkg/oosst_wasm';
import { defaultAt } from './settingsSchema';
import { readRaw, writeRaw } from './viewSettings';

export interface DisplayPreferences {
  line_width: number;
  show_scores: boolean;
  show_rings: boolean;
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

export type TracePalette = 'oosst' | 'classic';
// The default comes from `display.trace_color_preset` (A3): `scatt_classic`
// is `classic`, the other presets are `oosst`.
const DEFAULT_PALETTE: TracePalette =
  defaultAt<string>('display.trace_color_preset') === 'scatt_classic' ? 'classic' : 'oosst';
// `oosst.v1.view.live.trace_palette`.
const readPalette = (): TracePalette => {
  const stored = readRaw('live', 'trace_palette');
  return stored === 'classic' || stored === 'oosst' ? stored : DEFAULT_PALETTE;
};
/** Time-colour palette (OOSST default or SCATT classic), shared by Live and History. */
export function useTracePalette() {
  const [palette, setPalette] = useState(readPalette);
  useEffect(() => {
    const update = () => setPalette(readPalette());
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
