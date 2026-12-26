import { useLayoutEffect, useSyncExternalStore } from 'react';
import { settingField } from './settingFields';
import { defaultAt } from './settingsSchema';
import { enumCodec, useViewSetting } from './viewSettings';

/**
 * The colour theme (FR-UI-006, docs/13 §12). A per-client view setting
 * (`oosst.v1.view.ui.theme`) with the default and the values of
 * `display.theme` (A3). `theme.css` holds the token values of each theme.
 */

export type Theme = 'dark' | 'light';
export const THEMES = settingField('display.theme').options as Theme[];
const codec = enumCodec<Theme>(THEMES);

/** The theme of this browser and its setter. */
export function useTheme(): [Theme, (theme: Theme) => void] {
  return useViewSetting<Theme>('ui', 'theme', codec, defaultAt<Theme>('display.theme'));
}

const FORCED = '(forced-colors: active)';
const LIGHT = '(prefers-color-scheme: light)';

function watchPalette(changed: () => void): () => void {
  const queries = [FORCED, LIGHT].map((query) => window.matchMedia?.(query));
  queries.forEach((query) => query?.addEventListener('change', changed));
  return () => queries.forEach((query) => query?.removeEventListener('change', changed));
}

/**
 * The theme that the palette of the operating system needs in the
 * high-contrast mode (FR-UI-012), or `null` without that mode. The browser
 * tells through `prefers-color-scheme` if the palette is light or dark.
 */
function forcedTheme(): Theme | null {
  if (!window.matchMedia?.(FORCED).matches) return null;
  return window.matchMedia(LIGHT).matches ? 'light' : 'dark';
}

/** The theme that the high-contrast mode sets, or `null`. */
export function useForcedTheme(): Theme | null {
  return useSyncExternalStore(watchPalette, forcedTheme);
}

/** The theme that the page shows. The charts read their tokens again when it changes. */
export function useShownTheme(): Theme {
  const [theme] = useTheme();
  return useForcedTheme() ?? theme;
}

/** Sets `data-theme` on the root element, so the tokens of the theme apply. */
export function useThemeRoot(): Theme {
  const theme = useShownTheme();
  // Before the effects of the charts, which read the tokens.
  useLayoutEffect(() => {
    document.documentElement.dataset.theme = theme;
  }, [theme]);
  return theme;
}

/**
 * The colour of a token for a canvas, which does not know `var(--token)`.
 * Each other colour stays as it is.
 */
export function canvasColor(color: string): string {
  const token = /^var\((--[\w-]+)\)$/.exec(color);
  return token ? getComputedStyle(document.documentElement).getPropertyValue(token[1]).trim() : color;
}

/** Axis and grid colours of the charts from the tokens of the current theme. */
export function chartColors(): { axis: string; grid: string; gridFaint: string; progress: string } {
  const style = getComputedStyle(document.documentElement);
  const read = (name: string) => style.getPropertyValue(name).trim();
  return {
    axis: read('--chart-axis'),
    grid: read('--chart-grid'),
    gridFaint: read('--chart-grid-faint'),
    progress: read('--chart-progress'),
  };
}
