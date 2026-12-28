import { createContext, useContext } from 'react';
import { pct_of_width, width_pct_of_px } from '../pkg/oosst_wasm';
import { enumCodec } from './viewSettings';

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

/** The unit in which this browser shows and reads a length in the image (FR-DET-017). */
export const LENGTH_UNITS = ['pct', 'px'] as const;
export const lengthUnitCodec = enumCodec(LENGTH_UNITS);

/** The input text in px of a text in % of the image width; a text that is not a number stays. */
export function pxInputText(pctText: string, width: number): string {
  const pct = Number(pctText);
  if (pctText.trim() === '' || !Number.isFinite(pct)) return pctText;
  return String(Number(pxText(pct, width)));
}

/**
 * The text in % of the image width of an input text in px. 5 decimals keep
 * 0.1 px at each image width. A text that is not a number stays.
 */
export function pctInputText(pxValue: string, width: number): string {
  const px = Number(pxValue);
  if (pxValue.trim() === '' || !Number.isFinite(px)) return pxValue;
  return String(Number(width_pct_of_px(px, width).toFixed(5)));
}
