import { useEffect, useState } from 'react';
import { display_settings_json } from '../pkg/oosst_wasm';

export interface DisplayPreferences {
  line_width: number;
  show_scores: boolean;
  show_rings: boolean;
  paper_color: string;
  color_mode: 'time' | 'speed' | 'score' | 'group';
  fade_colors: boolean;
  speed_max_rings_s: number;
  shot_scope: 'all' | 'series' | 'last' | 'selected';
}
const key = 'oosst.v1.view.target.display';
function read(): DisplayPreferences {
  try {
    return JSON.parse(display_settings_json(localStorage.getItem(key) ?? '')) as DisplayPreferences;
  } catch {
    return JSON.parse(display_settings_json('')) as DisplayPreferences;
  }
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
    localStorage.setItem(key, JSON.stringify(next));
    setSettings(next);
    window.dispatchEvent(new Event('oosst-display-preferences'));
  };
  return [settings, update] as const;
}
