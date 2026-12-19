import { createContext, useContext } from 'react';
import { pct_of_width } from '../pkg/oosst_wasm';

/**
 * The width in px of the active camera mode, for the px hint of a setting
 * in % of the image width (FR-DET-001, FR-DET-002, FR-DET-008). The camera
 * settings page gives it; `null` when no camera mode is active.
 */
export const FrameWidthContext = createContext<number | null>(null);

/** The width in px of the active camera mode, or `null`. */
export function useFrameWidth(): number | null {
  return useContext(FrameWidthContext);
}

/**
 * The px value of `pct` % of a frame `width` px wide, with one decimal.
 * The core does the conversion (AGENTS.md A2); this only formats it.
 */
export function pxText(pct: number, width: number): string {
  return pct_of_width(pct, width).toFixed(1);
}
